#!/usr/bin/env python3
"""Makes the short tones in tests/fixtures/music: one per format the server reads. Needs ffmpeg."""
import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent / "music"
TAGS = {"title": "Tide", "artist": "The Tones", "album": "Harbour", "album_artist": "The Tones", "track": "2/3",
        "disc": "1", "genre": "Ambient", "date": "2024-05-06"}
CODECS = {"mp3": ["-c:a", "libmp3lame", "-b:a", "32k", "-id3v2_version", "3"], "m4a": ["-c:a", "aac", "-b:a", "32k"],
          "flac": ["-c:a", "flac"], "wav": ["-c:a", "pcm_s16le"], "ogg": ["-c:a", "libvorbis", "-q:a", "0"],
          "opus": ["-c:a", "libopus", "-b:a", "16k"]}


def picture(width, height):
    """A plain PNG with a gradient, for a cover."""
    rows = b"".join(b"\0" + bytes(v for x in range(width) for v in (x * 255 // width, y * 255 // height, 120))
                    for y in range(height))

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def main():
    HERE.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as temp:
        cover = Path(temp, "cover.png")
        cover.write_bytes(picture(120, 80))
        for name, codec in CODECS.items():
            command = ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=220:duration=2:sample_rate=16000"]
            if name in ("mp3", "m4a", "flac"):
                command += ["-i", str(cover), "-map", "0:a", "-map", "1:v", "-c:v", "copy", "-disposition:v", "attached_pic",
                            "-metadata:s:v", "comment=Cover (front)"]
            command += ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-ac", "1", *codec]
            for key, value in TAGS.items():
                command += ["-metadata", f"{key}={value}"]
            subprocess.run([*command, str(HERE / f"tide.{name}")], check=True)
    HERE.joinpath("cover.png").write_bytes(picture(120, 80))


if __name__ == "__main__":
    main()
