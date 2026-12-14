package wordperch.plugin.testing.provider

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.ImageDescriptionProvider
import wordperch.plugin.api.ImageRequest
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ModalityProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderChoice
import wordperch.plugin.api.SpeechProvider
import wordperch.plugin.api.SpeechRequest
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TranscriptionProvider
import wordperch.plugin.api.TranscriptionRequest
import wordperch.plugin.api.Usage

/**
 * What every modality provider passes (#71), whatever it takes in: one declared task with exactly its modalities, a
 * refusal before anything is sent for what it doesn't support, the reader's spend bound, cancellation, declared hosts,
 * failures without text, and no secret in a log or a result. [SpeechContract], [TranscriptionContract] and
 * [ImageDescriptionContract] add what is particular to each.
 */
@ExperimentalModalities
abstract class ModalityContract<P : ModalityProvider> {
    interface Subject<P : ModalityProvider> : AutoCloseable {
        val provider: P
        /** How many requests reached the stand-in since the subject opened. */
        val sent: Int
        /** Makes the next request wait for cancellation instead of answering. */
        fun stallNext()
        /** Signs [reader] in at the stand-in, for a provider with per-reader accounts. */
        fun connect(reader: String) {}
        /** Every secret the stand-in uses, such as a synthetic key. None may reach a log or a result. */
        val secrets: List<String> get() = emptyList()
        /** A local provider's configured address, which it may report as its destination. */
        val configuredHosts: List<String> get() = emptyList()
        override fun close() {}
    }

    abstract fun subject(): Subject<P>
    /** The modality task this kind of provider declares, from [TaskCapability.MODALITY_TASKS]. */
    protected abstract val task: String
    /** Runs one request the provider supports for [reader] and returns its usage. */
    protected abstract suspend fun Subject<P>.supported(reader: String, maxCost: Long? = null): Usage
    /** Requests the provider must refuse as unsupported before anything is sent, by what is wrong with them. */
    protected abstract fun Subject<P>.unsupported(reader: String): Map<String, suspend () -> Unit>
    /** Text in the requests or the stand-in's answers that a failure must never repeat. */
    protected abstract fun Subject<P>.privateText(): List<String>

    private val opened = mutableListOf<Subject<P>>()
    internal val watch = SecretWatch()
    protected fun open() = subject().also { opened += it }

    /** Records something the provider returned, for the secrets check after each test. */
    protected fun saw(vararg values: Any?) = watch.saw(*values)

    protected fun failure(action: suspend () -> Unit): ProviderFailure =
        assertFailsWith<ProviderFailure> { runBlocking { action() } }.also { watch.saw(it) }

    @AfterTest fun closeSubjects() {
        try {
            watch.check(opened.flatMap { it.secrets })
        } finally {
            watch.close()
            opened.forEach { it.close() }
        }
    }

    private fun Subject<P>.ready(reader: String) = connect(reader)

    @Test fun theDeclarationIsOneTaskWithExactlyItsModalities(): Unit = open().run {
        val declaration = provider.declaration
        assertEquals(emptyList(), declaration.problems())
        assertEquals(listOf(task), declaration.tasks.map { it.task }, "one modality task")
        val (input, output) = TaskCapability.MODALITY_TASKS.getValue(task)
        assertEquals(input to output, declaration.tasks.single().input.toSet() to declaration.tasks.single().output.toSet())
        assertEquals(task == TaskCapability.CONVERSATION, declaration.tasks.single().live, "only the conversation is live")
        assertEquals(declaration.account.perReader, provider.accounts != null, "reader accounts exactly when each reader has one")
        // Core draws its badge and lists its models from what it declares (#202).
        assertTrue(declaration.branding != null && declaration.models != null, "declare branding and where models come from")
        val listed = runBlocking { connect("reader-a"); provider.models("reader-a") }
        for (model in listed) assertEquals(emptyList(), model.problems(declaration.tasks.map { it.task }), model.id)
    }

    @Test fun whatTheProviderDoesNotSupportIsRefusedBeforeAnythingIsSent(): Unit = open().run {
        ready("reader-a")
        val before = sent
        for ((why, request) in unsupported("reader-a")) {
            assertEquals(ProviderProblem.UNSUPPORTED, failure { request() }.problem, why)
            assertEquals(before, sent, "$why sends nothing")
        }
    }

    @Test fun aSignedOutReaderSendsNothing(): Unit = open().run {
        if (!provider.declaration.account.perReader) return@run
        val before = sent
        assertEquals(ProviderProblem.SIGNED_OUT, failure { supported("reader-a") }.problem)
        assertEquals(before, sent)
    }

    @Test fun usageNamesOnlyDeclaredHosts(): Unit = open().run {
        ready("reader-a")
        val usage = runBlocking { supported("reader-a") }
        saw(usage.model, usage.reference, usage.destinations)
        if ((usage.cost ?: 0) > 0) assertNotNull(usage.currency, "a cost has a currency")
        for (host in usage.destinations) assertTrue(provider.declaration.declares(host) || host in configuredHosts, "$host is declared")
    }

