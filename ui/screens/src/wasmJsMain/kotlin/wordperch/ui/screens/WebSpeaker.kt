package wordperch.ui.screens

/**
 * The browser's speech synthesis (window.speechSynthesis). Word ranges come from the utterance's
 * boundary events; browsers that report no length get the word that starts there.
 */
class WebSpeaker : Speaker {
    private var turn = 0
    private var onDone: ((Boolean) -> Unit)? = null

    override var unavailable = false
        private set

    init { warmVoices() }

    override val voices: List<SpeechVoice>
        get() = voiceList().split('\u001e').filter { it.isNotEmpty() }.mapNotNull { record ->
            record.split('\u001f').takeIf { it.size == 3 }?.let { (id, name, language) -> SpeechVoice(id, name, language) }
        }

    override fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
        stop()
        val mine = ++turn
        this.onDone = onDone
        speakText(
            text, rate.toDouble(), voice, deviceOnly,
            onWord = { start, end -> if (mine == turn) onWord(start, end) },
            onEnd = { finished, failed ->
                if (mine == turn) {
                    if (failed && !deviceOnly) unavailable = true
                    val end = this.onDone
                    this.onDone = null
                    end?.invoke(finished)
                }
            },
        )
    }

    override fun stop() {
        turn++
        val waiting = onDone
        onDone = null
        cancelSpeech()
        waiting?.invoke(false)
    }
}

private fun warmVoices(): Unit = js("{ try { speechSynthesis.getVoices(); } catch (e) {} }")

/** The voices for the browser's language, local voices first: id, name and language per record. */
private fun voiceList(): String = js(
    """{
    const lang = (navigator.language || 'en').split('-')[0].toLowerCase();
    let names;
    try { names = new Intl.DisplayNames([navigator.language || 'en'], {type: 'language'}); } catch (e) { names = null; }
    const all = speechSynthesis.getVoices().filter(v => (v.lang || '').toLowerCase().startsWith(lang));
    all.sort((a, b) => (b.localService - a.localService) || (b.default - a.default) || a.name.localeCompare(b.name));
    const clean = (t) => String(t || '').replace(/[\u001e\u001f]/g, ' ');
    return all.map(v => [v.voiceURI, v.name, (names && v.lang ? names.of(v.lang) : v.lang) || v.lang].map(clean).join('\u001f')).join('\u001e');
}""",
)

/**
 * Speaks [text]. [onEnd] gets (finished, failed): failed when the browser has no working voice.
 * A watchdog ends a turn that never starts, as headless and voiceless browsers stay silent.
 */
private fun speakText(text: String, rate: Double, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onEnd: (Boolean, Boolean) -> Unit): Unit = js(
    """{
    const voices = deviceOnly || voice !== null ? speechSynthesis.getVoices() : [];
    const lang = (navigator.language || 'en').split('-')[0].toLowerCase();
    const local = voices.filter(v => v.localService === true && (v.lang || '').split('-')[0].toLowerCase() === lang);
    const v = voice !== null ? voices.find(x => x.voiceURI === voice) :
        deviceOnly ? local.find(x => x.default) || local[0] : null;
    if (deviceOnly && (!v || v.localService !== true)) { onEnd(false, false); return; }
    const u = new SpeechSynthesisUtterance(text);
    u.rate = Math.max(0.1, Math.min(10, rate));
    if (v) { u.voice = v; u.lang = v.lang; } else { u.lang = navigator.language || 'en-US'; }
    let started = false, over = false;
    const end = (finished, failed) => { if (!over) { over = true; onEnd(finished, failed); } };
    u.onstart = () => { started = true; };
    u.onboundary = (e) => {
        started = true;
        if (e.name && e.name !== 'word') return;
        const at = e.charIndex;
        let to = at + (e.charLength || 0);
        if (to <= at) { const m = /^[^\s]+/.exec(text.substring(at)); to = at + (m ? m[0].length : 0); }
        onWord(at, to);
    };
    u.onend = () => end(true, false);
    u.onerror = (e) => end(false, e.error !== 'interrupted' && e.error !== 'canceled');
    // Chrome drops utterances that are garbage collected before they end; keep this one reachable.
    (window.__wpUtterances = window.__wpUtterances || new Set()).add(u);
    const release = () => window.__wpUtterances.delete(u);
    u.addEventListener('end', release); u.addEventListener('error', release);
    speechSynthesis.speak(u);
    setTimeout(() => { if (!started && !over && !speechSynthesis.speaking) { release(); end(false, true); } }, 4000);
}""",
)

private fun cancelSpeech(): Unit = js("{ try { speechSynthesis.cancel(); } catch (e) {} }")
