"""Check Firefox navigation and offline reading on Linux."""
import argparse
import os
from pathlib import Path
import re
import time

from browser import PROGRAMS, sync_playwright

from flutter_history import verify as history
from flutter_saved import verify as saved

NOTES_LIMIT = 9


def slow_notes(page):
    """Known failure #367: without WebGL the notebook's moving light holds up this one tap past its limit. The tap must
    still work, and with WebGL the limit holds. Every other step keeps its own limit."""
    webgl = page.evaluate("!!document.createElement('canvas').getContext('webgl2')")
    began = time.monotonic()
    page.get_by_role("button", name=re.compile("^All highlights and notes")).first.click(
        timeout=(NOTES_LIMIT if webgl else 60) * 1000)
    took = time.monotonic() - began
    if took > NOTES_LIMIT:
        print(f"known failure #367: the notes took {took:.0f} s to open without WebGL", flush=True)
    page.wait_for_timeout(600)


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    with sync_playwright() as pw:
        program = os.environ.get(PROGRAMS["firefox"]) or pw.firefox.executable_path
        if not Path(program).exists():
            print("NOT RUN: Firefox isn't installed. Set FIREFOX_BIN to Playwright's Firefox.")
            raise SystemExit
        with pw.firefox.launch() as browser:
            print("Firefox", browser.version, flush=True)
            history(browser, 402, 874, open_notes=slow_notes)
            history(browser, 1194, 834)
            saved(browser)
            saved(browser, comic=True)
