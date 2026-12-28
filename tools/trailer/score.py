"""Original 120 bpm score, timed to the chapter changes in render.py."""
import wave

import numpy as np

RATE = 44100
LENGTH = 32
rng = np.random.default_rng(301)


def compose(output):
    mix = np.zeros((LENGTH * RATE, 2))

    def layer(at, seconds, pan=0):
        first = round(at * RATE)
        section = mix[first:first + round(seconds * RATE)]
        t = np.arange(len(section)) / RATE
        def add(samples):
            section[:, 0] += samples * (1 - pan) ** .5
            section[:, 1] += samples * (1 + pan) ** .5
        return t, add

    def tone(at, midi, seconds, level, pan=0, soft=False):
        t, add = layer(at, seconds, pan)
        x = 2 * np.pi * 440 * 2 ** ((midi - 69) / 12) * t
        harmonics = np.sin(x) + .32 * np.sin(2.002 * x) + .14 * np.sin(3.01 * x)
        env = (1 - np.exp(-t * (3 if soft else 160))) * np.exp(-t * (1 if soft else 4))
        add(level * harmonics * env * np.minimum(1, (seconds - t) * 9))

    for bar, root in enumerate([38, 34, 41, 36, 38, 34, 41, 36, 38, 34, 41, 36, 38, 34, 36, 38]):
        start = bar * 2
        chord = {38: [53, 57, 60, 64], 34: [53, 57, 60, 62], 41: [53, 57, 60, 67], 36: [52, 55, 60, 62]}[root]
        for n, pitch in enumerate(chord):
            tone(start, pitch, 3.5, .067, (-1)**n * .5, True)
        for n in range(8 if 1 < bar < 14 else 4):
            at = start + n * .25
            pitch = chord[[0, 2, 3, 1, 2, 1, 3, 2][n]] + 12
            tone(at, pitch, 1.4, .096 if n % 2 == 0 else .042, .32)
            tone(at + .375, pitch, 1.25, .032, -.63)
        tone(start, root - 12, 2.5, .23, soft=True)
        if bar in (0, 1, 14, 15):
            continue
        for beat in range(4):
            at = start + .5 * beat
            t, add = layer(at, .45)
            add(.39 * np.sin(2*np.pi*(48*t + 2.5*(1-np.exp(-38*t)))) * np.exp(-11*t))
            tone(at + .22, root, .28, .14)
            t, add = layer(at + .25, .08, (beat % 2 - .5) * .6)
            add(np.diff(rng.normal(size=len(t)+1)) * .018 * np.exp(-55*t))
            if beat % 2:
                t, add = layer(at, .22)
                add(.056 * rng.normal(size=len(t)) * np.exp(-21*t))
    for cut in (3, 7, 11, 15, 19, 23, 27, 29):
        t, add = layer(cut - .64, 1.1)
        noise = np.convolve(rng.normal(size=len(t)), np.ones(16)/16, mode="same")
        add(.17 * noise * np.exp(-np.abs(t - .64) * 6))
        tone(cut, 86, 1.4, .055)
    mix[-2*RATE:] *= np.linspace(1, 0, 2*RATE)[:, None]
    with wave.open(str(output), "wb") as audio:
        audio.setparams((2, 2, RATE, 0, "NONE", ""))
        audio.writeframes((np.tanh(mix * 1.35) * 30500).astype("<i2").tobytes())
