"""Synthetic reader voice in the panel tablets and desktops use. Phones open the live call instead.
The socket never connects to a provider or captures a real device."""
import json
import math
from pathlib import Path
import struct
import tempfile
import wave

from browser import expect, sync_playwright
from flutter_reader import button, click, focus_field, open_reader, reading_server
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


def verify(engine, width, height):
    errors, wires, commands, pcm = [], [], [], []
    with reading_server() as (wp, book), engine.launch() as browser:
        def wire(socket):
            wires.append(socket)

            def receive(data):
                if isinstance(data, bytes):
                    pcm.append(data)
                    return
                command = json.loads(data)
                commands.append(command)
                if command["type"] == "open":
                    socket.send('{"type":"connected","numbered":true,"actions":["bookmark","note","back"],"live":true}')
            socket.on_message(receive)

        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")
        try:
            click(page, WORDS.clientReadingMode)
            expect(button(page, WORDS.readerTalk)).to_have_count(0)
            click(page, WORDS.clientCloseBook)
            changes = []

            def agents(route):
                if route.request.method == "PUT":
                    changes.append(route.request.post_data_json)
                route.fulfill(json={"chosen": "server", "agents": [dict(AGENT, allowed=bool(changes))]})
            page.route("**/api/v2/me/voice/agents", agents)
            page.route("**/api/v2/me/voice/agents/server", agents)
            undone = []

            def receipts(route):
                undone.append((route.request.method, route.request.url.rsplit("/", 1)[1]))
                route.fulfill(json=dict(id=undone[-1][1], action="bookmark", target="m", undone=True, undoable=False))
            page.route("**/api/v2/me/voice/actions/*", receipts)
            page.route_web_socket("**/api/v2/me/voice/live", wire)
            page.evaluate(SYNTHETIC)
            click(page, WORDS.libraryStart)
            click(page, WORDS.clientReadingMode)
            expect(button(page, WORDS.readerTalk)).to_be_visible()
            assert not wires
            click(page, WORDS.readerTalk)
            expect(page.get_by_text("Your voice and this passage go to voice.home:8000.").last).to_be_visible()
            assert not wires and not page.evaluate("device.starts")
            click(page, WORDS.voiceAllow)
            expect(button(page, WORDS.studyVoiceSpeak)).to_be_visible()
            assert not page.evaluate("device.starts") and not pcm
            assert changes == [dict(allowed=True, destination="voice.home:8000", saves=True, chosen=True)], changes
            expect(page.get_by_text("Your voice and this passage go to voice.home:8000.").last).to_be_visible()
            assert commands == [dict(type="open", bookId=book, href=commands[0]["href"], offset=0, replies="spoken",
                                     agent="server", language=commands[0]["language"], actions=["bookmark", "note", "back"], numbered=True,
                                     tracked=True, live=True, shows=True, saves=True)]
            assert commands[0]["href"]
            say = lambda **frame: wires[-1].send(json.dumps(frame))
            word = bytes([255, 63, 0, 192])
            click(page, WORDS.studyVoiceSpeak)
            expect(button(page, WORDS.composerMute)).to_be_visible()
            assert commands[-1] == dict(type="listen")
            asked = page.evaluate("device.asked")
            assert asked["echoCancellation"] and asked["noiseSuppression"] and asked["autoGainControl"], asked
            page.wait_for_function("device.played === 1")
            page.wait_for_timeout(900)
            assert not pcm, "the ready tone isn't sent as speech"
            page.evaluate("device.say()")
            page.wait_for_timeout(9000)
            page.evaluate("device.say()")
            assert pcm == [word, word], "the microphone stays open through a long pause"

            say(type="speech", turn=1, answer=0)
            say(type="heard", turn=1, text="Why?", final=True)
            say(type="speaking", answer=1)
            wires[-1].send(bytes(24 * 2 * 8000))
            say(type="answer", answer=1, text="To see the river from the old bridge.", final=True)
            expect(button(page, WORDS.settingsStop)).to_be_visible()
            page.evaluate("device.say()")
            assert len(pcm) == 3, "the reader is heard while the answer plays"
            page.wait_for_timeout(2500)
            say(type="speech", turn=2, answer=1)
            page.wait_for_function("device.cut === 1")
            say(type="speaking", answer=1)
            wires[-1].send(bytes(480))
            say(type="heard", turn=2, text="Who?", final=True)
            say(type="speaking", answer=2)
            wires[-1].send(bytes(480))
            say(type="answer", answer=2, text="Jory.", final=True)
            expect(page.get_by_text("Answer: Jory.").last).to_be_visible()
            assert page.evaluate("[device.played, device.starts, device.stops]") == [3, 1, 0]
            shown = page.locator("body").aria_snapshot()
            assert "To see" in shown and "old bridge" not in shown, shown[-900:]

            click(page, WORDS.composerMute)
            expect(button(page, WORDS.composerUnmute)).to_be_visible()
            page.evaluate("device.say()")
            assert commands[-1] == dict(type="mute", why="reader") and len(pcm) == 3 and page.evaluate("device.stops") == 1
            click(page, WORDS.studyVoiceTextOnly)
            field = page.get_by_role("textbox").last
            focus_field(page, field)
            page.keyboard.type("Who?")
            click(page, WORDS.composerSend)
            assert commands[-2:] == [dict(type="replies", mode="text"), dict(type="text", text="Who?")]
            wires[-1].send(bytes(480))
            click(page, WORDS.settingsStop)
            assert commands[-1] == dict(type="cancel")
            say(type="speaking", answer=3)
            wires[-1].send(bytes(480))
            say(type="answer", text="Too late.", final=True, answer=3)
            say(type="stopped", answer=3)
            click(page, WORDS.studyVoiceSpoken)
            focus_field(page, field)
            page.keyboard.type("And now?")
            click(page, WORDS.composerSend)
            say(type="speaking", answer=3)
            wires[-1].send(bytes(480))
            wires[-1].send('{"type":"outcome","id":"k1","action":"bookmark","state":"saved","undo":true}')
            expect(page.get_by_text(WORDS.voiceBookmarked).last).to_be_visible()
            click(page, WORDS.voiceUndo)
            expect(page.get_by_text(WORDS.voiceBookmarkUndone).last).to_be_visible()
            assert undone == [("DELETE", "k1")]
            here = dict(href=commands[0]["href"], offset=0)
            wires[-1].send(json.dumps(dict(type="question", id="n1", action="note", place=here, words="Mara lied",
                                           quote="A synthetic line.")))
            expect(page.get_by_text(WORDS.voiceNoteAsk).last).to_be_visible()
            assert not any(command["type"] == "confirm" for command in commands)
            click(page, WORDS.commonSave)
            assert commands[-1] == dict(type="confirm", id="n1", yes=True)
            assert "Note saved." not in page.locator("body").aria_snapshot()
            wires[-1].send('{"type":"outcome","id":"n1","action":"note","state":"saved","undo":true}')
            expect(page.get_by_text(WORDS.voiceNoteSaved).last).to_be_visible()
            wires[-1].send(json.dumps(dict(type="action", id="m1", action="back", place=here)))
            page.wait_for_timeout(500)
            assert commands[-1] == dict(type="performed", id="m1", done=True, playing=False, **here), commands[-1]
            assert "Back to where you were" not in page.locator("body").aria_snapshot()
            wires[-1].send(json.dumps(dict(type="outcome", id="m1", action="back", state="done", undo=True, playing=False,
                                           place=here)))
            expect(button(page, WORDS.voiceBackHere)).to_be_visible()
            assert page.evaluate("device.played") == 3
            assert "Too late." not in page.locator("body").aria_snapshot()
            click(page, WORDS.studyVoiceTextOnly)
            wires[-1].send('{"type":"dropped","code":"voice_dropped","reason":"The voice stopped. Tap Reconnect to try again."}')
            expect(button(page, WORDS.studyVoiceReconnect)).to_be_visible()
            assert page.evaluate("device.played") == 4 and len(wires) == 1, "a dropped call is heard once"
            click(page, WORDS.studyVoiceReconnect)
            expect(button(page, WORDS.studyVoiceSpeak)).to_be_visible()
            assert len(wires) == 2 and commands[-1]["replies"] == "text"
            page.evaluate("device.defer = true")
            click(page, WORDS.studyVoiceSpeak)
            click(page, WORDS.studyVoiceEnd)
            page.evaluate("device.allow()")
            page.wait_for_function("device.stops === 2")
            page.evaluate("device.say()")
            assert commands[-1] == dict(type="end") and len(pcm) == 3
            expect(button(page, WORDS.clientReadingMode)).to_be_visible()
            assert not errors, errors
            print(engine.name, "Talk gate, agreement, one start for several turns, talking over an answer, late audio, mute, bookmark, note, "
                  "move and Undo, PCM, transcript, text, reconnect and late permission passed", flush=True)
        except Exception:
            print(errors, page.locator("body").aria_snapshot()[-1250:], flush=True)
            raise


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
    errors, wires, pcm = [], [], []
    with reading_server() as (wp, _):
        def wire(socket):
            wires.append(socket)

            def receive(data):
                if isinstance(data, bytes):
                    pcm.append(data)
                elif json.loads(data)["type"] == "open":
                    socket.send('{"type":"connected","numbered":true,"live":true}')
            socket.on_message(receive)

        page = open_reader(browser, wp.origin, 834, 1194, errors, service_workers="block")
        click(page, WORDS.clientCloseBook)
        agents = {"chosen": "server", "agents": [dict(AGENT, allowed=True)]}
        page.route("**/api/v2/me/voice/agents", lambda route: route.fulfill(json=agents))
        page.route_web_socket("**/api/v2/me/voice/live", wire)
        page.evaluate(WATCH)
        click(page, WORDS.libraryStart)
        click(page, WORDS.clientReadingMode)
        click(page, WORDS.readerTalk)
        expect(button(page, WORDS.studyVoiceSpeak)).to_be_visible()
        page.wait_for_timeout(1000)
        assert not pcm and not page.evaluate("seen.tracks.length"), "nothing is captured before Speak"

        click(page, WORDS.studyVoiceSpeak)
        page.wait_for_timeout(2000)
        settings = page.evaluate("seen.tracks[0].getSettings()")
        assert settings["echoCancellation"] and settings["noiseSuppression"] and settings["autoGainControl"], settings
        seconds = sum(map(len, pcm)) / 48000
        assert 1 < seconds < 4, f"{seconds} s of 24 kHz sound arrived in about 2 s"
        loudest = max(abs(value) for (value,) in struct.iter_unpack("<h", b"".join(pcm)))
        assert loudest > 300, "the tone is heard"

        assert page.evaluate("seen.started") == 1, "the ready tone"
        for turn in (1, 2):
            before = len(pcm)
            for frame in (dict(type="speech", turn=turn, answer=turn - 1),
                          dict(type="heard", turn=turn, text=f"Question {turn}?", final=True),
                          dict(type="speaking", answer=turn)):
                wires[-1].send(json.dumps(frame))
            wires[-1].send(bytes(48000 * 6))
            page.wait_for_function(f"seen.started === {turn + 1}")
            page.wait_for_timeout(1000)
            assert len(pcm) > before + 4, "capture goes on while an answer plays"
            assert page.evaluate("seen.cut") == turn - 1, "the answer before was cut when the reader spoke"

        for name, ended in (("Mute", 1), ("End conversation", 2)):
            click(page, name)
            assert page.evaluate("seen.tracks.filter(track => track.readyState === 'ended').length") == ended
            before = len(pcm)
            page.wait_for_timeout(700)
            assert len(pcm) == before, f"nothing is captured after {name}"
            if name == "Mute":
                click(page, WORDS.composerUnmute)
                page.wait_for_timeout(700)
                assert len(pcm) > before, "Unmute listens again"
        assert not errors, errors
        print("chromium real capture through a fake microphone: continuous, processed, cut on speech, closed on mute and end",
              flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 834, 1194)
        verify(pw.webkit, 1194, 834)
        fake_microphone(pw)
