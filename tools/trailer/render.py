"""Compose real Studio recordings, animated typography and a synchronized original score."""
from functools import lru_cache
from math import cos, pi, sin
from pathlib import Path
import random
import subprocess

import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageOps
from score import compose, LENGTH

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/trailer"
FONTS = ROOT / "apps/flutter/assets"
W, H, FPS = 1920, 1080, 30
GOLD, WHITE = "#ffda90", "#fffaf0"
SHOTS = {
    3: ("web-home", 7.55),
    7: ("tablet-reader", 7.75),
    11: ("phone-focus", 7.85),
    15: ("phone-listen", 7.8),
    23: ("tv-home", 6.15),
}


def clamp(n):
    return max(0, min(1, n))


def ease(n):
    return .5 - .5*cos(pi*clamp(n))


@lru_cache(maxsize=100)
def face(size, serif):
    return ImageFont.truetype(str(FONTS / ("newsreader.ttf" if serif else "inter.ttf")), size)


def label(frame, text, x, y, size, color=WHITE, serif=False, anchor="lm", alpha=1):
    draw = ImageDraw.Draw(frame, "RGBA")
    rgb = bytes.fromhex(color[1:])
    draw.text((round(x), round(y)), text, font=face(size, serif), fill=(*rgb, round(clamp(alpha)*255)), anchor=anchor)


def heading(frame, words, x, y, start, size=122):
    for i, word in enumerate(words):
        amount = ease((start - i*.14)/.46)
        label(frame, word, x, y+i*size+65*(1-amount), size, GOLD if i else WHITE, True, alpha=amount)


@lru_cache(maxsize=8)
def gradient(color):
    y, x = np.ogrid[:H, :W]
    light = np.exp(-((x - 1360)/850)**2 - ((y - 390)/720)**2)
    rgb = np.array([8, 11, 15]) + light[:, :, None]*color
    return Image.fromarray(rgb.astype("uint8"))


@lru_cache(maxsize=16)
def still(name):
    return Image.open(WORK / (name+".png")).convert("RGB")


@lru_cache(maxsize=40)
def mask(w, h, radius):
    shape = Image.new("L", (w, h))
    ImageDraw.Draw(shape).rounded_rectangle((0, 0, w-1, h-1), radius, fill=255)
    return shape


def device(frame, video, x, y, width, radius=23):
    w = round(width)
    h = round(video.height*w/video.width)
    left, top = round(x-w/2), round(y-h/2)
    d = ImageDraw.Draw(frame, "RGBA")
    for i in range(36, 0, -3):
        d.rounded_rectangle((left-i, top-i+16, left+w+i, top+h+i+16), radius+i, fill=(0,0,0,9))
    d.rounded_rectangle((left-8, top-8, left+w+7, top+h+7), radius+8, fill="#090a0d", outline="#707779", width=2)
    frame.paste(video.resize((w, h), Image.Resampling.BILINEAR), (left, top), mask(w, h, radius))
    return left, top, w, h


def touch(frame, box, u, v, time):
    if 0 <= time < .55:
        left, top, w, h = box
        x, y, p = left+u*w, top+v*h, time/.55
        r = 14+45*ease(p)
        d = ImageDraw.Draw(frame, "RGBA")
        d.ellipse((x-r,y-r,x+r,y+r),fill=(255,218,144,round(80*(1-p))),outline=(255,240,200,round(250*(1-p))),width=4)


def decode(name, seconds):
    path = WORK / (name+".webm")
    width, height = still(name).size
    with subprocess.Popen(["ffmpeg", "-loglevel", "error", "-sseof", str(-seconds), "-i", str(path),
                           "-vf", f"fps={FPS}", "-frames:v", str(4*FPS), "-pix_fmt", "rgb24",
                           "-f", "rawvideo", "-"], stdout=subprocess.PIPE) as decoder:
        for _ in range(4*FPS):
            data = decoder.stdout.read(width*height*3)
            if len(data) != width*height*3:
                raise RuntimeError(f"Re-record {path.name} with at least {seconds}s of usable footage")
            yield Image.frombytes("RGB", (width, height), data)


def opening(background, t, motes):
    frame = background.copy()
    draw = ImageDraw.Draw(frame, "RGBA")
    for x, y, seed in motes:
        x += 24*sin(t*.6+seed)
        y -= 11*t
        draw.ellipse((x-2,y-2,x+2,y+2),fill=(255,204,111,int(94+93*sin(t*2+seed))))
    return frame