    @Test fun theReadersSpendBoundHolds(): Unit = open().run {
        ready("reader-a")
        val before = sent
        val result = runCatching { runBlocking { supported("reader-a", maxCost = 1) } }
        when (val refused = result.exceptionOrNull()) {
            null -> assertTrue((result.getOrThrow().cost ?: 0) <= 1, "the request cost no more than the bound")
            is ProviderFailure -> {
                saw(refused)
                assertEquals(ProviderProblem.QUOTA, refused.problem)
                assertEquals(before, sent, "nothing was sent")
            }
            else -> throw refused
        }
    }

    @Test fun cancellingStopsTheRequestAndLeavesTheProviderUsable(): Unit = open().run {
        ready("reader-a")
        stallNext()
        runBlocking {
            val request = async(Dispatchers.Default) { supported("reader-a") }
            kotlinx.coroutines.delay(300)
            assertFalse(request.isCompleted, "the stalled request is still running")
            withTimeout(10_000) {
                request.cancel()
                request.join()
            }
            assertTrue(request.isCancelled)
            supported("reader-a")
        }
    }

    @Test fun failuresCarryNoText(): Unit = open().run {
        ready("reader-a")
        val text = unsupported("reader-a").values.map { request -> failure { request() } }
            .joinToString(" ") { listOfNotNull(it.message, it.detail).joinToString(" ") }
        for (private in privateText()) assertFalse(private in text, "a failure repeats no text")
    }
}

/** What a speech provider for Listen passes (#104): audio for one segment, with its words placed or said to be unplaced. */
@ExperimentalModalities
abstract class SpeechContract : ModalityContract<SpeechProvider>() {
    interface Subject : ModalityContract.Subject<SpeechProvider> {
        /** A synthetic segment to read. */
        val text: String
    }

    abstract override fun subject(): Subject
    override val task = TaskCapability.SPEECH

    private fun SpeechProvider.voice() = voices.first()
    private fun ModalityContract.Subject<SpeechProvider>.text() = (this as Subject).text
    private fun ModalityContract.Subject<SpeechProvider>.request(reader: String, voice: String = provider.voice().id,
        language: String = provider.voice().languages.first(), text: String = text(), maxCost: Long? = null) =
        SpeechRequest(reader, "segment-1", text, voice, language, maxCost = maxCost)

    override suspend fun ModalityContract.Subject<SpeechProvider>.supported(reader: String, maxCost: Long?) =
        provider.speak(request(reader, maxCost = maxCost)).also { saw(it) }.usage

    override fun ModalityContract.Subject<SpeechProvider>.unsupported(reader: String): Map<String, suspend () -> Unit> = mapOf(
        "an unknown voice" to { provider.speak(request(reader, voice = "no-such-voice")) },
        "a language the voice doesn't speak" to { provider.speak(request(reader, language = "zz")) },
        "a segment too long to read at once" to { provider.speak(request(reader, text = text().repeat(1 + MAX_SEGMENT / text().length))) },
    )

    override fun ModalityContract.Subject<SpeechProvider>.privateText() = listOf(text())

    @Test fun everyVoiceIsNamedWithItsLanguages(): Unit = (open() as Subject).run {
        assertTrue(provider.voices.isNotEmpty(), "at least one voice")
        assertEquals(provider.voices.size, provider.voices.map { it.id }.toSet().size, "voice ids are unique")
        for (voice in provider.voices) assertTrue(voice.label.isNotBlank() && voice.languages.isNotEmpty(), voice.id)
    }

    @Test fun aSegmentComesBackAsAudioWithItsWordsPlaced(): Unit = (open() as Subject).run {
        connect("reader-a")
        val text = (this as Subject).text
        val result = runBlocking { provider.speak(request("reader-a")) }
        saw(result)
        assertTrue(result.audio.isNotEmpty(), "audio")
        assertTrue(result.mediaType in AUDIO, "${result.mediaType} is a standard audio type")
        // Without timings core estimates them; with them, each places one word of the text, in order.
        val timings = result.timings ?: return@run
        assertTrue(timings.isNotEmpty())
        timings.zipWithNext().forEach { (a, b) -> assertTrue(a.end <= b.start && a.atMillis <= b.atMillis, "words in order") }
        for (word in timings) {
            assertTrue(word.start in 0 until word.end && word.end <= text.length, "a word within the text")
            assertTrue(text.substring(word.start, word.end).isNotBlank() && word.durationMillis >= 0)
        }
    }

    companion object {
        /** The longest segment a provider must take in one request, in characters. */
        const val MAX_SEGMENT = 5000
        val AUDIO = setOf("audio/mpeg", "audio/ogg", "audio/opus", "audio/wav", "audio/aac", "audio/flac", "audio/webm")
    }
}

