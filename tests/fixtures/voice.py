"""Write the live voice's Opus packets and what libopus hears in them.

    python3 -I tests/fixtures/voice.py /path/to/libopus.so.0

The sound is synthetic: pulses through moving formants, and noise for consonants. Each stream changes between
Opus's three codings (SILK, hybrid and CELT) every 10 packets and loses three packets. An empty packet is a lost one.
"""

import array
import ctypes
import math
import pathlib
import random
import struct
import sys

PACKETS = 70
FRAME = 960
LOST = {17, 34, 55}
SILK, HYBRID, CELT = 1000, 1001, 1002
CODINGS = [(SILK, 16000), (HYBRID, 28000), (CELT, 48000), (SILK, 20000), (CELT, 64000), (HYBRID, 32000), (SILK, 16000)]
VOWELS = [(730, 1090, 2440), (270, 2290, 3010), (300, 870, 2240), (530, 1840, 2480), (570, 840, 2410)]
VOIP, FORCE_MODE, BITRATE, BANDWIDTH = 2048, 11002, 4002, 4008
WIDE, FULL = 1103, 1105


def speech():
    chance = random.Random(7)
    kept = [[0.0, 0.0] for _ in VOWELS[0]]
    phase = 0.0
    for index in range(PACKETS * FRAME):
        time = index / 48000
        syllable, through = int(time / 0.22), (time / 0.22) % 1
        before, after = VOWELS[syllable % 5], VOWELS[(syllable + 1) % 5]
        phase += (125 + 30 * math.sin(2 * math.pi * 1.7 * time)) / 48000
        source = 0.004 * chance.gauss(0, 1)
        if phase >= 1:
            phase -= 1
            source += 6
        if through < 0.2 and syllable % 2 == 0:
            yield max(-0.4, min(0.4, 0.05 * chance.gauss(0, 1)))
            continue
        value = 0.0
        for k, memory in enumerate(kept):
            pitch = before[k] * (1 - through) + after[k] * through
            width = math.exp(-math.pi * (70, 100, 150)[k] / 48000)
            now = source * (1, 0.6, 0.35)[k] * 0.06
            now += 2 * width * math.cos(2 * math.pi * pitch / 48000) * memory[0] - width * width * memory[1]
            memory[:] = [now, memory[0]]
            value += now * 0.08
        yield max(-0.8, min(0.8, value))


def main():
    opus = ctypes.CDLL(sys.argv[1])
    floats = ctypes.POINTER(ctypes.c_float)
    opus.opus_encoder_create.restype = opus.opus_decoder_create.restype = ctypes.c_void_p
    opus.opus_encode_float.argtypes = [ctypes.c_void_p, floats, ctypes.c_int, ctypes.c_char_p, ctypes.c_int]
    opus.opus_decode_float.argtypes = [
        ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, floats, ctypes.c_int, ctypes.c_int,
    ]
    sound = list(speech())
    folder = pathlib.Path(__file__).parent / "voice"
    folder.mkdir(exist_ok=True)
    for name, channels in (("mono", 1), ("stereo", 2)):
        error = ctypes.c_int()
        encoder = opus.opus_encoder_create(48000, channels, VOIP, ctypes.byref(error))
        decoder = opus.opus_decoder_create(24000, 1, ctypes.byref(error))
        packets, heard, room = b"", array.array("h"), ctypes.create_string_buffer(1500)
        for number in range(PACKETS):
            mode, rate = CODINGS[number // 10]
            for request, value in ((FORCE_MODE, mode), (BITRATE, rate), (BANDWIDTH, WIDE if mode == SILK else FULL)):
                assert opus.opus_encoder_ctl(ctypes.c_void_p(encoder), request, ctypes.c_int(value)) == 0
            samples = sound[number * FRAME : (number + 1) * FRAME]
            if channels == 2:
                samples = [side for sample in samples for side in (sample, sample * 0.7)]
            size = opus.opus_encode_float(encoder, (ctypes.c_float * len(samples))(*samples), FRAME, room, 1500)
            packet = b"" if number in LOST else room.raw[:size]
            packets += struct.pack("<H", len(packet)) + packet
            out = (ctypes.c_float * 480)()
            assert opus.opus_decode_float(decoder, packet or None, len(packet), out, 480, 0) == 480
            heard.extend(round(max(-1.0, min(1.0, sample)) * 32767) for sample in out)
        (folder / f"{name}.packets").write_bytes(packets)
        (folder / f"{name}.pcm").write_bytes(heard.tobytes())


if __name__ == "__main__":
    main()
