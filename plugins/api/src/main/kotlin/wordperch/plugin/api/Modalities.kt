package wordperch.plugin.api

/**
 * Speech, transcription and image description providers (#71): each modality has its own small interface, request and
 * result, so a provider for one never receives another's input. These are slots for Listen's voice providers (#104) and
 * figure descriptions (#72), and live voice conversations ([RealtimeVoiceProvider], #170, #202). Their shape may still
 * change before those land, so using them needs an opt-in.
 *
 * Core keeps what it keeps for text: it decides who may ask and from where, checks consent and spend bounds, runs one
 * request per reader and provider, writes the receipt and falls back to the device's own voices. A book's images and
 * audio leave the server only in a request built from the reader's own [ReaderChoice] of that modality.
 */
@RequiresOptIn("Speech, transcription, image description and live voice providers may change before #104, #72 and #59 settle them.")
@Retention(AnnotationRetention.BINARY)
@Target(AnnotationTarget.CLASS, AnnotationTarget.FUNCTION, AnnotationTarget.PROPERTY, AnnotationTarget.TYPEALIAS)
annotation class ExperimentalModalities

/**
 * A reader's explicit choice to send one [modality], such as tapping Describe on one figure. Core builds it from that
 * reader's action on [surface], never from a setting or a default, so a request without one can't be made.
 */
@ExperimentalModalities
class ReaderChoice(val modality: Modality, val surface: String) {
    init { require(modality != Modality.TEXT && surface.isNotBlank()) }
}

/** What every modality provider has: the declaration owners approve, and per-reader accounts when it has them. */
@ExperimentalModalities
interface ModalityProvider {
    /** Declares exactly one task from [TaskCapability.MODALITY_TASKS], with its exact modalities. */
    val declaration: ProviderDeclaration
    val accounts: ReaderAccounts? get() = null

    /** The models [reader] may choose, as [IntelligenceProvider.models] lists them (#202). */
    suspend fun models(reader: String): List<ModelInfo> = declaration.models?.models.orEmpty()
}

/** One voice a [SpeechProvider] offers. */
@ExperimentalModalities
class Voice(val id: String, val label: String, val languages: List<String>)

/**
 * Reads text aloud for Listen (#104). [speak] makes one segment's audio. Cancelling the calling coroutine stops the work
 * and closes the upstream request. Throws [ProviderFailure]; a failure never carries the text.
 */
@ExperimentalModalities
interface SpeechProvider : ModalityProvider {
    val voices: List<Voice>
    suspend fun speak(request: SpeechRequest): SpeechResult
}

/** One segment to read: [segment] is core's stable id for where it sits in the book, never a title or more text. */
@ExperimentalModalities
class SpeechRequest(
    val reader: String,
    val segment: String,
    val text: String,
    val voice: String,
    val language: String = "en",
    /** 1.0 is the voice's own pace. */
    val rate: Double = 1.0,
    /** The most this request may cost, in millionths of a US dollar, as in [TaskRequest.maxCost]. */
    val maxCost: Long? = null,
) {
    init { require(text.isNotEmpty() && rate in 0.5..3.0 && (maxCost == null || maxCost > 0)) }
    override fun toString() = "SpeechRequest($segment)"
}

/**
 * One segment's audio, in [mediaType] such as `audio/mpeg`. [timings] place each word for the read-along highlight and
 * Listen's position. Null says the provider has none, and core estimates them.
 */
@ExperimentalModalities
class SpeechResult(val audio: ByteArray, val mediaType: String, val timings: List<WordTiming>?, val usage: Usage = Usage()) {
    override fun toString() = "SpeechResult($mediaType, ${audio.size} bytes)"
}

/** One word: characters [start] up to [end] of the request's text, heard from [atMillis] for [durationMillis]. */
@ExperimentalModalities
class WordTiming(val start: Int, val end: Int, val atMillis: Long, val durationMillis: Long)

/** Turns a reader's recorded words into text, for dictation. Throws [ProviderFailure]; a failure never carries text. */
@ExperimentalModalities
interface TranscriptionProvider : ModalityProvider {
    /** The audio types it takes, such as `audio/ogg`. */
    val mediaTypes: List<String>
    suspend fun transcribe(request: TranscriptionRequest): TranscriptionResult
}

@ExperimentalModalities
class TranscriptionRequest(
    val reader: String,
    val audio: ByteArray,
    val mediaType: String,
    val choice: ReaderChoice,
    val language: String = "en",
    val maxCost: Long? = null,
) {
    init { require(audio.isNotEmpty() && choice.modality == Modality.VOICE && (maxCost == null || maxCost > 0)) }
    override fun toString() = "TranscriptionRequest($mediaType)"
}

@ExperimentalModalities
class TranscriptionResult(val text: String, val usage: Usage = Usage()) {
    override fun toString() = "TranscriptionResult"
}

