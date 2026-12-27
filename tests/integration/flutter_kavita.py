"""Verify a cross-browser handoff on a disposable stock Kavita and WordPerch server."""
from contextlib import contextmanager
import json
import os
import re
from pathlib import Path
import signal
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402  Keep credentials and personal services outside the fixture.
from flutter_reader import accessible, button, click, expect, sign_in, sync_playwright  # noqa: E402
from wording import WORDS


@contextmanager
def sample():
    with TemporaryDirectory() as folder, socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
        probe.close()
        # Never inherit a private library, state path, or server origin; only which server to run (servers.py).
        env = {k: v for k, v in os.environ.items()
               if not k.startswith("WORDPERCH_") or k in ("WORDPERCH_TEST_SERVER", "WORDPERCH_RUST_SERVER")}
        env.update(WORDPERCH_DEV_STATE=folder, WORDPERCH_DEV_PORT=str(port),
                   WORDPERCH_TEST="1", WORDPERCH_TEST_HOME=str(sealed_tests.HOME))
        command = [sys.executable, "-I", "tools/dev/stack.py"]
        with subprocess.Popen(command, cwd=ROOT, env=env, stdout=subprocess.DEVNULL) as proc:
            try:
                deadline = time.monotonic() + 160
                while True:
                    if proc.poll() is not None or time.monotonic() > deadline:
                        raise RuntimeError("The sample development stack did not start")
                    info = next(Path(folder).glob("run-*/stack.json"), None)
                    if info:
                        try:
                            data = json.loads(info.read_text())
                            break
                        except json.JSONDecodeError:
                            pass  # The stack is still writing the file.
                    time.sleep(.25)
                origin = f"http://127.0.0.1:{port}"
                assert data["server"] == origin and len(data["books"]) == 10
                yield origin, json.loads((info.parent / "reader.json").read_text())
            finally:
                if proc.poll() is None:
                    proc.send_signal(signal.SIGINT)
                status = proc.wait(timeout=60)
        assert status == 0 and not list(Path(folder).glob("run-*"))


def open_sample(browser, origin, reader):
    page = browser.new_page(viewport={"width": 1194, "height": 834})
    page.set_default_timeout(15000)
    page.goto(origin + "/reader/")
    assert page.locator('meta[name=wordperch-flutter-reader]').count() == 1
    accessible(page)
    sign_in(page, **reader)
    click(page, WORDS.libraryStart)
    return page


def verify():
    with sample() as (origin, reader), sync_playwright() as pw:
        with pw.chromium.launch() as browser:
            page = open_sample(browser, origin, reader)
            click(page, WORDS.libraryStart)
            expect(button(page, WORDS.clientReadingMode)).to_be_visible(timeout=20000)
            page.keyboard.press("PageDown")
            page.wait_for_timeout(600)
            click(page, WORDS.clientAddBookmark)
            expect(button(page, WORDS.readerRemoveBookmark)).to_be_visible()
            click(page, WORDS.clientCloseBook)
            expect(button(page, WORDS.libraryContinueReading)).to_be_visible(timeout=12000)
        with pw.webkit.launch() as browser:
            page = open_sample(browser, origin, reader)
            click(page, WORDS.libraryContinueReading)
            # The book's title shows only once it loads (its series' first), and Home's first heading may be "Since
            # you last read": the bookmark set in Chromium is what shows the same book reopened.
            expect(page.get_by_role("button", name=re.compile(", About the book$")).first).to_be_visible(timeout=20000)
            expect(button(page, WORDS.readerRemoveBookmark)).to_be_visible()
            click(page, WORDS.readerRemoveBookmark)
            expect(button(page, WORDS.clientAddBookmark)).to_be_visible()
    print("Stock Kavita, Chromium page turn and bookmark, WebKit resume and removal passed.")


if __name__ == "__main__":
    verify()
