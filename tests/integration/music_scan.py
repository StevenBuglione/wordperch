"""Measures how long the server takes to read a large music folder, and the memory it needs (#113). Not a test: nothing
runs it but a person.

    WORDPERCH_RUST_SERVER=target/gate/wordperch python3 tests/integration/music_scan.py --tracks 20000

It starts a disposable server (serve.py), fills a folder with generated tones that each have their own title, artist and
album, most with a cover, gets the Music files plugin and adds the folder as the owner does, and samples the server and
its helper until every track is read. Then it times a look that finds nothing new, the lists, a search and the start of a
stream (#337).
"""
from argparse import ArgumentParser
from pathlib import Path
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
import time
from urllib.request import Request, urlopen

PLUGIN = "wordperch-music-files"
HERE = Path(__file__).resolve().parent
FIXTURES = HERE.parent / "fixtures/music"


def frame(name, body):
    return name.encode() + struct.pack(">IH", len(body), 0) + body


def mp3(sound, cover, title, artist, album, number):
    """The fixture's sound with an ID3v2.3 tag of its own."""
    texts = {"TIT2": title, "TPE1": artist, "TALB": album, "TRCK": str(number), "TYER": "2024", "TCON": "Ambient"}
    tag = b"".join(frame(name, b"\x00" + text.encode("latin-1")) for name, text in texts.items())
    tag += frame("APIC", b"\x00image/png\x00\x03\x00" + cover)
    size = len(tag)
    return b"ID3\x03\x00\x00" + bytes(size >> shift & 127 for shift in (21, 14, 7, 0)) + tag + sound


def wav(sound, title, artist, album, number):
    """The fixture's sound with an INFO list of its own."""
    texts = {"INAM": title, "IART": artist, "IPRD": album, "ITRK": str(number)}
    info = b"INFO"
    for name, text in texts.items():
        value = text.encode("latin-1") + b"\x00"
        info += name.encode() + struct.pack("<I", len(value)) + value + b"\x00" * (len(value) % 2)
    body = b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 16000, 32000, 2, 16)
    body += b"LIST" + struct.pack("<I", len(info)) + info + b"data" + struct.pack("<I", len(sound)) + sound
    return b"RIFF" + struct.pack("<I", len(body)) + body


def fill(folder, tracks):
    original = (FIXTURES / "tide.mp3").read_bytes()
    start = 10 + sum(byte << shift for byte, shift in zip(original[6:10], (21, 14, 7, 0)))
    sound, cover, quiet = original[start:], (FIXTURES / "cover.png").read_bytes(), bytes(16000)
    for index in range(tracks):
        album = index // 12
        home = folder / f"Artist {album // 8:04d}" / f"Album {album:04d}"
        home.mkdir(parents=True, exist_ok=True)
        names = (f"Song {index:05d}", f"Artist {album // 8:04d}", f"Album {album:04d}", index % 12 + 1)
        if index % 4:
            (home / f"{index % 12 + 1:02d}.mp3").write_bytes(mp3(sound, cover, *names))
        else:
            (home / f"{index % 12 + 1:02d}.wav").write_bytes(wav(quiet, *names))


def memory(pid, field):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith(field + ":"):
                return int(line.split()[1]) / 1024
    except (FileNotFoundError, ProcessLookupError):
        pass
    return 0


def helpers(pid):
    """The server's content helpers. A child that hasn't become one yet still counts the server's own memory."""
    found = []
    try:
        for task in Path(f"/proc/{pid}/task").iterdir():
            for child in (task / "children").read_text().split():
                if os.readlink(f"/proc/{child}/exe").endswith("wordperch-content-helper"):
                    found.append(int(child))
    except (FileNotFoundError, ProcessLookupError):
        pass
    return found


class Sampler:
    """The most memory the server and one helper used while it runs."""

    def __init__(self, pid):
        self.pid, self.server, self.helper, self.done = pid, 0, 0, threading.Event()
        threading.Thread(target=self.watch, daemon=True).start()

    def watch(self):
        while not self.done.wait(.002):
            self.server = max(self.server, memory(self.pid, "VmRSS"))
            self.helper = max([self.helper, *(memory(child, "VmHWM") for child in helpers(self.pid))])


