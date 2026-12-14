package wordperch.ui.screens

import kotlin.coroutines.resume
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlinx.coroutines.suspendCancellableCoroutine
import wordperch.ui.screens.voice.VoiceAudio

/**
 * The browser's microphone and speaker for Talk through the server (#170), through Web Audio. The
 * microphone is asked for and opened only inside [hear], and its tracks are stopped by [stopHearing], so the browser
 * shows its own indicator only then. Speech crosses into the page as base64 strings; nothing is written anywhere.
 */
@OptIn(ExperimentalEncodingApi::class)
class WebVoiceAudio : VoiceAudio {
    override suspend fun hear(chunk: (ByteArray) -> Unit): Boolean {
        stopHearing()
        return suspendCancellableCoroutine { done ->
            startMicrophone({ data -> chunk(Base64.decode(data)) }) { allowed -> if (done.isActive) done.resume(allowed) }
        }
    }

    override fun stopHearing() = stopMicrophone()

    override fun play(pcm: ByteArray, drained: () -> Unit) {
        if (pcm.size >= 2) playSpeech(Base64.encode(pcm), drained)
    }

    override fun stopPlaying() = stopSpeech()

    override fun release() {
        stopMicrophone()
        stopSpeech()
    }
}

private fun startMicrophone(chunk: (String) -> Unit, done: (Boolean) -> Unit): Unit = js("""{
    try {
        navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } }).then(function (stream) {
            // The browser's own rate, averaged down to 24 kHz here, so every browser can connect the microphone.
            var context = new AudioContext();
            var source = context.createMediaStreamSource(stream);
            var node = context.createScriptProcessor(4096, 1, 1);
            var step = context.sampleRate / 24000, at = 0;
            node.onaudioprocess = function (e) {
                var f = e.inputBuffer.getChannelData(0), s = '';
                for (; at < f.length; at += step) {
                    var from = Math.floor(at), to = Math.min(f.length, Math.max(from + 1, Math.floor(at + step))), sum = 0;
                    for (var j = from; j < to; j++) sum += f[j];
                    var v = Math.max(-1, Math.min(1, sum / (to - from))), n = (v < 0 ? v * 32768 : v * 32767) | 0;
                    s += String.fromCharCode(n & 255, (n >> 8) & 255);
                }
                at -= f.length;
                chunk(btoa(s));
            };
            source.connect(node); node.connect(context.destination);
            globalThis.wordperchMicrophone = { stream: stream, context: context, node: node };
            done(true);
        }, function () { done(false); });
    } catch (e) { done(false); }
}""")

private fun stopMicrophone(): Unit = js("""{
    var m = globalThis.wordperchMicrophone; globalThis.wordperchMicrophone = null;
    if (m) { try { m.node.onaudioprocess = null; m.stream.getTracks().forEach(function (t) { t.stop(); }); m.context.close(); } catch (e) {} }
}""")

private fun playSpeech(data: String, drained: () -> Unit): Unit = js("""{
    var p = globalThis.wordperchSpeech;
    if (!p) { p = globalThis.wordperchSpeech = { context: new AudioContext({ sampleRate: 24000 }), at: 0, playing: new Set() }; }
    var raw = atob(data), frames = raw.length >> 1, buffer = p.context.createBuffer(1, frames, 24000), f = buffer.getChannelData(0);
    for (var i = 0; i < frames; i++) { var n = raw.charCodeAt(2 * i) | (raw.charCodeAt(2 * i + 1) << 8); f[i] = (n << 16 >> 16) / 32768; }
    var source = p.context.createBufferSource(); source.buffer = buffer; source.connect(p.context.destination);
    var at = Math.max(p.context.currentTime, p.at); source.start(at); p.at = at + buffer.duration;
    p.playing.add(source);
    source.onended = function () { if (!p.playing.delete(source)) return; if (p.playing.size === 0) drained(); };
    if (p.context.state === 'suspended') p.context.resume();
}""")

private fun stopSpeech(): Unit = js("""{
    var p = globalThis.wordperchSpeech;
    if (p) { var all = Array.from(p.playing); p.playing.clear(); p.at = 0; all.forEach(function (s) { try { s.stop(); } catch (e) {} }); }
}""")
