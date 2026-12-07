"""Drive a fresh Even Hub Simulator window loaded with perch-menu.html."""

import argparse
import json
from pathlib import Path
import subprocess
import time
from urllib.request import Request, urlopen


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=5415)
    parser.add_argument("--screenshots", type=Path, default=Path("build/perch-menu"))
    args = parser.parse_args()
    args.screenshots.mkdir(parents=True, exist_ok=True)
    base = f"http://127.0.0.1:{args.port}"

    def wait_for(name, *expected):
        deadline = time.monotonic() + 10
        observed = ""
        while time.monotonic() < deadline:
            with urlopen(base + "/api/screenshot/glasses", timeout=5) as response:
                raw = response.read()
            screenshot = args.screenshots / f"{name}.png"
            screenshot.write_bytes(raw)
            crop = ["-crop", "242x288+0+0", "+repage"] if name.endswith("-menu") else []
            clean = subprocess.check_output(
                ["magick", "png:-", "-background", "black", "-alpha", "remove",
                 "-alpha", "off", *crop, "-channel", "G", "-separate", "+channel",
                 "-negate", "-threshold", "47%", "-resize", "200%", "png:-"],
                input=raw,
            )
            observed = subprocess.check_output(
                ["tesseract", "stdin", "stdout", "--psm", "6"],
                input=clean, stderr=subprocess.DEVNULL,
            ).decode()
            if all(label.casefold() in observed.casefold() for label in expected):
                print(f"Verified {name}", flush=True)
                return
            time.sleep(0.25)
        raise SystemExit(f"{name} expected {expected}, saw {observed!r}")

    def press(*actions):
        for action in actions:
            request = Request(
                base + "/api/input", json.dumps({"action": action}).encode(),
                headers={"Content-Type": "application/json"},
            )
            with urlopen(request, timeout=5) as response:
                if not json.load(response).get("ok"):
                    raise RuntimeError(f"Simulator rejected {action}")

    wait_for("reader", "Dune", "Chapter 2")
    press("context_menu")
    wait_for("reader-menu", "uick actions", "Talk to assistant", "Library")
    press("down", "down", "click")
    wait_for("library", "Library", "By Title")
    press(*(["down"] * 4))
    wait_for("scrolled-library", "Downloaded")
    press("context_menu")
    wait_for("library-menu", "uick actions", "Talk to assistant", "Back to book")
    press("down", "down", "click")
    wait_for("returned-reader", "Dune", "Chapter 2")
    press("click")
    wait_for("playback", "sandworm")
    press("context_menu")
    wait_for("playback-menu", "uick actions", "Talk to assistant", "Library")


if __name__ == "__main__":
    main()