def main():
    parser = ArgumentParser()
    parser.add_argument("--tracks", type=int, default=20_000)
    arg = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="wordperch-music-") as temporary:
        out = Path(temporary) / "server.json"
        serve = subprocess.Popen([sys.executable, HERE / "serve.py", "--out", out], stdin=subprocess.PIPE)
        try:
            while not out.exists() or not out.read_text().endswith("}\n"):
                if serve.poll() is not None:
                    sys.exit("music_scan: the server didn't start")
                time.sleep(.2)
            measure(json.loads(out.read_text()), arg.tracks)
        finally:
            serve.stdin.close()
            serve.wait(60)


def measure(found, tracks):
    server = found["servers"][0]
    environment = Path(f"/proc/{server['pid']}/environ").read_bytes().split(b"\0")
    root = next(Path(os.fsdecode(entry.split(b"=", 1)[1])) for entry in environment if entry.startswith(b"WORDPERCH_SHARED_DIR="))

    def call(path, method="GET", body=None, cookie="owner_cookie"):
        request = Request(f"{server['origin']}/api/v2/{path}", method=method,
                          data=None if body is None else json.dumps(body).encode(),
                          headers={"Origin": server["origin"], "Cookie": found[cookie], "Content-Type": "application/json"})
        with urlopen(request, timeout=60) as answer:
            return answer.read()

    def folder():
        return json.loads(call(f"admin/plugins/{PLUGIN}/folders"))["folders"][0]

    offers = json.loads(call("admin/marketplace"))["items"]
    offer = next(offer for offer in offers if offer["id"] == PLUGIN)
    call(f"admin/marketplace/{PLUGIN}/get", "POST", {"version": offer["version"], "permissions": offer["permissions"]})
    while not json.loads(call("admin/music"))["sources"]:
        time.sleep(.1)

    print(f"writing {tracks} tracks", flush=True)
    fill(root / "Large", tracks)
    size = sum(path.stat().st_size for path in (root / "Large").rglob("*.*") if path.is_file())
    before, sampler, began = memory(server["pid"], "VmRSS"), Sampler(server["pid"]), time.monotonic()
    call(f"admin/plugins/{PLUGIN}/folders", "POST", {"directory": "Large"})
    listed = None
    while True:
        now = folder()
        if now.get("lookedAt") and listed is None:
            listed = time.monotonic() - began
        if now["ready"] == tracks and now["waiting"] == 0:
            break
        if time.monotonic() - began > 1800:
            sys.exit(f"music_scan: not finished in 30 minutes: {now}")
        time.sleep(.2)
    took = time.monotonic() - began
    sampler.done.set()
    print(f"{tracks} tracks, {size / 2**20:.0f} MiB: every tag read in {took:.1f} s ({tracks / took:.0f} a second); "
          f"the list was complete after {listed:.1f} s")
    print(f"server memory {before:.0f} MiB before, {sampler.server:.0f} MiB at most; one helper {sampler.helper:.0f} MiB at most")
    me = json.loads(call("me", cookie="reader_cookie"))["id"]
    call(f"admin/music/sources/{PLUGIN}/readers", "PUT", {"readers": [me]})
    time.sleep(3)
    marked, began = folder()["lookedAt"], time.monotonic()
    call(f"admin/plugins/{PLUGIN}/look", "POST")
    while folder()["lookedAt"] == marked:
        time.sleep(.01)
    print(f"a look that finds nothing new: {time.monotonic() - began:.2f} s")
    hits = json.loads(call(f"me/music/{PLUGIN}/items?view=search&q=song%20{tracks - 1:05d}", cookie="reader_cookie"))
    song = hits["items"][0]["id"]
    for name, path in (("first page of tracks", "items?view=tracks"), ("albums", "items?view=albums"),
                       ("search", f"items?view=search&q=song%20{tracks - 1:05d}"),
                       ("search that finds many", "items?view=search&q=song"), ("a cover", f"items/{song}/artwork?size=320"),
                       ("start of a stream", f"items/{song}/audio")):
        times = []
        for _ in range(20):
            began = time.monotonic()
            call(f"me/music/{PLUGIN}/{path}", cookie="reader_cookie")
            times.append((time.monotonic() - began) * 1000)
        print(f"{name}: {sorted(times)[10]:.1f} ms")


if __name__ == "__main__":
    main()
