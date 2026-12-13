"""Check the remote's path around the featured book on TV Home, on a disposable Android TV.

From the featured book's main button, Up reaches the tab bar and Down comes back. Down moves into the first row, and
Up from a card along it, past the featured book's buttons, returns to the main button. No physical device, private
server or provider is involved.
"""
import argparse
from pathlib import Path
import signal
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_emulator import emulator_app
from intelligence_demo import fixture_server, sample_publication, stop, synthetic_reading, wait_for_server
from tv_inbox import Focus
from two_devices import BOOK


def main(screens):
    if not __debug__:
        raise RuntimeError("This check requires Python assertions")
    if screens:
        screens.mkdir(mode=0o700, parents=True)
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication(BOOK)

        def admin(action):
            return subprocess.check_output([server, "admin", action], env=env,
                                           stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        owner = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=owner, name="Synthetic"), status=201)
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            # One book the reader has started, so Home features it above the rows.
            synthetic_reading(tmp / "db", in_context=True,
                              open_book=lambda b: wp.request(f"books/{b}/prepare", method="POST", session=reader)[0])
            with emulator_app(tmp, tv=True) as adb:
                tv = Focus(adb, screens)
                tv.pair(env["WORDPERCH_PORT"], wp, reader)
                tv.wait("home", lambda texts: "Home" in texts)
                main_button = next(s for s in tv.focused() if s.endswith("reading"))
                print("Featured book's main button:", main_button, flush=True)

                tv.press("up")
                tv.expect("tab-bar", "Home")
                tv.press("down")
                tv.expect("back-to-featured", main_button)

                tv.press("down")
                first_row = tv.focused()
                assert first_row and main_button not in first_row, first_row
                # The next card along, past the left edge of the featured book's second button.
                tv.press("right")
                along = tv.focused()
                assert along and along != first_row and main_button not in along, (first_row, along)
                print("From", first_row[:1], "along the first row to", along[:1], flush=True)
                if screens:
                    (screens / "along-row.png").write_bytes(adb("exec-out", "screencap", "-p"))
                tv.press("up")
                tv.expect("up-from-row", main_button)
        finally:
            stop(process)
    print("Passed TV Home focus around the featured book")


if __name__ == "__main__":
    # CI-style process cancellation must unwind the temporary AVD and JVM too.
    signal.signal(signal.SIGTERM, lambda number, _: sys.exit(128 + number))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens", type=Path, help="New private folder for screenshots of each step")
    main(parser.parse_args().screens)
