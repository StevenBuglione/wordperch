"""Turn one short G2 microphone clip into text on the library server."""
from pathlib import Path
import subprocess
import tempfile
import threading
import wave

SAMPLE_RATE = 16_000
MAX_CLIP_BYTES = SAMPLE_RATE * 2 * 6
MIN_CLIP_BYTES = SAMPLE_RATE * 2 // 4
TRANSCRIBER = threading.BoundedSemaphore(1)


def transcribe(pcm, executable, model):
    if len(pcm) % 2 or not MIN_CLIP_BYTES <= len(pcm) <= MAX_CLIP_BYTES:
        raise ValueError("Say a title or author, then tap to search.")
    if not TRANSCRIBER.acquire(blocking=False):
        raise RuntimeError("A voice search is already running. Try again in a moment.")
    try:
        with tempfile.TemporaryDirectory(prefix="flowread-voice-") as temporary:
            clip = Path(temporary) / "spoken.wav"
            result = Path(temporary) / "transcript"
            with wave.open(str(clip), "wb") as audio:
                audio.setparams((1, 2, SAMPLE_RATE, 0, "NONE", "not compressed"))
                audio.writeframes(pcm)
            subprocess.run([
                executable, "-m", model, "-f", str(clip), "-l", "en", "-t", "4",
                "-ng", "-nt", "-otxt", "-of", str(result),
            ], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                check=True, timeout=20)
            return " ".join(result.with_suffix(".txt").read_text(encoding="utf-8").split())[:160]
    finally:
        TRANSCRIBER.release()
