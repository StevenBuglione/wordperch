"""A short-lived GPT audio session dedicated to an authenticated Perch reader."""
import asyncio
from array import array
from contextlib import suppress
import json
import logging
from queue import Empty, Full, Queue
from secrets import token_urlsafe
from threading import Lock, Thread
from time import monotonic

from live_voice import VoiceError, append_voice, end_voice, negotiate
from live_voice_relay import load_media_runtime, spoken_words


END = object()
log = logging.getLogger(__name__)


class WarmSpeech:
    def __init__(self):
        self.expires = monotonic() + 80
        self.loop = asyncio.new_event_loop()
        self.closed = False
        self.request = None
        self.lock = Lock()
        self.replies = 0
        Thread(target=self.run,daemon=True).start()

    def run(self):
        try:
            self.loop.run_until_complete(self.session())
        except (ImportError, OSError, VoiceError, asyncio.TimeoutError) as error:
            log.info('Perch speech session ended: %s',type(error).__name__)
        finally:
            with self.lock:
                self.closed = True
            self.loop.run_until_complete(self.loop.shutdown_default_executor())
            self.loop.close()

    async def session(self):
        load_media_runtime()
        from aiortc import AudioStreamTrack, RTCBundlePolicy, RTCConfiguration, RTCPeerConnection, RTCSessionDescription
        from av.audio.resampler import AudioResampler

        peer = RTCPeerConnection(RTCConfiguration(iceServers=[],bundlePolicy=RTCBundlePolicy.MAX_BUNDLE))
        peer.addTrack(AudioStreamTrack())
        channel = peer.createDataChannel('oai-events')
        connected, complete = asyncio.Event(), asyncio.Event()
        requested = asyncio.Event()
        reader = None
        call = None
        turn = None
        first = False
        confirmed = False
        transcript = []
        pending = bytearray()
        expected = []
        prefix_confirmed = False

        def finish():
            if turn:
                payload = pending if confirmed else b''
                if payload:
                    turn.put_nowait(bytes(payload))
                turn.put_nowait(END if confirmed else None)

        @channel.on('message')
        def message(raw):
            nonlocal confirmed, prefix_confirmed
            try:
                event = json.loads(raw)
                kind = event.get('type')
                if kind == 'session.started':
                    connected.set()
                if not turn:
                    return
                if kind == 'output_transcript.added':
                    transcript.append(event.get('item',{}).get('text',''))
                    heard = spoken_words(''.join(transcript))
                    prefix_confirmed = len(heard) >= 2 and heard == expected[:len(heard)]
                if kind == 'turn.done' and event.get('turn',{}).get('role') == 'assistant':
                    heard = spoken_words(event['turn'].get('transcript') or '') or spoken_words(''.join(transcript))
                    confirmed = bool(expected) and heard == expected
                    if not confirmed:
                        log.warning('Perch speech result differed from confirmed text')
                    self.loop.call_later(.35,complete.set)
            except (TypeError, ValueError):
                return

        async def pcm(track):
            nonlocal first
            resampler = AudioResampler(format='s16',layout='mono',rate=24000)
            while True:
                for frame in resampler.resample(await track.recv()):
                    if not turn:
                        continue
                    data = bytes(frame.planes[0])[:frame.samples * 2]
                    first = first or max(map(abs,array('h',data)),default=0) > 120
                    if first:
                        pending.extend(data)
                    # Start playback as soon as the generated transcript agrees with the app.
                    if len(pending) >= 4800 and (confirmed or prefix_confirmed):
                        turn.put_nowait(bytes(pending))
                        pending.clear()

        @peer.on('track')
        def on_track(track):
            nonlocal reader
            if track.kind == 'audio':
                reader = asyncio.create_task(pcm(track))

        self.requested = requested
        try:
            await peer.setLocalDescription(await peer.createOffer())
            call = await asyncio.to_thread(negotiate,peer.localDescription.sdp,False,None,speech_only=True)
            await peer.setRemoteDescription(RTCSessionDescription(sdp=call['sdp'],type='answer'))
            await asyncio.wait_for(connected.wait(),8)
            while self.replies < 16:
                if self.request:
                    requested.set()
                await asyncio.wait_for(requested.wait(),max(.1,self.expires-monotonic()))
                requested.clear()
                text, turn = self.request
                expected = spoken_words(text)
                first = confirmed = prefix_confirmed = False
                transcript.clear()
                pending.clear()
                complete.clear()
                await asyncio.to_thread(append_voice,call['id'], 'Read this confirmed Wordperch answer exactly, with no added words: ' + text)
                await asyncio.wait_for(complete.wait(),24)
                with self.lock:
                    self.request = None
                    self.replies += 1
                    self.expires = monotonic() + 80
                finish()
                turn = None
                if not confirmed:
                    break
        finally:
            if reader:
                reader.cancel()
                with suppress(asyncio.CancelledError,Exception):
                    await reader
            with suppress(Full):
                finish()
            await peer.close()
            if call:
                await asyncio.to_thread(end_voice,call['id'])

    def claim(self, text):
        with self.lock:
            if self.closed or self.request or self.expires <= monotonic() or self.replies >= 16:
                raise VoiceError('The warm audio session is unavailable.')
            self.request = (text,Queue(maxsize=320))
            if hasattr(self,'requested'):
                self.loop.call_soon_threadsafe(self.requested.set)
            return self.request[1]


_warm = {}
_lock = Lock()


def prewarm(scope):
    with _lock:
        for key, (_,session) in list(_warm.items()):
            if session.closed or session.expires <= monotonic():
                _warm.pop(key)
        for key, (owner,session) in _warm.items():
            if owner == scope and not session.request and session.replies < 16:
                return key, session.replies > 0
        if len(_warm) >= 2:
            raise VoiceError('The voice player is busy.')
        key = token_urlsafe(32)
        _warm[key] = scope,WarmSpeech()
        return key, False


def stream_reply(key, scope, text):
    if not isinstance(text,str) or not 1 <= len(text.strip()) <= 1080:
        raise ValueError('Invalid wordperch speech reply.')
    with _lock:
        owner,session = _warm.get(key,(None,None))
        if not session or owner != scope:
            raise VoiceError('The warm audio session is unavailable.')
        frames = session.claim(text.strip())
    try:
        first = frames.get(timeout=8)
    except Empty as error:
        raise VoiceError('The voice did not start in time.') from error
    if not isinstance(first,bytes):
        log.warning('Perch speech reply ended before verified audio')
        raise VoiceError('The voice did not return the requested reply.')

    def rest():
        yield first
        while True:
            try:
                chunk = frames.get(timeout=6)
            except Empty:
                return
            if chunk is END or chunk is None:
                return
            yield chunk

    return rest()
