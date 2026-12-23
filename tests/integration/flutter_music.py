"""Chooses and plays the owner's music with the app's own code against a disposable server (#113).

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_music.py

serve.py starts the server and makes the music: generated tones, a playlist, a cover and a damaged file. The probe adds
the folder as the owner, picks an album for the book as a reader, plays it and compares every byte with the file.
"""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent


def run():
    with tempfile.TemporaryDirectory(prefix="wordperch-music-") as temporary:
        out = Path(temporary) / "server.json"
        serve = subprocess.Popen([sys.executable, HERE / "serve.py", "--out", out], stdin=subprocess.PIPE)
        try:
            while not out.exists() or not out.read_text().endswith("}\n"):
                if serve.poll() is not None:
                    sys.exit("flutter_music: the server didn't start")
                time.sleep(.2)
            found = json.loads(out.read_text())
            server = found["servers"][0]
            environment = Path(f"/proc/{server['pid']}/environ").read_bytes().split(b"\0")
            music = next(os.fsdecode(entry.split(b"=", 1)[1]) for entry in environment
                         if entry.startswith(b"WORDPERCH_MUSIC_DIR="))
            subprocess.run(["flutter", "test", "--no-pub", "tool/music_probe.dart"], cwd=HERE.parents[1] / "apps/flutter",
                           check=True, timeout=300, env={
                               **os.environ, "WORDPERCH_PROBE_SERVER": server["origin"], "WORDPERCH_PROBE_BOOK": found["book"],
                               "WORDPERCH_PROBE_MUSIC": str(Path(music) / "Sound"),
                               "WORDPERCH_PROBE_COOKIES": f"{found['reader_cookie']}; {found['owner_cookie']}"})
        finally:
            serve.stdin.close()
            serve.wait(60)


if __name__ == "__main__":
    run()
