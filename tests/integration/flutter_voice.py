"""Synthetic reader voice. The socket never connects to a provider or captures a device."""
import json

from playwright.sync_api import expect, sync_playwright
from flutter_reader import button, click, focus_field, open_reader, reading_server

# Override capture before opening the reader. This is a deterministic device
# at 48 kHz. A user gesture still has to open each listening window.
SYNTHETIC = """() => {
  const log = window.device = { starts: 0, stops: 0, played: 0, defer: false };
  const stream = () => ({getTracks: () => [{stop() { log.stops++; }}]});
  Object.defineProperty(navigator, 'mediaDevices', {value: {getUserMedia: () => {
    log.starts++;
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
      processor.connect = () => processor.onaudioprocess({
        inputBuffer: {getChannelData: () => new Float32Array([.25, .75, -.25, -.75])}
      });
      return processor;
    }
    createBuffer(c, n, hz) {
      if (c !== 1 || hz !== 24000) throw Error('wrong reply format');
      return {getChannelData: () => new Float32Array(n), duration: n/hz};
    }
    createBufferSource() {
      return {...node(), start(){ log.played++; setTimeout(() => this.onended(), 400); }, stop(){}};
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
                    socket.send('{"type":"connected","numbered":true,"actions":["bookmark","note","back"]}')
            socket.on_message(receive)

        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")
        try:
            click(page, "Reading mode")
            expect(button(page, "Talk")).to_have_count(0)
            click(page, "Close book")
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
            click(page, "Start" if width < 900 else "Start reading")
            click(page, "Reading mode")
            expect(button(page, "Talk")).to_be_visible()
            assert not wires
            click(page, "Talk")
            expect(page.get_by_text("Your voice and this passage go to voice.home:8000.").last).to_be_visible()
            assert not wires and not page.evaluate("device.starts")
            click(page, "Allow and talk")
            expect(button(page, "Speak")).to_be_visible()
            assert not page.evaluate("device.starts") and not pcm
            assert changes == [dict(allowed=True, destination="voice.home:8000", chosen=True)], changes
            expect(page.get_by_text("Your voice and this passage go to voice.home:8000.").last).to_be_visible()
            assert commands == [dict(type="open", bookId=book, href=commands[0]["href"], offset=0, replies="spoken",
                                     agent="server", language=commands[0]["language"], actions=["bookmark", "note", "back"], numbered=True,
                                     tracked=True)]
            assert commands[0]["href"]
            click(page, "Speak")
            expect(button(page, "Stop listening")).to_be_visible()
            assert pcm == [bytes([255, 63, 0, 192])]
            wires[-1].send('{"type":"heard","text":"Why?","final":true}')
            wires[-1].send('{"type":"answer","text":"To see."}')
            wires[-1].send('{"type":"speaking","answer":1}')
            wires[-1].send(bytes(240))
            wires[-1].send('{"type":"answer","text":"To see.","final":true}')
            expect(button(page, "Speak")).to_be_visible()
            assert page.evaluate("device.stops === 1 && device.played === 1")
            expect(page.get_by_text("Answer: To see.").last).to_be_visible()
            click(page, "Text only")
            field = page.get_by_role("textbox").last
            focus_field(page, field)
            page.keyboard.type("Who?")
            click(page, "Send")
            assert commands[-2:] == [dict(type="replies", mode="text"), dict(type="text", text="Who?")]
            wires[-1].send(bytes(480))
            click(page, "Stop")
            assert commands[-1] == dict(type="cancel")
            wires[-1].send('{"type":"speaking","answer":2}')
            wires[-1].send(bytes(480))
            wires[-1].send('{"type":"answer","text":"Too late.","final":true,"answer":2}')
            wires[-1].send('{"type":"stopped","answer":2}')
            click(page, "Spoken answers")
            focus_field(page, field)
            page.keyboard.type("And now?")
            click(page, "Send")
            wires[-1].send('{"type":"speaking","answer":2}')
            wires[-1].send(bytes(480))
            wires[-1].send('{"type":"outcome","id":"k1","action":"bookmark","state":"saved","undo":true}')
            expect(page.get_by_text("Bookmark added.").last).to_be_visible()
            click(page, "Undo")
            expect(page.get_by_text("Bookmark removed.").last).to_be_visible()
            assert undone == [("DELETE", "k1")]
            here = dict(href=commands[0]["href"], offset=0)
            wires[-1].send(json.dumps(dict(type="question", id="n1", action="note", place=here, words="Mara lied",
                                           quote="A synthetic line.")))
            expect(page.get_by_text("Save this note?").last).to_be_visible()
            assert not any(command["type"] == "confirm" for command in commands)
            click(page, "Save")
            assert commands[-1] == dict(type="confirm", id="n1", yes=True)
            assert "Note saved." not in page.locator("body").aria_snapshot()
            wires[-1].send('{"type":"outcome","id":"n1","action":"note","state":"saved","undo":true}')
            expect(page.get_by_text("Note saved.").last).to_be_visible()
            wires[-1].send(json.dumps(dict(type="action", id="m1", action="back", place=here)))
            page.wait_for_timeout(500)
            assert commands[-1] == dict(type="performed", id="m1", done=True, playing=False, **here), commands[-1]
            assert "Back to where you were" not in page.locator("body").aria_snapshot()
            wires[-1].send(json.dumps(dict(type="outcome", id="m1", action="back", state="done", undo=True, playing=False,
                                           place=here)))
            expect(button(page, "Back to where you were")).to_be_visible()
            assert page.evaluate("device.played") == 1
            assert "Too late." not in page.locator("body").aria_snapshot()
            click(page, "Text only")
            wires[-1].send('{"type":"dropped","code":"voice_dropped","reason":"The voice stopped. Tap Reconnect to try again."}')
            expect(button(page, "Reconnect")).to_be_visible()
            assert page.evaluate("device.played") == 1 and len(wires) == 1
            click(page, "Reconnect")
            expect(button(page, "Speak")).to_be_visible()
            assert len(wires) == 2 and commands[-1]["replies"] == "text"
            page.evaluate("device.defer = true")
            click(page, "Speak")
            click(page, "End conversation")
            page.evaluate("device.allow()")
            page.wait_for_function("device.stops === 2")
            assert commands[-1] == dict(type="end") and len(pcm) == 1
            expect(button(page, "Reading mode")).to_be_visible()
            assert not errors, errors
            print(engine.name, "Talk gate, agreement, late audio, bookmark, note, move and Undo, explicit capture, PCM, transcript, text, reconnect and late permission passed", flush=True)
        except Exception:
            print(errors, page.locator("body").aria_snapshot()[-1250:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 402, 874)
        verify(pw.webkit, 1194, 834)
