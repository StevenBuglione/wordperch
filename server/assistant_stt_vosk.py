#!/usr/bin/env python3
"""Optional English recognizer for the private gateway's spoken conversations."""
import json
import os
import re
import sys
from functools import lru_cache
from secrets import token_urlsafe
from threading import Lock
from time import monotonic


@lru_cache(maxsize=1)
def load_model(path, packages=None):
    if packages and packages not in sys.path:
        sys.path.append(packages)
    from vosk import Model, SetLogLevel
    SetLogLevel(-1)
    return Model(path)


def recognize(pcm, path, packages=None):
    recognizer = SpeechRecognizer(path, packages)
    for start in range(0, len(pcm), 3200):
        recognizer.feed(pcm[start:start + 3200])
    return recognizer.finish()


class SpeechRecognizer:
    def __init__(self, path, packages=None):
        model = load_model(path, packages)
        from vosk import KaldiRecognizer
        self.recognizer = KaldiRecognizer(model, 16_000)
        self.parts = []

    def feed(self, pcm):
        if self.recognizer.AcceptWaveform(pcm):
            part = json.loads(self.recognizer.Result())["text"]
            if part:
                self.parts.append(part)

    def partial(self):
        text = json.loads(self.recognizer.PartialResult()).get("partial", "")
        return " ".join([*self.parts, text]).strip()

    def finish(self):
        text = json.loads(self.recognizer.FinalResult())["text"]
        return " ".join([*self.parts, text]).strip()


_number = r"(?:\d{1,4}|(?:three|four|five|six|seven|eight|nine) hundred(?: and)?(?: (?:twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)(?: (?:one|two|three|four|five|six|seven|eight|nine))?)?)"
_simple = re.compile(
    r"(?:pause(?: reading)?|(?:resume|continue|keep) reading|go back|slow down|speed up|"
    r"what(?: is|s) (?:my |the )?(?:current )?(?:reading speed|reading pace|speed|pace|wpm)|"
    rf"(?:set|change) (?:my |the )?(?:reading )?speed to {_number}(?: (?:wpm|words per minute))?|"
    rf"read at {_number}(?: (?:wpm|words per minute))?)"
)


def complete_command(text):
    normalized = " ".join(re.findall(r"[a-z0-9]+", text.lower().replace("'", "").replace("’", "")))
    return _simple.fullmatch(normalized.removeprefix("please ")) is not None


class StreamingRecognition:
    """Scope each in-memory recognizer to one verified client and one microphone turn."""
    def __init__(self):
        self.lock = Lock()
        self.turns = {}

    def start(self, scope, config):
        with self.lock:
            now = monotonic()
            self.turns = {key: turn for key, turn in self.turns.items() if turn[0] > now and turn[1] != scope}
            if len(self.turns) >= 4:
                raise ValueError("The transcription service is busy.")
            key = token_urlsafe(32)
            self.turns[key] = (now + 32, scope, SpeechRecognizer(*config), Lock(), 0)
            return key

    def update(self, scope, key, offset, pcm, *, finish=False):
        with self.lock:
            turn = self.turns.get(key)
            if not turn or turn[1] != scope or turn[0] <= monotonic():
                raise ValueError("The microphone turn has ended.")
            if not turn[3].acquire(blocking=False):
                raise ValueError("The microphone chunk is out of order.")
            if offset != turn[4] or offset + len(pcm) > 448000:
                turn[3].release()
                raise ValueError("The microphone chunk is out of order.")
            if finish:
                self.turns.pop(key)
            else:
                self.turns[key] = (*turn[:4], offset + len(pcm))
        try:
            if pcm:
                turn[2].feed(pcm)
            if finish:
                return {"text": turn[2].finish()[:1000]}
            return {"simple": complete_command(turn[2].partial())}
        finally:
            turn[3].release()


if __name__ == "__main__":
    print(recognize(sys.stdin.buffer.read(), os.environ["WORDPERCH_VOSK_MODEL"]))
