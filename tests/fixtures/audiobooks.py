#!/usr/bin/env python3
"""Makes the short tones in tests/fixtures/audiobooks: an audiobook with three chapters per format. Needs ffmpeg."""
import subprocess
import tempfile
from pathlib import Path

from music import picture

HERE = Path(__file__).resolve().parent / "audiobooks"
CHAPTERS = [("One", 0, 4000), ("Two \u2014 \u00dcberfahrt", 4000, 9500), ("Three", 9500, 12000)]
TAGS = {"title": "The Tide Book", "artist": "A. Writer", "album": "The Tide Book", "date": "2024"}
CODECS = {"m4b": ["-c:a", "aac", "-b:a", "24k", "-f", "ipod"], "m4a": ["-c:a", "aac", "-b:a", "24k", "-f", "ipod"], "mp3": ["-c:a", "libmp3lame", "-b:a", "24k"],
          "flac": ["-c:a", "flac"], "opus": ["-c:a", "libopus", "-b:a", "16k"],
          "ogg": ["-c:a", "libvorbis", "-q:a", "0"]}


def described():
    lines = [";FFMETADATA1", *(f"{key}={value}" for key, value in TAGS.items())]
    for title, start, end in CHAPTERS:
        lines += ["[CHAPTER]", "TIMEBASE=1/1000", f"START={start}", f"END={end}", f"title={title}"]
    return "\n".join(lines) + "\n"


def commented():
    """The chapters as Vorbis comments, written out because ffmpeg rounds their times."""
    given = []
    for number, (title, start, _) in enumerate(CHAPTERS, 1):
        at = f"00:00:{start // 1000:02}.{start % 1000:03}"
        given += ["-metadata", f"CHAPTER{number:03}={at}", "-metadata", f"CHAPTER{number:03}NAME={title}"]
    for key, value in {**TAGS, "narrator": "N. Reader"}.items():
        given += ["-metadata", f"{key}={value}"]
    return given


def main():
    HERE.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        chapters, cover = Path(temp, "chapters.txt"), Path(temp, "cover.png")
        chapters.write_text(described(), encoding="utf-8")
        cover.write_bytes(picture(120, 160))
        for name, codec in CODECS.items():
            command = ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=220:duration=12:sample_rate=8000",
                       "-f", "ffmetadata", "-i", str(chapters)]
            if name in ("m4b", "m4a", "mp3"):
                command += ["-i", str(cover), "-map", "0:a", "-map", "2:v", "-c:v", "copy", "-disposition:v", "attached_pic",
                            "-map_metadata", "1", "-map_chapters", "1", "-metadata", "composer=N. Reader"]
            else:
                command += ["-map", "0:a", "-map_metadata", "-1", "-map_chapters", "-1", *commented()]
            command += ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-ac", "1", *codec]
            subprocess.run([*command, str(HERE / f"tale.{name}")], check=True)


if __name__ == "__main__":
    main()
