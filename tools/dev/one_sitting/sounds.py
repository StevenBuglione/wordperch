"""Makes the recordings, the music and the episodes with espeak-ng and ffmpeg. Nothing in them is recorded or downloaded."""
from array import array
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import wave

from . import words
from .books import FONT, drawn

RATE = 22050
FORMATS = {"M4B": ("m4b", ["-c:a", "aac", "-b:a", "64k", "-f", "ipod"]), "M4A": ("m4a", ["-c:a", "aac", "-b:a", "64k", "-f", "ipod"]),
           "MP3": ("mp3", ["-c:a", "libmp3lame", "-b:a", "64k", "-id3v2_version", "3"]), "FLAC": ("flac", ["-c:a", "flac"]),
           "Opus": ("opus", ["-c:a", "libopus", "-b:a", "32k"]), "Ogg Vorbis": ("ogg", ["-c:a", "libvorbis", "-q:a", "2"])}
SERIES, MUSIC, SHOW = "The Night Ferry", ("Harbour at Night", "Slow Water"), "Low Street"
LONG = "The Long Crossing"
EPISODE_SECONDS = 210


def espeak():
    """The program, from PATH or from what Nix already has. Nothing is fetched."""
    found = shutil.which("espeak-ng")
    if found or not shutil.which("nix"):
        return found
    built = subprocess.run(["nix", "build", "--offline", "--no-link", "--print-out-paths", "nixpkgs#espeak-ng"],
                           capture_output=True, text=True)
    return f"{built.stdout.split()[0]}/bin/espeak-ng" if built.returncode == 0 and built.stdout.split() else None


def spoken(program, text, temporary, pace=150):
    target = Path(temporary, "said.wav")
    subprocess.run([program, "-v", "en-gb", "-s", str(pace), "-w", str(target), "--stdin"], input=text, text=True, check=True)
    with wave.open(str(target)) as said:
        assert (said.getframerate(), said.getnchannels()) == (RATE, 1), "espeak-ng speaks at another rate"
        return array("h", said.readframes(said.getnframes()))


