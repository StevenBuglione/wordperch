package wordperch.plugin.testing.provider

import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.awaitCancellation
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Citation
import wordperch.plugin.api.StudyItem
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignIn
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.api.Usage

/**
 * A complete stand-in provider: the starting point for adding a real one (#71). It answers Explain, Ask, X-Ray, Word
 * and study sets from the first sentence of the passage, keeps each reader's sign-in in memory and accepts one code.
 * It declares its branding and two models, one of which runs only some tasks (#202); declared with
 * [ModelSource.ACCOUNT], it lists them only for a reader who is signed in, as an account's own list would.
 * Copy its shape, replace the in-memory parts with the provider's own client, and run [ProviderContract] against it.
 */
class FakeProvider(
    override val declaration: ProviderDeclaration = DECLARATION,
    private val code: String = GOOD_CODE,
) : IntelligenceProvider, ReaderAccounts {
    private val signedIn = ConcurrentHashMap.newKeySet<String>()
    private val revoked = ConcurrentHashMap.newKeySet<String>()
    private val stall = AtomicBoolean()
    private val unground = AtomicBoolean()
    private val interrupt = AtomicBoolean()
    /** True while the "model" can't write the declared formats, so every task is refused before it is sent. */
    @Volatile var limited = false
    /** Every task request that reached the fake's "model", by reader, for tests that check who ran what. */
    val ran: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())

    override val accounts: ReaderAccounts? get() = if (declaration.account.perReader) this else null

    fun stallNextRun() = stall.set(true)
    /** The next answer quotes text that isn't in the passage. */
    fun ungroundNextAnswer() = unground.set(true)
    /** The next request is taken and then lost before its answer, so its outcome is unknown. */
    fun interruptNextAnswer() = interrupt.set(true)
    /** Withdraws [reader]'s sign-in at the "provider": the next task finds it gone. */
    fun revoke(reader: String) { revoked += reader }

    override suspend fun status(reader: String) = if (reader in signedIn) AccountStatus.CONNECTED else AccountStatus.SIGNED_OUT

    override suspend fun beginSignIn(reader: String): SignIn = object : SignIn {
        private val used = AtomicBoolean()
        override val authorizeUrl = "https://provider.example/authorize"
        override val domain = "provider.example"

        override fun prepare(pasted: String): String {
            val trimmed = pasted.trim()
            if (trimmed.length !in 8..256 || trimmed.any { it.code !in 0x21..0x7e })
                throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT, "The code has ${trimmed.length} characters")
            return trimmed
        }

        override suspend fun submit(code: String): AccountStatus {
            if (!used.compareAndSet(false, true) || code != this@FakeProvider.code)
                throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider refused the code")
            signedIn += reader
            return AccountStatus.CONNECTED
        }

        override fun cancel() { used.set(true) }
    }

    override suspend fun models(reader: String): List<ModelInfo> {
        val discovery = declaration.models ?: return emptyList()
        if (discovery.source == ModelSource.ACCOUNT && reader !in signedIn) throw ProviderFailure(ProviderProblem.SIGNED_OUT)
        return if (discovery.source == ModelSource.ACCOUNT) MODELS else discovery.models
    }

    override suspend fun disconnect(reader: String): Disconnection {
        signedIn -= reader
        revoked -= reader
        return Disconnection.REMOVED
    }

    override suspend fun run(request: TaskRequest): TaskResult {
        // Everything that can be refused is refused before the "model" sees the request.
        if (declaration.tasks.none { it.task == request.task }) throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val model = MODELS.firstOrNull { it.id == (request.model ?: MODEL) } ?: throw ProviderFailure(ProviderProblem.UNSUPPORTED, "another model")
        if (model.tasks.isNotEmpty() && request.task !in model.tasks) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "not on this model")
        if (declaration.account.perReader && request.reader in revoked) {
            signedIn -= request.reader
            revoked -= request.reader
        }
        if (declaration.account.perReader && request.reader !in signedIn) throw ProviderFailure(ProviderProblem.SIGNED_OUT)
        if (limited) throw ProviderFailure(ProviderProblem.UNAVAILABLE, "the model can't write this format")
        if (stall.compareAndSet(true, false)) awaitCancellation()
        ran += request.reader
        val reference = "fake-${ran.size}"
        request.onReference(reference)
        if (interrupt.compareAndSet(true, false)) throw ProviderFailure(ProviderProblem.OUTCOME_UNKNOWN, "the reply was lost")
        val passage = request.passages.first()
        val evidence = if (unground.compareAndSet(true, false)) "words that are not there" else passage.substringBefore('.').take(80).trim()
        val usage = Usage(model = model.id, reference = reference, destinations = listOf(
            if (declaration.destination == Destination.LOCAL) LOCAL_HOST else HOST))
        val cited = listOf(Citation(0, "Where it happens"))
        val study = request.study
        return when {
            study != null -> TaskResult(Draft.StudySet(listOf(StudyItem(0, "Recap", "In plain words: $evidence.",
                if (study.mode == "quiz") "What happens first?" else "", evidence))), usage)
            request.task == "explain" ->
                TaskResult(Grounding.check(request, Draft.Explanation("In plain words: $evidence.", evidence)), usage)
            request.task == "ask" && request.question != null ->
                TaskResult(Draft.Answer(evidence, because = "In plain words: $evidence.", citations = cited), usage)
            request.task == "xray" && request.subject != null ->
                TaskResult(Draft.Entity(request.subject!!, description = "Named in: $evidence.", citations = cited), usage)
            request.task == "word" && request.word != null ->
                TaskResult(Draft.Definition("word", "The word ${request.word} as the sentence uses it."), usage)
            else -> throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        }
    }

    companion object {
        const val GOOD_CODE = "fake-code-123"
        const val REFUSED_CODE = "fake-code-456"
        const val PASSAGE = "Mara left the old iron key with Jory beside the river. Then she walked home."
        const val MODEL = "fake-1"
        /** Its models: the default, and a smaller one that only explains and defines words. */
        val MODELS = listOf(ModelInfo(MODEL, "Fake one"), ModelInfo("fake-mini", "Fake mini", tasks = listOf("explain", "word")))
        /** The host the fake says it reached, which [DECLARATION] declares. */
        const val HOST = "provider.example"
        /** Where a local fake says it ran: the address a household model is configured with. */
        const val LOCAL_HOST = "127.0.0.1"

        val DECLARATION = ProviderDeclaration(
            id = "fake",
            label = "Fake provider",
            execution = Execution.IN_PROCESS,
            destination = Destination.REMOTE,
            recipient = "example",
            payer = "none",
            account = AccountModel.READER_SIGN_IN,
            tasks = listOf("explain", "ask", "xray", "word", "recap", "quiz").map(::TaskCapability),
            disclosure = Disclosure(
                cost = "Free. A stand-in for tests.",
                dataHandling = "Keeps nothing. A stand-in for tests.",
                licensing = "Part of WordPerch's tests.",
                signIn = "A stand-in sign-in with one accepted code.",
            ),
            hosts = listOf(HOST),
            branding = Branding(monogram = "FK", site = HOST),
            models = ModelDiscovery(ModelSource.DECLARED, MODELS),
        )
    }
}
