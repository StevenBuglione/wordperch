"""Check Firefox navigation and offline reading on Linux."""
import argparse

from playwright.sync_api import sync_playwright

from flutter_history import verify as history
from flutter_saved import verify as saved


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    with sync_playwright() as pw:
        with pw.firefox.launch() as browser:
            print("Firefox", browser.version, flush=True)
            history(browser, 402, 874)
            history(browser, 1194, 834)
            saved(browser)
            saved(browser, comic=True)
