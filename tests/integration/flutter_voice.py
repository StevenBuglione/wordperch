"""A call in the browser, on a phone and a wide window. The socket never connects to a provider or captures a real device.

What the call's controls do is checked in apps/flutter/test (live_call, voice_deeds, reader_voice_wire). This checks the
browser's own part: when the microphone opens and closes, what is sent and when an answer stops."""
import json
import math
from pathlib import Path
import re
import struct
import tempfile
import wave

from browser import expect, sync_playwright
from flutter_reader import button, click, open_reader, reading_server
from model_requests import asks_a_model
from wording import WORDS

# Override capture before opening the reader. This is a deterministic device
# at 48 kHz that hears only what device.say() gives it. A user gesture still has to open it.
SYNTHETIC = """() => {
  const log = window.device = { starts: 0, stops: 0, played: 0, cut: 0, defer: false, asked: null };
  const stream = () => ({getTracks: () => [{stop() { log.stops++; }}]});
  const microphones = new Set();
  log.say = () => microphones.forEach(each => each.onaudioprocess?.({
    inputBuffer: {getChannelData: () => new Float32Array([.25, .75, -.25, -.75])}
  }));
  Object.defineProperty(navigator, 'mediaDevices', {value: {getUserMedia: asked => {
    log.starts++;
    log.asked = asked.audio;
    if (log.defer) return new Promise(done => { log.allow = () => done(stream()); });
    return Promise.resolve(stream());
  }}});
  const node = () => ({connect(){}, disconnect(){}});
  window.AudioContext = class {
    sampleRate = 48000;
    currentTime = 0;
    state = 'running';
    resume() { return Promise.resolve(); }
    close() { return Promise.resolve(); }
    createMediaStreamSource() { return node(); }
    createScriptProcessor() {
      const processor = node();
      processor.connect = () => microphones.add(processor);
      return processor;
    }
    createBuffer(c, n, hz) {
      if (c !== 1 || hz !== 24000) throw Error('wrong reply format');
      return {getChannelData: () => new Float32Array(n), duration: n/hz};
    }
    createBufferSource() {
      let timer;
      return {...node(), start(){ log.played++; timer = setTimeout(() => this.onended(), this.buffer.duration * 1000); },
        stop(){ clearTimeout(timer); log.cut++; }};
    }
  };
}"""


AGENT = dict(id="server", name="Home voice", destination="voice.home:8000", kept="Nothing", paidBy="OWNER",
             languages=[], voices=[], typed=True, interrupts=True, actions=["bookmark", "note", "back"])


def call(page, *, allowed):
    """Answer for the server's voice service. Returns what the reader sent to it and what it was told to keep."""
    sent = dict(wires=[], commands=[], sound=[], agreed=[])

    def wire(socket):
        sent["wires"].append(socket)

        def receive(data):
            if isinstance(data, bytes):
                sent["sound"].append(data)
                return
            command = json.loads(data)
            sent["commands"].append(command)
            if command["type"] == "open":
                socket.send('{"type":"connected","numbered":true,"actions":["bookmark","note","back"],"live":true}')
        socket.on_message(receive)

    def agents(route):
        if route.request.method == "PUT":
            sent["agreed"].append(route.request.post_data_json)
        route.fulfill(json=dict(chosen="server", agents=[dict(AGENT, allowed=allowed or bool(sent["agreed"]))]))

    page.route(re.compile("/api/v2/me/voice/agents(/server)?$"), agents)
    page.route_web_socket("**/api/v2/me/voice/live", wire)
    return sent


def talk(page):
    asks_a_model("GET /api/v2/me/voice/live")
    click(page, WORDS.libraryStart)
    click(page, WORDS.clientReadingMode)
    click(page, WORDS.readerTalk)


def controls(page):
    """The call's switches. A phone keeps them in the orb, which folds away again by itself."""
    mute = page.get_by_role("switch", name=re.compile(f"^({WORDS.composerMute}|{WORDS.composerUnmute})$")).first
    orb = page.get_by_role("button", name=re.compile(rf"\. {WORDS.liveControls}$")).first
    expect(orb).to_be_visible()
    page.wait_for_timeout(700)
    if not mute.count():
        orb.click()
    expect(mute).to_be_visible()
    page.wait_for_timeout(700)
    return mute


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")
        try:
            click(page, WORDS.clientReadingMode)
            expect(button(page, WORDS.readerTalk)).to_have_count(0)
            click(page, WORDS.clientCloseBook)
            sent = call(page, allowed=False)
            commands, sound = sent["commands"], sent["sound"]
            page.evaluate(SYNTHETIC)
            talk(page)
            start = button(page, WORDS.composerStartTalking)
            expect(start).to_be_visible()
            expect(button(page, AGENT["name"])).to_be_visible()
            page.wait_for_timeout(800)
            assert not page.evaluate("device.starts") and not sent["wires"] and not sent["agreed"], "nothing starts before the yes"
            start.click()
            page.wait_for_function("device.starts === 1")
            assert [one["destination"] for one in sent["agreed"]] == [AGENT["destination"]], sent["agreed"]
            opened = commands[0]
            assert opened["type"] == "open" and opened["bookId"] == book and opened["agent"] == "server", opened
            asked = page.evaluate("device.asked")
            assert asked["echoCancellation"] and asked["noiseSuppression"] and asked["autoGainControl"], asked
            page.wait_for_timeout(1500)
            assert not sound, "the ready tone isn't sent as speech"
            page.evaluate("device.say()")
            page.wait_for_timeout(200)
            assert sound == [bytes([255, 63, 0, 192])], sound

            say = lambda **frame: sent["wires"][-1].send(json.dumps(frame))
            played = page.evaluate("device.played")
            say(type="speech", turn=1, answer=0)
            say(type="heard", turn=1, text="Why?", final=True)
            say(type="speaking", answer=1)
            sent["wires"][-1].send(bytes(24 * 2 * 8000))
            page.wait_for_function(f"device.played === {played + 1}")
            page.evaluate("device.say()")
            page.wait_for_timeout(200)
            assert len(sound) == 2, "the reader is heard while the answer plays"
            say(type="speech", turn=2, answer=1)
            page.wait_for_function("device.cut === 1")

            controls(page).click()
            page.wait_for_function("device.stops === 1")
            page.evaluate("device.say()")
            page.wait_for_timeout(200)
            assert commands[-1] == dict(type="mute", why="reader") and len(sound) == 2, commands[-1]
            controls(page)
            click(page, WORDS.composerEnd)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            page.evaluate("device.say()")
            page.wait_for_timeout(200)
            assert commands[-1] == dict(type="end") and len(sound) == 2, commands[-1]
            assert not errors, errors
            print(engine.name, f"{width} x {height}: nothing before the yes, one start, talking over an answer, mute and end", flush=True)
        except Exception:
            print(errors, page.locator("body").aria_snapshot()[-1250:], flush=True)
            raise
        finally:
            page.context.close()


