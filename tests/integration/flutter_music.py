"""Chooses and plays the owner's music with the app's own code against a disposable server (#113).

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_music.py
    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/flutter_music.py --serve music.json

serve.py starts the server and makes the music: generated tones, a playlist, a cover and a damaged file. The probe gets
the Music files plugin and adds the folder as the owner, picks an album for the book as a reader, plays it and compares every byte with the file.

With --serve the server keeps running for flutter_music_apple.py until its input closes. Two tones of a minute join the
folder then, with a playlist named Long.
"""
from pathlib import Path
import argparse
import array
import contextlib
import json
import math
import os
import subprocess
import sys
import tempfile
import time
import wave

HERE = Path(__file__).resolve().parent


@contextlib.contextmanager
def serving():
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
                         if entry.startswith(b"WORDPERCH_SHARED_DIR="))
            yield {"origin": server["origin"], "book": found["book"],
                   "cookies": f"{found['reader_cookie']}; {found['owner_cookie']}"}, Path(music) / "Sound"
        finally:
            serve.stdin.close()
            serve.wait(60)


def tone(path, pitch, seconds=60, rate=16000):
    with wave.open(str(path), "wb") as sound:
        sound.setparams((1, 2, rate, 0, "NONE", ""))
        sound.writeframes(array.array("h", (int(1500 * math.sin(2 * math.pi * pitch * n / rate))
                                            for n in range(seconds * rate))).tobytes())


def hold(out):
    with serving() as (server, sound):
        for name, pitch in (("Low tone", 220), ("High tone", 330)):
            tone(sound / f"{name}.wav", pitch)
        (sound / "Long.m3u").write_text("#EXTM3U\nLow tone.wav\nHigh tone.wav\n")
        out.write_text(json.dumps(server))
        print("flutter_music: serving", flush=True)
        with contextlib.suppress(KeyboardInterrupt):
            sys.stdin.read()


def probe():
    with serving() as (server, sound):
        subprocess.run(["flutter", "test", "--no-pub", "tool/music_probe.dart"], cwd=HERE.parents[1] / "apps/flutter",
                       check=True, timeout=300, env={
                           **os.environ, "WORDPERCH_PROBE_SERVER": server["origin"], "WORDPERCH_PROBE_BOOK": server["book"],
                           "WORDPERCH_PROBE_MUSIC": str(sound), "WORDPERCH_PROBE_COOKIES": server["cookies"]})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--serve", type=Path, help="keep the server and write its address here")
    arg = parser.parse_args()
    if arg.serve:
        hold(arg.serve)
    else:
        probe()
