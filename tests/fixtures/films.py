#!/usr/bin/env python3
"""Makes the drawn films in tests/fixtures/films: a test pattern and a tone. Needs ffmpeg."""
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


LINES = {
    "en": "1\n00:00:01,000 --> 00:00:02,500\nIs that the ferry?\n\n2\n00:00:03,000 --> 00:00:04,000\nNo.\nIt’s a lamp.\n",
    "es": "1\n00:00:01,000 --> 00:00:02,500\n¿Es el ferri?\n",
}


WALK_SECONDS = 100


def said(second):
    return f"{second // 5 + 1}\n00:{second // 60:02}:{second % 60:02},000 --> 00:{second // 60:02}:{second % 60 + 4:02},500\nRow {second}.\n"


def walk(temp):
    """A hundred seconds whose picture counts them and whose subtitles say which five seconds they stand in."""
    listed = Path(temp, "walk.srt")
    listed.write_text("\n".join(said(second) for second in range(0, WALK_SECONDS, 5)), encoding="utf-8")
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc=size=256x144:rate=2:duration={WALK_SECONDS}",
        "-f", "lavfi", "-i", f"sine=frequency=220:duration={WALK_SECONDS}:sample_rate=16000", "-i", str(listed),
        "-map", "0:v", "-map", "1:a", "-map", "2", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "40", "-g", "2",
        "-c:a", "aac", "-b:a", "16k", "-ac", "1", "-c:s", "mov_text", "-metadata:s:s:0", "language=eng",
        "-movflags", "+faststart", "-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact",
        str(HERE / "walk.mp4")], check=True)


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
        for language, lines in LINES.items():
            Path(temp, f"{language}.srt").write_text(lines, encoding="utf-8")
        subprocess.run([
            "ffmpeg", "-v", "error", "-y", "-i", str(HERE / "tide.mp4"), "-i", str(Path(temp, "en.srt")),
            "-i", str(Path(temp, "es.srt")), "-map", "0:v", "-map", "0:a", "-map", "1", "-map", "2", "-c", "copy",
            "-c:s", "mov_text", "-metadata:s:s:0", "language=eng", "-metadata:s:s:1", "language=spa",
            "-metadata:s:s:1", "title=Para el mar", "-fflags", "+bitexact", str(HERE / "tide-lines.mp4")], check=True)
        walk(temp)


if __name__ == "__main__":
    main()
