package wordperch.plugin.testing.provider

import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.awaitCancellation
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.ActionCapability
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Citation
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Execution
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.ImageDescription
import wordperch.plugin.api.ImageDescriptionProvider
import wordperch.plugin.api.ImageRequest
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.SpeechProvider
import wordperch.plugin.api.SpeechRequest
import wordperch.plugin.api.SpeechResult
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TranscriptionProvider
import wordperch.plugin.api.TranscriptionRequest
import wordperch.plugin.api.TranscriptionResult
import wordperch.plugin.api.Usage
import wordperch.plugin.api.Voice
import wordperch.plugin.api.WordTiming

/**
 * The parts every stand-in modality provider shares: a count of what reached its "engine", a stall for cancellation
 * checks, and a price of one millionth of a dollar per unit, refused before sending when the reader's bound is lower.
 */
@ExperimentalModalities
abstract class StandInModality {
    private val stall = AtomicBoolean()
    private val count = AtomicInteger()
    /** Requests that reached the stand-in's engine. */
    val sent get() = count.get()

    fun stallNext() = stall.set(true)

    /** Checks the price against [maxCost] before anything is sent, then "sends": counts, and stalls when asked. */
    protected suspend fun send(units: Int, maxCost: Long?): Usage {
        if (maxCost != null && units > maxCost) throw ProviderFailure(ProviderProblem.QUOTA, "the request costs more than the reader's bound")
        count.incrementAndGet()
        if (stall.compareAndSet(true, false)) awaitCancellation()
        return Usage(model = MODEL, inputUnits = units.toLong(), cost = units.toLong(), currency = "USD", reference = "standin-$sent")
    }

    protected fun declaration(id: String, label: String, task: String, actions: List<String> = emptyList()): ProviderDeclaration {
        val (input, output) = TaskCapability.MODALITY_TASKS.getValue(task)
        return ProviderDeclaration(
            id = id, label = label, execution = Execution.IN_PROCESS, destination = Destination.LOCAL,
            recipient = "local", payer = "local", account = AccountModel.NONE,
            tasks = listOf(TaskCapability(task, input = input.sorted(), output = output.sorted(), live = task == TaskCapability.CONVERSATION)),
            disclosure = Disclosure(cost = "Free. A stand-in for tests.", dataHandling = "Keeps nothing. A stand-in for tests.",
                licensing = "Part of WordPerch's tests."),
            branding = Branding(monogram = "S"),
            models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo(MODEL, "Stand-in"))),
            actions = actions.map { ActionCapability(it, task) },
        )
    }

    companion object {
        /** The one model every stand-in declares. */
        const val MODEL = "stand-in-1"
    }
}

/**
 * A stand-in speech provider for Listen (#104): one voice, silent WAV audio, and one timing per word, 300 ms apart.
 * Copy its shape for a real voice provider and run [SpeechContract] against it.
 */
@ExperimentalModalities
class StandInSpeech : StandInModality(), SpeechProvider {
    override val declaration = declaration("standin-speech", "Stand-in voice", TaskCapability.SPEECH)
    override val voices = listOf(Voice("standin-calm", "Calm stand-in", listOf("en")))

    override suspend fun speak(request: SpeechRequest): SpeechResult {
        val voice = voices.firstOrNull { it.id == request.voice } ?: throw ProviderFailure(ProviderProblem.UNSUPPORTED, "unknown voice")
        if (request.language !in voice.languages) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "language")
        if (request.text.length > SpeechContract.MAX_SEGMENT) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "segment too long")
        val usage = send(request.text.length, request.maxCost)
        val words = Regex("\\S+").findAll(request.text).toList()
        val timings = words.mapIndexed { index, word -> WordTiming(word.range.first, word.range.last + 1, index * 300L, 250L) }
        return SpeechResult(WAV_HEADER + ByteArray(words.size * 300), "audio/wav", timings, usage)
    }

    companion object {
        /** The start of a WAV file. The rest is silence: the stand-in makes no real sound. */
        private val WAV_HEADER = "RIFF\u0000\u0000\u0000\u0000WAVE".encodeToByteArray()
    }
}

/** A stand-in transcription provider for dictation: it "hears" [words] in any recording of a type it takes. */
@ExperimentalModalities
class StandInTranscription(private val words: String = WORDS) : StandInModality(), TranscriptionProvider {
    override val declaration = declaration("standin-transcription", "Stand-in dictation", TaskCapability.TRANSCRIPTION)
    override val mediaTypes = listOf("audio/ogg", "audio/wav")

    override suspend fun transcribe(request: TranscriptionRequest): TranscriptionResult {
        if (request.mediaType !in mediaTypes) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "audio type")
        check(request.choice.modality == Modality.VOICE)
        return TranscriptionResult(words, send(request.audio.size, request.maxCost))
    }

    companion object {
        /** Synthetic words, written for these tests. */
        const val WORDS = "Why did Mara leave the key with Jory?"
    }
}

/**
 * A stand-in image description provider for figures (#72): it describes any figure it takes from its first context
 * entry, and cites that entry.
 */
@ExperimentalModalities
class StandInImageDescription : StandInModality(), ImageDescriptionProvider {
    override val declaration = declaration("standin-figures", "Stand-in figures", TaskCapability.IMAGE_DESCRIPTION)
    override val mediaTypes = listOf("image/png", "image/jpeg")
    override val maxImageBytes = 1_000_000

    override suspend fun describe(request: ImageRequest): ImageDescription {
        if (request.mediaType !in mediaTypes || request.image.size > maxImageBytes)
            throw ProviderFailure(ProviderProblem.UNSUPPORTED, "image type or size")
        check(request.choice.modality == Modality.IMAGE)
        val usage = send(request.image.size / 1000 + 1, request.maxCost)
        val first = request.context.firstOrNull()
        return ImageDescription(
            description = first?.let { "A figure: ${it.trimEnd('.')}." } ?: "A figure with no caption.",
            citations = listOfNotNull(first?.let { Citation(0, "Alt text") }),
            usage = usage,
        )
    }
}
