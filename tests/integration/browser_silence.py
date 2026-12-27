"""Play a clip with sound in real browsers and fail when one of them asks for a speaker, or when the clip stands still.

    CHROME_BIN=… WEBKIT_BIN=… FIREFOX_BIN=… python3 tests/integration/browser_silence.py [webkit chromium firefox]

It never uses this computer's sound. A socket of its own stands where the sound server would be and writes down who calls.
Each browser is told of that socket and started through browser.py, which must take it away again. WebKit is then started
without browser.py, to show that the socket does notice a browser that plays aloud.
"""
import os
from pathlib import Path
import socket
import sys
from tempfile import TemporaryDirectory
import threading
import time

from browser import PROGRAMS, _sync_playwright, sync_playwright
import silent

CLIPS = Path(__file__).resolve().parents[1] / "fixtures/films"
SECONDS = 3
PLAY = """async seconds => {
    const film = document.querySelector('video');
    film.volume = 1;
    await film.play();
    await new Promise(done => film.ontimeupdate = () => film.currentTime > .2 && done());
    const from = [performance.now(), film.currentTime];
    await new Promise(done => setTimeout(done, seconds * 1000));
    return {passed: (performance.now() - from[0]) / 1000, moved: film.currentTime - from[1], muted: film.muted,
            sound: film.webkitAudioDecodedByteCount ?? film.audioTracks?.length ?? film.mozHasAudio ?? null};
}"""


class Speaker:
    """Stands where PulseAudio would be, answers nobody and counts the callers."""
    def __init__(self, folder):
        self.path, self.callers = Path(folder) / "pulse/native", 0
        self.path.parent.mkdir()
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.bind(str(self.path))
        self.socket.listen()
        threading.Thread(target=self.wait, daemon=True).start()

    def wait(self):
        while True:
            caller, _ = self.socket.accept()
            self.callers += 1
            caller.close()

    def around(self, folder):
        """Every way to a speaker leads to this one, or nowhere."""
        given = {**os.environ, **silent.SILENT, "PULSE_SERVER": f"unix:{self.path}", "XDG_RUNTIME_DIR": str(folder)}
        given.pop("GST_PLUGIN_FEATURE_RANK")
        return given


def play(browser, kind="mp4"):
    page = browser.new_page()
    page.route("http://clip.test/", lambda route: route.fulfill(
        body=f"<button>Play</button><video src=film.{kind}>", content_type="text/html"))
    page.route("http://clip.test/film.*", lambda route: route.fulfill(path=CLIPS / f"tide.{kind}", content_type=f"video/{kind}"))
    page.goto("http://clip.test/")
    page.locator("button").click()
    return page.evaluate(PLAY, SECONDS)


def main(names):
    with TemporaryDirectory(prefix="wps-") as folder:
        speaker = Speaker(folder)
        around = speaker.around(folder)
        with sync_playwright() as pw:
            for name in names:
                with getattr(pw, name).launch(env=around) as browser:
                    seen = play(browser, "webm" if name == "firefox" else "mp4")
                print(f"{name}: {seen}, asked for a speaker {speaker.callers} times", flush=True)
                assert speaker.callers == 0, f"{name} asked for a speaker"
                assert not seen["muted"] and seen["sound"] != 0, f"{name} played no sound, so this proved nothing"
                assert abs(seen["moved"] - seen["passed"]) < .5, f"{name}'s clip didn't keep time"
        if "webkit" in names:
            with _sync_playwright() as pw, pw.webkit.launch(
                    env=around, executable_path=os.environ.get(PROGRAMS["webkit"])) as browser:
                play(browser)
            time.sleep(.5)
            print(f"webkit without the silence: asked for a speaker {speaker.callers} times", flush=True)
            assert speaker.callers, "The stand-in for the sound server noticed nobody, so this proved nothing"


if __name__ == "__main__":
    main(sys.argv[1:] or ["webkit", "chromium"])