/** What a transcription provider for dictation passes: the reader's recording, chosen by them, comes back as text. */
@ExperimentalModalities
abstract class TranscriptionContract : ModalityContract<TranscriptionProvider>() {
    interface Subject : ModalityContract.Subject<TranscriptionProvider> {
        /** A synthetic recording in [mediaType], and the words it says. */
        val audio: ByteArray
        val mediaType: String
        val words: String
    }

    abstract override fun subject(): Subject
    override val task = TaskCapability.TRANSCRIPTION

    private val ModalityContract.Subject<TranscriptionProvider>.own get() = this as Subject
    private fun ModalityContract.Subject<TranscriptionProvider>.request(reader: String, mediaType: String = own.mediaType,
        maxCost: Long? = null) = TranscriptionRequest(reader, own.audio, mediaType, ReaderChoice(Modality.VOICE, "dictation"), maxCost = maxCost)

    override suspend fun ModalityContract.Subject<TranscriptionProvider>.supported(reader: String, maxCost: Long?) =
        provider.transcribe(request(reader, maxCost = maxCost)).also { saw(it.text) }.usage

    override fun ModalityContract.Subject<TranscriptionProvider>.unsupported(reader: String): Map<String, suspend () -> Unit> = mapOf(
        "an audio type it doesn't take" to { provider.transcribe(request(reader, mediaType = "audio/x-unknown")) },
    )

    override fun ModalityContract.Subject<TranscriptionProvider>.privateText() = listOf(own.words)

    @Test fun theReadersRecordingComesBackAsText(): Unit = (open() as Subject).run {
        connect("reader-a")
        assertTrue(mediaType in provider.mediaTypes, "the subject's recording is a type the provider takes")
        val result = runBlocking { provider.transcribe(request("reader-a")) }
        saw(result.text)
        assertEquals(words, result.text.trim())
    }

    @Test fun onlyTheReadersOwnChoiceOfVoiceSendsAudio(): Unit = (open() as Subject).run {
        assertFailsWith<IllegalArgumentException> { TranscriptionRequest("reader-a", audio, mediaType, ReaderChoice(Modality.IMAGE, "dictation")) }
        assertFailsWith<IllegalArgumentException> { ReaderChoice(Modality.TEXT, "dictation") }
    }
}

/**
 * What an image description provider for figures passes (#72): one image the reader chose, with only the context they
 * approved, comes back as a plain description that cites that context.
 */
@ExperimentalModalities
abstract class ImageDescriptionContract : ModalityContract<ImageDescriptionProvider>() {
    interface Subject : ModalityContract.Subject<ImageDescriptionProvider> {
        /** A synthetic figure in [mediaType] and its approved context: alt text, caption and nearby text. */
        val image: ByteArray
        val mediaType: String
        val context: List<String>
    }

    abstract override fun subject(): Subject
    override val task = TaskCapability.IMAGE_DESCRIPTION

    private val ModalityContract.Subject<ImageDescriptionProvider>.own get() = this as Subject
    private fun ModalityContract.Subject<ImageDescriptionProvider>.request(reader: String, image: ByteArray = own.image,
        mediaType: String = own.mediaType, maxCost: Long? = null) =
        ImageRequest(reader, image, mediaType, own.context, ReaderChoice(Modality.IMAGE, "figure"), maxCost = maxCost)

    override suspend fun ModalityContract.Subject<ImageDescriptionProvider>.supported(reader: String, maxCost: Long?) =
        provider.describe(request(reader, maxCost = maxCost)).also { saw(it.description) }.usage

    override fun ModalityContract.Subject<ImageDescriptionProvider>.unsupported(reader: String): Map<String, suspend () -> Unit> = mapOf(
        "an image type it doesn't take" to { provider.describe(request(reader, mediaType = "image/x-unknown")) },
        "an image over its size limit" to { provider.describe(request(reader, image = ByteArray(provider.maxImageBytes + 1))) },
    )

    override fun ModalityContract.Subject<ImageDescriptionProvider>.privateText() = own.context

    @Test fun aChosenFigureIsDescribedFromItsApprovedContext(): Unit = (open() as Subject).run {
        connect("reader-a")
        assertTrue(mediaType in provider.mediaTypes && image.size <= provider.maxImageBytes, "the subject's figure is one it takes")
        val result = runBlocking { provider.describe(request("reader-a")) }
        saw(result.description)
        assertTrue(result.description.isNotBlank())
        assertTrue(result.citations.isNotEmpty(), "it cites the approved context")
        for (citation in result.citations) assertTrue(citation.passage in context.indices && citation.label.isNotBlank(), "a real context entry")
    }

    @Test fun onlyTheReadersOwnChoiceOfImageSendsIt(): Unit = (open() as Subject).run {
        assertFailsWith<IllegalArgumentException> { ImageRequest("reader-a", image, mediaType, context, ReaderChoice(Modality.VOICE, "figure")) }
    }
}