def scene(t, video, backdrop, motes):
    if t < 3:
        frame = opening(backdrop, t, motes)
        heading(frame, ["Just one", "more page."], 138, 450, t-.12, 161)
        return frame
    if t < 7:
        a = t-3
        frame = gradient((15,80,80)).copy()
        x = 1315-355*ease((a-1.5)/1.1)
        w = 1090+520*ease((a-1.5)/1.1)
        heading(frame, ["Open your", "library."], 100-780*ease((a-1.4)/1.1), 445, a, 110)
        box = device(frame, video, x, 540+110*(1-ease(a/.6)), w)
        touch(frame, box, .542, .49, a-2.28)
        return frame
    if t < 11:
        a = t-7
        frame = gradient((107,67,34)).copy()
        x = 795+408*ease(a/1.2)
        heading(frame, ["Turn the", "page."], 91, 447, a-.48, 110)
        device(frame, video, x, 540, 1350+150*(1-ease(a/1.1)), 36)
        return frame
    if t < 15:
        a = t-11
        frame = gradient((18,98,93)).copy()
        heading(frame, ["Focus."], 125, 390, a, 165)
        for i, word in enumerate(["One", "word", "at", "a", "time."]):
            p = ease((a-.58-i*.22)/.28)
            label(frame,word,[132,311,525,616,679][i],570+25*(1-p),70,GOLD,alpha=p)
        box = device(frame,video,1390+420*(1-ease(a/.6)),540,435+32*ease(a/4),52)
        touch(frame,box,.5,.48,a-1.60)
        return frame
    if t < 19:
        a = t-15
        frame = gradient((18,84,86)).copy()
        heading(frame, ["Listen."], 125, 385, a, 165)
        label(frame,"Keep the story going.",133,548,66,GOLD,alpha=ease((a-.28)/.35))
        box = device(frame,video,1390,540,467-32*ease(a/4),52)
        touch(frame,box,.5,.852,a-1.10)
        d = ImageDraw.Draw(frame)
        for j in range(71):
            level = .08+.92*ease((a-1.25)/.32)
            size = 4+level*(18+12*cos(j*.33-7*t)+14*sin(j*.13+5*t)+11*cos(j*.76-9*t))**2/30
            d.rounded_rectangle((136+j*11,722-size,141+j*11,722+size),3,fill=GOLD)
        return frame
    if t < 23:
        a = t-19
        frame = gradient((26,62,77)).copy()
        heading(frame, ["Ask about", "a passage."], 90, 422, a, 113)
        label(frame,"Optional AI · Sample chat",98,698,42,alpha=ease(a-.25))
        for i, name in enumerate(("phone-selection", "phone-notes")):
            x = 1030+i*503+190*(1-ease((a-.2*i)/.65))
            device(frame,still(name),x,530+(-1)**i*39*cos(pi*a/4),408,50)
        return frame
    if t < 27:
        a = t-23
        frame = gradient((53,83,37)).copy()
        width = 1340+560*ease((a-1.3)/1.7)
        x = 1200-240*ease((a-1.3)/1.7)
        heading(frame, ["On the", "big", "screen."], 60-540*ease((a-1)/1.3), 386, a, 110)
        device(frame,video,x,540,width,15)
        return frame
    if t < 29:
        a = t-27
        frame = gradient((24,82,79)).copy()
        for i, (name, x, w) in enumerate([("tv-home", 1060, 1260), ("tablet-reader", 580, 862), ("phone-listen", 1550, 311)]):
            y = (421,694,680)[i]+1100*(1-ease((a-.18*i)/.52))
            device(frame,still(name),x,y,w,38 if i==2 else 19)
        return frame
    frame = opening(backdrop,t-29,motes)
    label(frame,"WordPerch",110,457,158,WHITE,True,alpha=ease((t-29)/.46))
    label(frame,"Your books. Three ways to read.",120,629,54,GOLD,alpha=ease((t-29.3)/.54))
    return frame


def render():
    compose(WORK / "score.wav")
    background = ImageOps.fit(Image.open(ROOT/"docs/site/river.png").convert("RGB"),(W,H),centering=(.63,.5))
    rng = random.Random(42)
    motes = [(rng.randint(1050,1880),rng.randint(200,1030),rng.random()*20) for _ in range(65)]
    args = ["ffmpeg","-y","-loglevel","error","-f","rawvideo","-pix_fmt","rgb24","-s","1920x1080",
            "-r",str(FPS),"-i","-","-i","score.wav","-c:v","libx264","-crf","16","-preset","veryfast",
            "-pix_fmt","yuv420p","-c:a","aac","-b:a","192k","-movflags","+faststart","wordperch.mp4"]
    black = Image.new("RGB",(W,H))
    with subprocess.Popen(args,cwd=WORK,stdin=subprocess.PIPE) as encoder:
        for n in range(FPS*LENGTH):
            t = n/FPS
            if n%FPS==0:
                print(int(t),flush=True)
                if int(t) in SHOTS:
                    frames = decode(*SHOTS[int(t)])
            video = next(frames) if 3 <= t < 19 or 23 <= t < 27 else None
            frame = scene(t,video,background,motes)
            fade = min(ease(t/.3),ease((LENGTH-t)/.48))
            if fade<1:
                frame = Image.blend(black,frame,fade)
            encoder.stdin.write(frame.tobytes())
        encoder.stdin.close()
        if encoder.wait():
            raise SystemExit("Encoding failed")


if __name__ == "__main__":
    render()
