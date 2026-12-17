"""Passage review in the native Flutter window on an isolated display. Synthetic accounts only."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from playwright.sync_api import sync_playwright
from flutter_passage import rollback, verify
from personal_passage import demo, library, virtual_display

WINDOW = demo.ROOT / "apps/flutter/build/approval-linux/wordperch_approval"


class Display:
    def __init__(self, display, directory, shots):
        # Prevent GTK from activating a desktop portal and mounting a document
        # store inside the disposable home while the fixture is shutting down.
        self.env = dict(DISPLAY=display, HOME=str(directory), LANG="C.UTF-8", PATH=os.environ["PATH"],
                        DBUS_SESSION_BUS_ADDRESS="disabled:", GTK_USE_PORTAL="0")
        self.shots = shots

    def run(self, *args):
        return subprocess.check_output(args, env=self.env, timeout=8, text=True).strip()

    def respond(self, name, *keys):
        window = self.run("xdotool", "search", "--onlyvisible", "--sync", "--name", "^WordPerch Personal$")
        assert window.isdecimal()
        self.run("xdotool", "windowfocus", "--sync", window)
        if name == "short":
            self.run("xdotool", "windowsize", "--sync", window, "370", "380")
        time.sleep(.45)
        for action in keys:
            assert self.run("xdotool", "getwindowfocus") == window
            if action != "Tab" and self.shots:
                self.run("import", "-window", window, str(self.shots / (name + ".png")))
            if action == "close":
                self.run("xdotool", "key", "alt+F4")
            else:
                self.run("xdotool", "key", action)
            time.sleep(.18)

    def cancel(self, name, key=None):
        request = dict(account=2, model="Birch", passage="Elin brought the atlas. " * 15,
                       expires=int(time.time()) + (12 if key else 3))
        with subprocess.Popen([WINDOW], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as window:
            try:
                window.stdin.write(json.dumps(request).encode())
                window.stdin.close()
                self.respond(name, *([key] if key else []))
                status = window.wait(timeout=6)
                assert not window.stdout.read()
                assert status == 0
            finally:
                if window.poll() is None:
                    window.kill()


def run(shots):
    if shots:
        shots.mkdir(mode=0o700, parents=True)
    with virtual_display() as display, tempfile.TemporaryDirectory() as tmp, sync_playwright() as browsers:
        screen = Display(display, tmp, shots)
        screen.cancel("short", "Escape")
        # Send a normal window manager close on this disposable X display.
        manager = subprocess.Popen(["openbox", "--sm-disable"], env=screen.env,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            screen.cancel("closed", "close")
        finally:
            demo.stop(manager)
        screen.cancel("expired")
        for engine in (browsers.chromium, browsers.webkit):
            def decide(allow):
                action = "allow" if allow else "cancel"
                screen.respond(engine.name + "-" + action, *(["Tab"] if allow else []), "Return")

            with engine.launch() as browser, library(rollback, flutter=True) as fixture:
                wp, reader, _, connector, base, _ = fixture
                classes = demo.ROOT / "apps/connector/build/classes/kotlin/test"
                cp = os.pathsep.join((str(classes), str(Path(connector).parents[1] / "lib/*")))
                host = subprocess.Popen(["java", f"-Dwp.fixture.flutter={WINDOW}", "-cp", cp,
                                         "wordperch.connector.PassageFixture", wp.origin],
                                        env=dict(base, DISPLAY=display), stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, text=True)
                try:
                    verify(browser, wp, reader, host, decide)
                finally:
                    host.stdin.close()
                    demo.stop(host)
            print(engine.name, "native Cancel and Allow once, save, revoke and rollback passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path)
    run(parser.parse_args().screens)
