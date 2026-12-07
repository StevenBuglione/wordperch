"""Deliver GPT Realtime audio to an iOS media element when its RTC peer is suspended."""
from concurrent.futures import ThreadPoolExecutor
from secrets import token_urlsafe
from threading import Lock
from time import monotonic
import asyncio
from array import array
from contextlib import suppress
import io
import json
from pathlib import Path
import os
import re
import unicodedata
import sys
import wave

from live_voice import VoiceError, negotiate, end_voice


def spoken_words(text):
    """Canonicalize common spoken reader settings before accepting a voiced result."""
    units = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
    tens = "zero ten twenty thirty forty fifty sixty seventy eighty ninety".split()
    def number(value):
        if value < 20:
            return units[value]
        if value < 100:
            return (tens[value//10] + " " + (units[value%10] if value%10 else "")).strip()
        scale, word = (1000, "thousand") if value >= 1000 else (100, "hundred")
        return number(value//scale) + " " + word + (" " + number(value%scale) if value%scale else "")
    text = unicodedata.normalize("NFKC", text).casefold().replace("’", "'").replace("'", "")
    text = re.sub(r"(?<![a-z0-9])([0-9]{1,4})(?![0-9])", lambda match: number(int(match[1]))+" ", text)
    text = re.sub(r"\bwpm\b", "words per minute", text).replace("%", " percent ")
    text = re.sub(r"\b(hundred|thousand) and ", r"\1 ", text)
    return re.findall(r"[^\W_]+", text)


def load_media_runtime():
    runtime = os.environ.get("WORDPERCH_GPT_RELAY_RUNTIME")
    if runtime and runtime not in sys.path:
        sys.path.insert(0, runtime)
        # Some installations keep the pure Python aiortc wheel beside its native dependencies.
        for wheel in sorted(Path(runtime).glob("aiortc-*-py3-none-any.whl")):
            sys.path.insert(0,str(wheel))


def render_voice_reply(text):
    if not isinstance(text, str) or not 1 <= len(text.strip()) <= 1200:
        raise ValueError("Invalid realtime reply.")
    load_media_runtime()
    try:
        return asyncio.run(render(text.strip()))
    except (ImportError, asyncio.TimeoutError) as error:
        raise VoiceError("GPT realtime audio is unavailable on this gateway.") from error


async def render(text):
    from aiortc import RTCPeerConnection, RTCConfiguration, RTCBundlePolicy, RTCSessionDescription, AudioStreamTrack
    from av.audio.resampler import AudioResampler

    peer = RTCPeerConnection(RTCConfiguration(iceServers=[],bundlePolicy=RTCBundlePolicy.MAX_BUNDLE))
    # A voice turn starts on input speech. The fixed cue stays on the gateway;
    # the listener hears only the realtime model reading the confirmed app result.
    class CueTrack(AudioStreamTrack):
        source = None
        async def recv(self):
            frame = await super().recv()
            if self.source:
                size = frame.samples * 2
                frame.planes[0].update(self.source.read(size).ljust(size,b"\0"))
            return frame

    cue = CueTrack()
    peer.addTrack(cue)
    events = peer.createDataChannel("oai-events")
    connected, ready, done = asyncio.Event(), asyncio.Event(), asyncio.Event()
    samples = bytearray()
    started = False
    listener = None
    call = None
    resampler = AudioResampler(format="s16", layout="mono", rate=24000)

    served=set()
    fragments=[]
    final_transcript=""

    @events.on("open")
    def opened():
        connected.set()

    @events.on("message")
    def message(raw):
        nonlocal final_transcript
        try:
            data = json.loads(raw)
        except (ValueError, TypeError):
            return
        if data.get("type") == "output_transcript.added":
            fragments.append(data.get("item",{}).get("text") or "")
        if data.get("type") == "session.started":
            ready.set()
        if data.get("type") == "delegation.created":
            item=data.get("item",{})
            identifier=item.get("id")
            if identifier and item.get("target")=="client" and identifier not in served:
                served.add(identifier)
                events.send(json.dumps({"type":"delegation.context.append","delegation_item_id":identifier,
                    "channel":"speakable","content":[{"type":"input_text","text":text}]}))
        if data.get("type") == "turn.done" and data.get("turn", {}).get("role") == "assistant":
            final_transcript = data["turn"].get("transcript") or ""
            done.set()

    async def consume(track):
        nonlocal started
        silent_frames = 0
        while len(samples) < 4_800_000:
            frame = await track.recv()
            for mono in resampler.resample(frame):
                chunk = bytes(mono.planes[0])[:mono.samples * 2]
                loud = max(map(abs, array("h", chunk)), default=0) > 96
                started |= loud
                if started:
                    samples.extend(chunk)
                    silent_frames = 0 if loud else silent_frames + mono.samples
                    if done.is_set() and silent_frames >= 9600:
                        return
                    if silent_frames >= 48000:
                        return

    @peer.on("track")
    def track_received(track):
        nonlocal listener
        if track.kind == "audio":
            listener = asyncio.create_task(consume(track))

    try:
        await peer.setLocalDescription(await peer.createOffer())
        call = await asyncio.to_thread(negotiate, peer.localDescription.sdp, False, None, text)
        await peer.setRemoteDescription(RTCSessionDescription(sdp=call["sdp"], type="answer"))
        await asyncio.wait_for(connected.wait(), 16)
        # The data channel can open before the voice model is listening.
        await asyncio.wait_for(ready.wait(),8)
        await asyncio.sleep(.25)
        with wave.open(str(Path(__file__).with_name("voice-cue.wav")),"rb") as src:
            cue_bytes=src.readframes(src.getnframes())
        cue.source = io.BytesIO(cue_bytes)
        if listener is None:
            raise VoiceError("GPT realtime did not provide an audio track.")
        try:
            await asyncio.wait_for(asyncio.shield(listener), 9)
        except asyncio.TimeoutError:
            if not started and not served:
                cue.source = io.BytesIO(cue_bytes)
            await asyncio.wait_for(asyncio.shield(listener), 36)
        if not started:
            raise VoiceError("GPT realtime did not return speech.")
        if not done.is_set():
            with suppress(asyncio.TimeoutError):
                await asyncio.wait_for(done.wait(), 1.5)
        expected = spoken_words(text)
        if not expected or all(spoken_words(actual) != expected for actual in (final_transcript, "".join(fragments))):
            raise VoiceError("GPT realtime did not repeat the confirmed reader result.")
        result = io.BytesIO()
        with wave.open(result, "wb") as out:
            out.setparams((1, 2, 24000, 0, "NONE", "not compressed"))
            out.writeframes(samples)
        return result.getvalue()
    finally:
        if listener:
            listener.cancel()
            with suppress(asyncio.CancelledError, Exception):
                await listener
        await peer.close()
        if call:
            await asyncio.to_thread(end_voice, call["id"])


# iOS's system media loader makes its own range requests after the WebView sleeps.
# Each short-lived capability is restricted to one generated WAV and supports seeks.

_media = {}
_media_lock = Lock()
_renderer = ThreadPoolExecutor(max_workers=2, thread_name_prefix="wordperch-voice")


def issue_media(text):
    if not isinstance(text, str) or not 1 <= len(text.strip()) <= 1200:
        raise ValueError("Invalid realtime reply.")
    now = monotonic()
    with _media_lock:
        for key, (until, _) in list(_media.items()):
            if until <= now:
                del _media[key]
        if len(_media) >= 16 or sum(not job.done() for _, job in _media.values()) >= 2:
            raise VoiceError("The voice player is busy. Try again shortly.")
        key = token_urlsafe(32)
        _media[key] = (now + 150, _renderer.submit(render_voice_reply, text.strip()))
    return {"ticket": key}


def media_bytes(key):
    with _media_lock:
        entry = _media.get(key)
        if not entry or entry[0] <= monotonic():
            _media.pop(key, None)
            return None
    return entry[1].result(timeout=70)
