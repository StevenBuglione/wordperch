#!/usr/bin/env python3
"""Makes the drawn films in tests/fixtures/films: six seconds of a test pattern and a tone. Needs ffmpeg."""
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent / "films"
CHAPTERS = {"The Crossing": (0, 2000), "Somebody’s Lamp": (2000, 4500), "": (4500, 6000)}
KINDS = {
    "tide.mp4": ["-c:v", "libx264", "-c:a", "aac", "-b:a", "16k", "-movflags", "+faststart"],
    "tide.mkv": ["-c:v", "libx264", "-c:a", "libopus", "-b:a", "16k"],
    "tide.webm": ["-c:v", "libvpx-vp9", "-b:v", "8k", "-c:a", "libopus", "-b:a", "16k"],
}


def notes():
    lines = [";FFMETADATA1", "title=Tide"]
    for name, (start, end) in CHAPTERS.items():
        lines += ["[CHAPTER]", "TIMEBASE=1/1000", f"START={start}", f"END={end}"] + ([f"title={name}"] if name else [])
    return "\n".join(lines) + "\n"


def main():
    HERE.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        listed = Path(temp, "chapters.txt")
        listed.write_text(notes(), encoding="utf-8")
        for name, kind in KINDS.items():
            subprocess.run([
                "ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=96x54:rate=4:duration=6",
                "-f", "lavfi", "-i", "sine=frequency=220:duration=6:sample_rate=16000", "-i", str(listed),
                "-map", "0:v", "-map", "1:a", "-map_metadata", "2", "-map_chapters", "2", "-pix_fmt", "yuv420p",
                "-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact", "-ac", "1", *kind,
                str(HERE / name)], check=True)


if __name__ == "__main__":
    main()