/**
 * Describes one figure a reader chose (#72). It sees that image and the [ImageRequest.context] the reader approved,
 * such as its alt text, caption and nearby text, and nothing else from the book. Image input only: no task makes images.
 */
@ExperimentalModalities
interface ImageDescriptionProvider : ModalityProvider {
    /** The image types it takes, such as `image/png`. */
    val mediaTypes: List<String>
    /** The largest image it takes, in bytes. */
    val maxImageBytes: Int
    suspend fun describe(request: ImageRequest): ImageDescription
}

@ExperimentalModalities
class ImageRequest(
    val reader: String,
    val image: ByteArray,
    val mediaType: String,
    /** The figure's alt text, caption and nearby text, as approved passages. A citation names one by its index. */
    val context: List<String>,
    val choice: ReaderChoice,
    val language: String = "en",
    val maxCost: Long? = null,
) {
    init { require(image.isNotEmpty() && choice.modality == Modality.IMAGE && (maxCost == null || maxCost > 0)) }
    override fun toString() = "ImageRequest($mediaType)"
}

/** A plain description, citing the [ImageRequest.context] entries it relies on. */
@ExperimentalModalities
class ImageDescription(val description: String, val citations: List<Citation>, val usage: Usage = Usage()) {
    override fun toString() = "ImageDescription"
}

/**
 * A live spoken conversation about one passage (#170, #202): the conversation task, voice both ways. The reader's speech
 * reaches the provider only after they start talking, through core, which keeps no audio and records only the session's
 * start, end and usage. Any action the provider proposes goes through core's [ActionGate].
 */
@ExperimentalModalities
interface RealtimeVoiceProvider : ModalityProvider {
    /**
     * Opens one conversation. [events] receives, in order, what was heard and answered, the answer's audio, any action
     * it proposes, and one [VoiceEvent.Ended] last. Cancelling the calling coroutine while it opens closes the upstream.
     * Throws [ProviderFailure]: [ProviderProblem.UNSUPPORTED], with nothing opened, for a language, model or action the
     * provider doesn't declare.
     */
    suspend fun open(request: VoiceRequest, events: (VoiceEvent) -> Unit): VoiceSession
}

/** What a [RealtimeVoiceProvider] hears and plays: 16-bit signed little-endian PCM, mono, at [SAMPLE_RATE]. */
@ExperimentalModalities
object VoiceAudio {
    const val SAMPLE_RATE = 24_000
}

@ExperimentalModalities
class VoiceRequest(
    val reader: String,
    /** The passage the conversation is about, fenced and approved by core. The only text from the book it gets. */
    val passage: String,
    val choice: ReaderChoice,
    val language: String = "en",
    /** The model core resolved from [IntelligenceProvider.models], or null for the provider's default. */
    val model: String? = null,
    /** The actions core offers in this session, each one the declaration lists. Empty offers none. */
    val actions: List<String> = emptyList(),
    val maxCost: Long? = null,
) {
    init { require(passage.isNotEmpty() && choice.modality == Modality.VOICE && (maxCost == null || maxCost > 0)) }
    override fun toString() = "VoiceRequest(${choice.surface})"
}

/** One open conversation. Its calls may come from any thread, but never two at once. */
@ExperimentalModalities
interface VoiceSession {
    /** More of the reader's speech, in [VoiceAudio]'s format. */
    suspend fun audio(pcm: ByteArray)
    /** A line the reader typed instead of speaking. */
    suspend fun text(words: String)
    /** Ends the conversation and closes the upstream, then delivers [VoiceEvent.Ended]. A second call does nothing. */
    suspend fun end(): Usage
}

@ExperimentalModalities
sealed interface VoiceEvent {
    /**
     * What the reader said. Pieces arrive with [final] false; the final one carries the whole line. [turn] names the
     * reader's turn, the same for its pieces and unique in the session.
     */
    class Heard(val text: String, val final: Boolean, val turn: String) : VoiceEvent {
        override fun toString() = "Heard($turn, final=$final)"
    }

    /** What the voice is saying, in pieces, then whole when [final]. */
    class Answer(val text: String, val final: Boolean) : VoiceEvent {
        override fun toString() = "Answer(final=$final)"
    }

    class Audio(val pcm: ByteArray) : VoiceEvent {
        override fun toString() = "Audio(${pcm.size} bytes)"
    }

    /** An action the provider asks core to take for the reader. Core takes it only if [ActionGate] admits it. */
    class Proposed(val action: ProposedAction) : VoiceEvent {
        override fun toString() = "Proposed(${action.action})"
    }

    /** The conversation ended, always last. [problem] is null when it ended as asked, such as by [VoiceSession.end]. */
    class Ended(val problem: ProviderProblem? = null) : VoiceEvent {
        override fun toString() = "Ended($problem)"
    }
}
