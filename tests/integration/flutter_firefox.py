"""Check Firefox navigation and offline reading on Linux."""
import argparse
import os
from pathlib import Path

from browser import PROGRAMS, sync_playwright

from flutter_history import verify as history
from flutter_saved import verify as saved

if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    with sync_playwright() as pw:
        program = os.environ.get(PROGRAMS["firefox"]) or pw.firefox.executable_path
        if not Path(program).exists():
            print("Firefox isn't installed. Set FIREFOX_BIN to Playwright's Firefox.")
            raise SystemExit(77)  # tools/dev/test-files names the check as not run
        with pw.firefox.launch() as browser:
            print("Firefox", browser.version, flush=True)
            history(browser, 402, 874)
            history(browser, 1194, 834)
            saved(browser)
            saved(browser, comic=True)
