package wordperch.ui.screens

import kotlinx.cinterop.CValue
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.ObjCSignatureOverride
import kotlinx.cinterop.useContents
import platform.AVFAudio.AVAudioSession
import platform.AVFAudio.AVAudioSessionCategoryPlayback
import platform.AVFAudio.AVSpeechBoundary
import platform.AVFAudio.AVSpeechSynthesisVoice
import platform.AVFAudio.AVSpeechSynthesizer
import platform.AVFAudio.AVSpeechSynthesizerDelegateProtocol
import platform.AVFAudio.AVSpeechUtterance
import platform.AVFAudio.AVSpeechUtteranceDefaultSpeechRate
import platform.AVFAudio.AVSpeechUtteranceMaximumSpeechRate
import platform.AVFAudio.setActive
import platform.Foundation.NSLocale
import platform.Foundation.NSRange
import platform.Foundation.currentLocale
import platform.Foundation.languageCode
import platform.Foundation.localizedStringForLanguageCode
import platform.darwin.NSObject

/** iOS's own speech synthesizer. Its delegate calls arrive on the main thread. */
@OptIn(ExperimentalForeignApi::class)
class IosSpeaker : Speaker {
    private val synth = AVSpeechSynthesizer()
    private var current: AVSpeechUtterance? = null
    private var onWord: ((Int, Int) -> Unit)? = null
    private var onDone: ((Boolean) -> Unit)? = null

    private val delegate = object : NSObject(), AVSpeechSynthesizerDelegateProtocol {
        override fun speechSynthesizer(synthesizer: AVSpeechSynthesizer, willSpeakRangeOfSpeechString: CValue<NSRange>, utterance: AVSpeechUtterance) {
            if (utterance != current) return
            willSpeakRangeOfSpeechString.useContents { onWord?.invoke(location.toInt(), (location + length).toInt()) }
        }
        @ObjCSignatureOverride
        override fun speechSynthesizer(synthesizer: AVSpeechSynthesizer, didFinishSpeechUtterance: AVSpeechUtterance) = end(didFinishSpeechUtterance, true)
        @ObjCSignatureOverride
        override fun speechSynthesizer(synthesizer: AVSpeechSynthesizer, didCancelSpeechUtterance: AVSpeechUtterance) = end(didCancelSpeechUtterance, false)
    }

    init { synth.delegate = delegate }

    private fun end(utterance: AVSpeechUtterance, done: Boolean) {
        if (utterance != current) return
        current = null; onWord = null
        onDone?.also { onDone = null }?.invoke(done)
    }

    override val voices: List<SpeechVoice>
        get() {
            val language = NSLocale.currentLocale.languageCode
            return AVSpeechSynthesisVoice.speechVoices().filterIsInstance<AVSpeechSynthesisVoice>()
                .filter { it.language.startsWith(language) }
                .sortedWith(compareBy({ -it.quality.toInt() }, { it.name }))
                .map { v -> SpeechVoice(v.identifier, v.name, NSLocale.currentLocale.localizedStringForLanguageCode(v.language) ?: v.language) }
        }

    override fun speak(text: String, rate: Float, voice: String?, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
        stop()
        // Reading aloud plays through the silent switch, as audiobooks do.
        runCatching {
            AVAudioSession.sharedInstance().setCategory(AVAudioSessionCategoryPlayback, null)
            AVAudioSession.sharedInstance().setActive(true, null)
        }
        val u = AVSpeechUtterance(string = text)
        u.voice = voice?.let { AVSpeechSynthesisVoice.voiceWithIdentifier(it) }
            ?: AVSpeechSynthesisVoice.voiceWithLanguage(NSLocale.currentLocale.languageCode)
        u.rate = (AVSpeechUtteranceDefaultSpeechRate * rate).coerceAtMost(AVSpeechUtteranceMaximumSpeechRate)
        current = u; this.onWord = onWord; this.onDone = onDone
        synth.speakUtterance(u)
    }

    override fun stop() {
        val waiting = onDone
        current = null; onWord = null; onDone = null
        if (synth.isSpeaking()) synth.stopSpeakingAtBoundary(AVSpeechBoundary.AVSpeechBoundaryImmediate)
        waiting?.invoke(false)
    }
}