WATCH = """() => {
  const seen = window.seen = {tracks: [], started: 0, cut: 0};
  const media = navigator.mediaDevices, open = media.getUserMedia.bind(media);
  media.getUserMedia = async asked => {
    const stream = await open(asked);
    seen.tracks.push(...stream.getTracks());
    return stream;
  };
  const {start, stop} = AudioBufferSourceNode.prototype;
  AudioBufferSourceNode.prototype.start = function (...at) { seen.started++; return start.apply(this, at); };
  AudioBufferSourceNode.prototype.stop = function (...at) { seen.cut++; return stop.apply(this, at); };
}"""


def tone(path):
    with wave.open(str(path), "wb") as sound:
        sound.setnchannels(1)
        sound.setsampwidth(2)
        sound.setframerate(48000)
        for at in range(48000 * 2):
            sound.writeframes(struct.pack("<h", int(9000 * math.sin(at * 2 * math.pi * 440 / 48000))))


def fake_microphone(playwright):
    """The browser's own capture, processing and playback, with a tone in place of a microphone."""
    with tempfile.TemporaryDirectory() as folder:
        sound = Path(folder) / "tone.wav"
        tone(sound)
        browser = playwright.chromium.launch(args=[
            "--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream",
            f"--use-file-for-fake-audio-capture={sound}", "--autoplay-policy=no-user-gesture-required"])
        try:
            capture(browser)
        finally:
            browser.close()


def capture(browser):
    errors = []
    with reading_server() as (wp, _):
        page = open_reader(browser, wp.origin, 834, 1194, errors, service_workers="block")
        click(page, WORDS.clientCloseBook)
        sent = call(page, allowed=True)
        wires, sound = sent["wires"], sent["sound"]
        page.evaluate(WATCH)
        page.wait_for_timeout(500)
        assert not sound and not page.evaluate("seen.tracks.length"), "nothing is captured before Talk"
        talk(page)
        page.wait_for_function("seen.tracks.length === 1")
        before = sum(map(len, sound))
        page.wait_for_timeout(2000)
        settings = page.evaluate("seen.tracks[0].getSettings()")
        assert settings["echoCancellation"] and settings["noiseSuppression"] and settings["autoGainControl"], settings
        seconds = (sum(map(len, sound)) - before) / 48000
        assert 1 < seconds < 4, f"{seconds} s of 24 kHz sound arrived in about 2 s"
        loudest = max(abs(value) for (value,) in struct.iter_unpack("<h", b"".join(sound)))
        assert loudest > 300, "the tone is heard"

        begun = page.evaluate("seen.started")
        for turn in (1, 2):
            before = len(sound)
            for frame in (dict(type="speech", turn=turn, answer=turn - 1),
                          dict(type="heard", turn=turn, text=f"Question {turn}?", final=True),
                          dict(type="speaking", answer=turn)):
                wires[-1].send(json.dumps(frame))
            wires[-1].send(bytes(48000 * 6))
            page.wait_for_function(f"seen.started === {begun + turn}")
            page.wait_for_timeout(1000)
            assert len(sound) > before + 4, "capture goes on while an answer plays"
            assert page.evaluate("seen.cut") == turn - 1, "the answer before was cut when the reader spoke"

        ended = "seen.tracks.every(track => track.readyState === 'ended')"
        controls(page).click()
        page.wait_for_function(ended)
        still = len(sound)
        page.wait_for_timeout(700)
        assert len(sound) == still, "nothing is captured while muted"
        controls(page).click()
        page.wait_for_timeout(1500)
        assert len(sound) > still, "Unmute listens again"
        controls(page)
        click(page, WORDS.composerEnd)
        page.wait_for_function(ended)
        still = len(sound)
        page.wait_for_timeout(700)
        assert len(sound) == still, "nothing is captured after the end"
        assert not errors, errors
        print("chromium real capture through a fake microphone: continuous, processed, cut on speech, closed on mute and end",
              flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 402, 874)
        verify(pw.webkit, 1194, 834)
        fake_microphone(pw)
