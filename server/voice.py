"""Turn one short G2 microphone clip into text on the library server."""
from pathlib import Path
import re
import subprocess
import tempfile
import threading
import wave

SAMPLE_RATE = 16_000
MAX_CLIP_BYTES = SAMPLE_RATE * 2 * 6
MAX_ASSISTANT_BYTES = SAMPLE_RATE * 2 * 14
MIN_CLIP_BYTES = SAMPLE_RATE * 2 // 4
TRANSCRIBER = threading.BoundedSemaphore(1)
CONVERSATION_TRANSCRIBER = threading.BoundedSemaphore(1)


def spoken_text(decoded):
    # whisper.cpp can emit a decoder marker for silence inside an otherwise valid clip.
    return " ".join(re.sub(r"\[BLANK_AUDIO\]", " ", decoded, flags=re.I).split())


def transcribe(pcm, executable, model, *, dictation=False, assistant=False):
    limit = SAMPLE_RATE * 2 * 120 if dictation else MAX_ASSISTANT_BYTES if assistant else MAX_CLIP_BYTES
    if len(pcm) % 2 or not MIN_CLIP_BYTES <= len(pcm) <= limit:
        raise ValueError("The microphone clip is too short or too long.")
    if not TRANSCRIBER.acquire(blocking=False):
        raise RuntimeError("A voice search is already running. Try again in a moment.")
    try:
        with tempfile.TemporaryDirectory(prefix="flowread-voice-") as temporary:
            clip = Path(temporary) / "spoken.wav"
            result = Path(temporary) / "transcript"
            with wave.open(str(clip), "wb") as audio:
                audio.setparams((1, 2, SAMPLE_RATE, 0, "NONE", "not compressed"))
                audio.writeframes(pcm)
            args = [
                executable, "-m", model, "-f", str(clip), "-l", "en", "-t", "4",
                "-ng", "-nt", "-otxt", "-of", str(result),
            ]
            if assistant:
                # Whisper decodes 50 audio frames per second. Leave room for leading and trailing silence.
                args.extend(("-ac",str(max(320,(len(pcm) + 639) // 640 + 64)),"-nf","-bs","1","-bo","1"))
            subprocess.run(args, cwd=temporary, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, check=True, timeout=900 if dictation else 20)
            return spoken_text(result.with_suffix(".txt").read_text(encoding="utf-8"))[:32000 if dictation else 1000 if assistant else 160]
    finally:
        TRANSCRIBER.release()


def conversation_transcript(pcm, command, executable, model, vosk=None):
    if not command and not vosk:
        return transcribe(pcm, executable, model, assistant=True)
    if len(pcm) % 2 or not MIN_CLIP_BYTES <= len(pcm) <= MAX_ASSISTANT_BYTES:
        raise ValueError("The microphone clip is too short or too long.")
    if not CONVERSATION_TRANSCRIBER.acquire(blocking=False):
        raise RuntimeError("The assistant is transcribing another turn. Try again.")
    try:
        if vosk:
            from assistant_stt_vosk import recognize
            try:
                return recognize(pcm, *vosk)[:1000]
            except (ImportError, OSError, RuntimeError):
                if not command:
                    return transcribe(pcm, executable, model, assistant=True)
        result = subprocess.run([command],input=pcm,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,check=True,timeout=12)
        return " ".join(result.stdout.decode("utf-8").split())[:1000]
    finally:
        CONVERSATION_TRANSCRIBER.release()