def stored(target, samples):
    with wave.open(str(target), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(samples.tobytes())


def ffmpeg(*command):
    subprocess.run(["ffmpeg", "-v", "fatal", "-y", *map(str, command)], check=True)


def chapter_file(target, tags, chapters):
    lines = [";FFMETADATA1", *(f"{key}={value}" for key, value in tags.items())]
    for name, start, end in chapters:
        lines += ["[CHAPTER]", "TIMEBASE=1/1000", f"START={start}", f"END={end}", f"title={name}"]
    target.write_text("\n".join(lines) + "\n", encoding="utf-8")


def named_in_mp4(path, name, value):
    """Adds a named tag, as audiobook programs do for the series. ffmpeg can't write one. The file's index is at its end,
    so nothing in the file moves."""
    data = bytearray(path.read_bytes())

    def boxes(begins, ends):
        while begins < ends:
            size, kind = struct.unpack(">I4s", data[begins:begins + 8])
            yield kind, begins, size
            begins += size

    around, begins, ends = [], 0, len(data)
    for wanted, skipped in ((b"moov", 8), (b"udta", 8), (b"meta", 12), (b"ilst", 8)):
        at, size = next((at, size) for kind, at, size in boxes(begins, ends) if kind == wanted)
        around.append(at)
        begins, ends = at + skipped, at + size
    assert around[0] + struct.unpack(">I", data[around[0]:around[0] + 4])[0] == len(data), "the index isn't at the end"

    def box(kind, body):
        return struct.pack(">I4s", len(body) + 8, kind) + body
    tag = box(b"----", box(b"mean", bytes(4) + b"com.apple.iTunes") + box(b"name", bytes(4) + name.encode())
              + box(b"data", struct.pack(">II", 1, 0) + value.encode()))
    data[ends:ends] = tag
    for at in around:
        data[at:at + 4] = struct.pack(">I", struct.unpack(">I", data[at:at + 4])[0] + len(tag))
    path.write_bytes(data)


def in_series(folder, sound, told, chapters, label, number):
    series = SERIES if label == "M4B" else f"{SERIES} in {label}"
    colours = ("0x0b1d33", "0x3a6ea5") if number == 1 else ("0x33160b", "0xa5663a")
    recording(folder, sound, told.with_name(f"{label}{number}.txt"), chapters, label, f"{series} {number}", "Mara Quill", colours, series, number)


def recording(folder, sound, named, chapters, label, title, author, colours, series=None, number=None):
    suffix, codec = FORMATS[label]
    place = folder / title
    place.mkdir(parents=True, exist_ok=True)
    target = place / f"{title}.{suffix}"
    picture = drawn(place / "cover.jpg", title, author, colours, (800, 800))
    tags = {"title": title, "album": title, "artist": author, "composer": "A computer voice", **({"series": series, "series-part": str(number)} if series else {})}
    chapter_file(named, tags, chapters)
    inside, comments = suffix in ("m4b", "m4a", "mp3", "flac"), []
    if suffix in ("flac", "opus", "ogg"):
        for at, (name, start, _) in enumerate(chapters, 1):
            when = f"{start // 3600000:02}:{start // 60000 % 60:02}:{start // 1000 % 60:02}.{start % 1000:03}"
            comments += ["-metadata", f"CHAPTER{at:03}={when}", "-metadata", f"CHAPTER{at:03}NAME={name}"]
        comments += [part for key, value in {**tags, "narrator": "A computer voice"}.items() for part in ("-metadata", f"{key}={value}")]
    ffmpeg("-i", sound, "-i", named, *(["-i", picture] if inside else []), "-map", "0:a",
           *(["-map", "2:v", "-c:v", "copy", "-disposition:v", "attached_pic"] if inside else []), "-map_metadata", "1",
           "-map_chapters", "-1" if comments else "1", *comments, *codec, target)
    if series and suffix in ("m4b", "m4a"):
        named_in_mp4(target, "SERIES", series)
        named_in_mp4(target, "SERIES-PART", str(number))
    if inside:
        picture.unlink()


def recordings(folder, program):
    """A recording of about five minutes and the next one of its series, once in each format."""
    with tempfile.TemporaryDirectory() as temporary, ThreadPoolExecutor(4) as several:
        waiting = []
        for number in (1, 2):
            samples, chapters = array("h"), []
            for name, texts in words.chapters_of_night(4, begins=(number - 1) * 4, length=3):
                begins = len(samples)
                samples.extend(spoken(program, f"{name}.\n\n" + "\n\n".join(texts[:7]), temporary))
                samples.extend(array("h", bytes(RATE * 2)))
                chapters.append((name, begins * 1000 // RATE, len(samples) * 1000 // RATE))
            sound = Path(temporary, f"book{number}.wav")
            stored(sound, samples)
            waiting += [several.submit(in_series, folder, sound, sound, chapters, label, number) for label in FORMATS]
        for one in waiting:
            one.result()


def read_aloud(folder, program, title, author, story, pace=104):
    """A whole book, one chapter after the other, so that its text and its sound can be put together."""
    with tempfile.TemporaryDirectory() as temporary:
        samples, chapters = array("h"), []
        for name, texts in story:
            begins = len(samples)
            for text in (f"{name}.".replace(":", "."), *texts):
                samples.extend(spoken(program, text, temporary, pace))
                samples.extend(array("h", bytes(RATE * 3)))
            chapters.append((name, begins * 1000 // RATE, len(samples) * 1000 // RATE))
        sound = Path(temporary, "book.wav")
        stored(sound, samples)
        recording(folder, sound, Path(temporary, "book.txt"), chapters, "M4B", title, author, ("0x2d3a3f", "0xb9b2a0"))


def long_recording(folder):
    """Two hours in one file of about 290 MB, for the downloads that have to take a while."""
    place = folder / LONG
    place.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as temporary:
        told = Path(temporary, "told.txt")
        chapter_file(told, {"title": LONG, "album": LONG, "artist": "Noor Ashdown", "composer": "The sea"},
                     [(f"Hour {n // 2 + 1}, {'first' if n % 2 == 0 else 'second'} half", n * 1800_000, (n + 1) * 1800_000) for n in range(4)])
        picture = drawn(Path(temporary, "cover.jpg"), LONG, "Noor Ashdown", ("0x0c2b2b", "0x5fa39a"), (800, 800))
        ffmpeg("-f", "lavfi", "-i", "anoisesrc=color=brown:amplitude=0.12:duration=7200:sample_rate=44100,tremolo=f=0.12:d=0.7",
               "-i", told, "-i", picture, "-map", "0:a", "-map", "2:v", "-c:v", "copy", "-disposition:v", "attached_pic", "-map_metadata", "1",
               "-map_chapters", "1", "-c:a", "libmp3lame", "-b:a", "320k", "-id3v2_version", "3", place / f"{LONG}.mp3")


def music(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for title, notes in zip(MUSIC, ((110, 164.81, 220, 277.18), (98, 146.83, 196, 246.94))):
        waves = "+".join(f"sin(2*PI*{note}*t)*(0.6+0.4*sin(2*PI*{.05 + n * .03:.2f}*t))" for n, note in enumerate(notes))
        ffmpeg("-f", "lavfi", "-i", f"aevalsrc=0.09*({waves}):d=180:s=44100", "-af", "afade=t=in:d=3,afade=t=out:st=176:d=4", "-c:a", "aac",
               "-b:a", "96k", "-metadata", f"title={title}", "-metadata", "artist=Made for trying", "-metadata", "album=Quiet Evenings",
               folder / f"{title}.m4a")
    (folder / "Evening.m3u").write_text("#EXTM3U\n" + "".join(f"{title}.m4a\n" for title in MUSIC), encoding="utf-8")


def clock(seconds):
    return f"{int(seconds) // 3600:02}:{int(seconds) // 60 % 60:02}:{int(seconds) % 60:02},{int(seconds * 1000) % 1000:03}"


def episodes(folder, program):
    """Two episodes whose subtitles say the words that are spoken, with three chapters each."""
    place = folder / SHOW / "Season 1"
    place.mkdir(parents=True, exist_ok=True)
    drawn(folder / SHOW / "poster.jpg", SHOW, "Made for trying", ("0x14213d", "0xb5651d"))
    third = EPISODE_SECONDS // 3
    for number, (title, chapters) in enumerate(words.EPISODES, 1):
        with tempfile.TemporaryDirectory() as temporary:
            samples, rows, marks = array("h", bytes(EPISODE_SECONDS * RATE * 2)), [], []
            for n, (name, lines) in enumerate(chapters):
                marks.append((name, n * third * 1000, (n + 1) * third * 1000))
                for k, line in enumerate(lines):
                    said = spoken(program, line, temporary, 140)
                    begins = n * third + 3 + k * 11
                    at, lasts = begins * RATE, len(said) / RATE
                    samples[at:at + len(said)] = said
                    rows.append(f"{len(rows) + 1}\n{clock(begins)} --> {clock(begins + max(lasts, 2) + 1)}\n{line}\n")
            sound, told, said_too, names = (Path(temporary, one) for one in ("film.wav", "film.txt", "film.srt", "names"))
            stored(sound, samples)
            chapter_file(told, {"title": title}, marks)
            said_too.write_text("\n".join(rows), encoding="utf-8")
            shown = [f"drawtext=fontfile={FONT}:text='%{{pts\\:gmtime\\:0\\:%M\\\\\\:%S}}':fontsize=40:fontcolor=white@0.6:x=w-tw-50:y=40"]
            for n, (name, _) in enumerate(chapters):
                (held := names.with_suffix(f".{n}")).write_text(name, encoding="utf-8")
                shown.append(f"drawtext=fontfile={FONT}:textfile={held}:fontsize=84:fontcolor=white:x=(w-tw)/2:y=h*0.42"
                             f":enable='between(t,{n * third},{(n + 1) * third})'")
            colours = ("0x14213d", "0x7a4b1d") if number == 1 else ("0x1d3d2a", "0x7a1d3f")
            ffmpeg("-f", "lavfi", "-i", f"gradients=size=1280x720:rate=24:c0={colours[0]}:c1={colours[1]}:duration={EPISODE_SECONDS}:speed=0.01",
                   "-i", sound, "-i", told, "-i", said_too, "-map", "0:v", "-map", "1:a", "-map", "3", "-map_metadata", "2", "-map_chapters", "2",
                   "-vf", ",".join(shown), "-pix_fmt", "yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-g", "48", "-c:a", "aac",
                   "-b:a", "96k", "-c:s", "mov_text", "-metadata:s:s:0", "language=eng", "-movflags", "+faststart",
                   place / f"{SHOW} S01E{number:02} {title}.mp4")
