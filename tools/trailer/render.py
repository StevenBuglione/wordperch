"""Render Studio recordings and an original synthesized score into a website film."""
from pathlib import Path
import subprocess
import wave

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/trailer"
FONTS = ROOT / "apps/flutter/assets"
SHOTS = [
    ("web-home", "Desktop", "One library.", "Open a book and resume your chapter.", (1376, 860), (18, 117, 113)),
    ("tablet-reader", "Tablet", "Turn the page.", "Read a full spread. Bring back the controls with a tap.", (1216, 850), (117, 77, 36)),
    ("phone-focus", "Focus", "One word\nat a time.", "Tap to start. Set your own pace.", (434, 944), (17, 102, 91)),
    ("phone-listen", "Listen", "Give the page\na voice.", "Press play to read aloud. Skip ahead when you want.", (434, 944), (27, 113, 109)),
    ("tv-home", "Android TV", "Take the\nbig screen.", "Choose Focus with the remote and press Select.", (1344, 756), (83, 102, 27)),
]


def font(size, serif=False):
    return ImageFont.truetype(str(FONTS / ("newsreader.ttf" if serif else "inter.ttf")), size)


def canvas(tint):
    y, x = np.ogrid[:1080, :1920]
    light = np.exp(-((x - 1320) / 890) ** 2 - ((y - 230) / 670) ** 2)
    return Image.fromarray((np.array([11, 11, 14]) + light[:, :, None] * tint).astype("uint8"))


def score():
    rate = 44100
    song = np.zeros(33 * rate)
    chords = [(38, 57, 60, 64, 69), (34, 53, 57, 60, 65), (41, 57, 60, 65, 69), (36, 55, 60, 64, 67)]
    for beat in range(63):
        notes = chords[(beat // 6) % 4]
        for start, pitch, volume in [(beat * .5, notes[0], .15), (beat * .5 + .25, notes[1 + beat % 4] + 12, .09)]:
            i = int(start * rate)
            section = song[i:i + 2 * rate]
            t = np.arange(len(section)) / rate
            phase = 2 * np.pi * 440 * 2 ** ((pitch - 69) / 12) * t
            section += volume * (np.sin(phase) + .19 * np.sin(2.002 * phase)) * (1 - np.exp(-100 * t)) * np.exp(-3 * t)
        if beat % 2 == 0:
            i = int(beat * .5 * rate)
            t = np.arange(rate) / rate
            song[i:i + rate] += .24 * np.sin(2 * np.pi * (47 * t + 3 * (1 - np.exp(-26 * t)))) * np.exp(-10 * t)
    song[-3 * rate:] *= np.linspace(1, 0, 3 * rate)
    with wave.open(str(WORK / "score.wav"), "wb") as audio:
        audio.setparams((1, 2, rate, 0, "NONE", ""))
        audio.writeframes((song * 46000).astype("<i2").tobytes())


def encode(index, inputs, filters, seconds):
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", *inputs, "-filter_complex", filters,
                    "-t", str(seconds), "-an", "-r", "30", "-pix_fmt", "yuv420p", "-c:v", "libx264",
                    "-preset", "veryfast", "-crf", "17", f"{index}.mp4"], check=True, cwd=WORK)


def render():
    score()
    for i, (clip, device, title, detail, (w, h), tint) in enumerate(SHOTS):
        image = canvas(tint)
        draw = ImageDraw.Draw(image)
        phone = clip.startswith("phone")
        x, y = (1190 if phone else 1920 - w - 54), (1080 - h) // 2
        size = 116 if phone else 68
        left = 140 if phone else 62
        draw.text((left, 305), device, font=font(31), fill="#f4c26b")
        draw.multiline_text((left, 402), title, font=font(size, True), spacing=0)
        line, top = "", 690 if phone else 600
        for word in detail.split():
            if draw.textlength(line + word, font=font(34)) > x - left - 55:
                draw.text((left, top), line, font=font(34))
                line, top = "", top + 49
            line += word + " "
        draw.text((left, top), line, font=font(34))
        draw.text((left, 983), "WordPerch", font=font(27), fill="#c5c7ca")
        image.save(WORK / "back.png")
        fade = "fade=in:d=0.22,fade=out:st=5.72:d=0.28"
        filters = (f"[1:v]setpts=PTS-STARTPTS,fps=30,scale={w}:{h},setsar=1,pad=iw+6:ih+6:3:3:color=0x505456[screen];"
                   f"[0:v][screen]overlay=x='{x}+90*pow(max(0,1-t/0.65),3)':y={y-3},"
                   f"drawbox=x=0:y=1074:w=iw:h=6:color=0x252525:t=fill,"
                   f"drawbox=x=0:y=1074:w={384*(i+1)}:h=6:color=0xf4c26b:t=fill,{fade}")
        encode(i, ["-loop", "1", "-framerate", "30", "-i", "back.png", "-sseof", "-7.3", "-i", clip + ".webm"], filters, 6)
    image = canvas((13, 61, 60))
    draw = ImageDraw.Draw(image)
    mark = Image.open(ROOT / "design/brand/web/brand/app-192.png").convert("RGBA")
    image.paste(mark, (864, 249), mark)
    draw.text((960, 560), "WordPerch", font=font(130, True), anchor="mm")
    draw.text((960, 712), "Your books. Three ways to read.", font=font(45), anchor="mm")
    image.save(WORK / "end.png")
    encode(5, ["-loop", "1", "-framerate", "30", "-i", "end.png"], "fade=in:d=0.35,fade=out:st=2.6:d=0.4", 3)
    (WORK / "cuts.txt").write_text("".join(f"file '{i}.mp4'\n" for i in range(6)))
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", "cuts.txt",
                    "-i", "score.wav", "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart",
                    "wordperch.mp4"], cwd=WORK, check=True)


if __name__ == "__main__":
    render()
