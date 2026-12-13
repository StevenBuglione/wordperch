"""Check remote focus in the TV Inbox while it loads, fails and recovers, on a disposable Android TV.

No physical device, private server or provider. The packaged server is frozen to hold the Inbox in
its loading state, then stopped so the request fails, then restarted on the same state.
"""
import argparse
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_emulator import emulator_app
from intelligence_demo import fixture_server, stop, wait_for_server
from tv_study import Remote


class Focus(Remote):
    def focused(self):
        """The text and descriptions of the focused node and everything inside it."""
        for _ in range(20):
            try:
                if b"dumped to:" in self.adb("shell", "uiautomator", "dump", "/data/local/tmp/inbox.xml"):
                    root = ElementTree.fromstring(self.adb("exec-out", "cat", "/data/local/tmp/inbox.xml"))
                    return [v for e in root.iter("node") if e.get("focused") == "true"
                            for n in e.iter("node") for v in (n.get("text"), n.get("content-desc")) if v]
            except (ElementTree.ParseError, subprocess.SubprocessError):
                pass
            time.sleep(.3)
        raise AssertionError("TV UI hierarchy unavailable")

    def expect(self, name, *labels, seconds=15):
        """Wait until the remote's focus is on a control named by one of [labels]."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            seen = self.focused()
            if any(s.startswith(label) for s in seen for label in labels):
                if self.screens:
                    (self.screens / (name + ".png")).write_bytes(self.adb("exec-out", "screencap", "-p"))
                print("Passed", name, flush=True)
                return
            time.sleep(.3)
        raise AssertionError(f"TV focus did not reach {' or '.join(labels)} for {name}; focused: {seen}")

    def to_bell(self):
        """Move along the top row to the Inbox button."""
        self.press("up", "up", "up")
        for _ in range(10):
            if any(s.startswith("Inbox") for s in self.focused()):
                return
            self.press("right")
        raise AssertionError("The remote could not reach the Inbox button")


def main(screens):
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    if screens:
        screens.mkdir(mode=0o700, parents=True)
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env,
                                           stderr=subprocess.DEVNULL, text=True).strip()

        def start():
            # A new session keeps the JVM out of the test's signals, so it can be frozen alone.
            process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                       start_new_session=True)
            wait_for_server(wp, process)
            return process

        admin("init-key")
        owner = admin("claim")
        process = start()
        try:
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            with emulator_app(tmp, tv=True) as adb:
                tv = Focus(adb, screens)
                tv.pair(env["WORDPERCH_PORT"], wp, reader)
                tv.wait("home", lambda texts: "Home" in texts)
                tv.to_bell()

                # Loading: a server that accepts the connection but never answers.
                os.killpg(process.pid, signal.SIGSTOP)
                try:
                    tv.press("center")
                    tv.expect("inbox-loading", "Close")
                    tv.press("center")
                    tv.expect("inbox-closed", "Inbox")
                finally:
                    os.killpg(process.pid, signal.SIGCONT)

                # Failure: the server is gone, so the request is refused.
                stop(process)
                tv.press("center")
                tv.expect("inbox-failed", "Try again")

                # Recovery: the same server returns, and Try again moves focus into the panel.
                process = start()
                tv.press("center")
                # A fresh library has no news: the empty panel still gives the remote a visible control.
                tv.wait("inbox-loaded", lambda texts: "Nothing new" in texts, focus="Close")
                if screens:
                    (screens / "inbox-loaded.png").write_bytes(adb("exec-out", "screencap", "-p"))
                print("Passed inbox-loaded", flush=True)
                tv.press("back")
                tv.expect("inbox-back", "Inbox")
        finally:
            stop(process)
    print("Passed TV Inbox focus while loading, after a failure and after recovery")


if __name__ == "__main__":
    # CI-style process cancellation must unwind the temporary AVD and JVM too.
    signal.signal(signal.SIGTERM, lambda number, _: sys.exit(128 + number))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New directory for synthetic captures")
    main(parser.parse_args().screens)
