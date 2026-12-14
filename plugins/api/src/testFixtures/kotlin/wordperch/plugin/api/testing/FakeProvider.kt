package wordperch.plugin.api.testing

import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.awaitCancellation
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Citation
import wordperch.plugin.api.StudyItem
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.IntelligenceProvider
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
 * Copy its shape, replace the in-memory parts with the provider's own client, and run [ProviderContract] against it.
 */
class FakeProvider(
    override val declaration: ProviderDeclaration = DECLARATION,
    private val code: String = GOOD_CODE,
) : IntelligenceProvider, ReaderAccounts {
    private val signedIn = ConcurrentHashMap.newKeySet<String>()
    private val stall = AtomicBoolean()
    /** Every task request the fake ran, by reader, for tests that check who ran what. */
    val ran = mutableListOf<String>()

    override val accounts: ReaderAccounts? get() = if (declaration.account.perReader) this else null

    fun stallNextRun() = stall.set(true)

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

    override suspend fun disconnect(reader: String): Disconnection {
        signedIn -= reader
        return Disconnection.REMOVED
    }

    override suspend fun run(request: TaskRequest): TaskResult {
        if (declaration.tasks.none { it.task == request.task }) throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        if (declaration.account.perReader && request.reader !in signedIn) throw ProviderFailure(ProviderProblem.SIGNED_OUT)
        if (stall.compareAndSet(true, false)) awaitCancellation()
        ran += request.reader
        val passage = request.passages.first()
        val evidence = passage.substringBefore('.').take(80).trim()
        val usage = Usage(model = "fake-1")
        val cited = listOf(Citation(0, "Where it happens"))
        val study = request.study
        return when {
            study != null -> TaskResult(Draft.StudySet(listOf(StudyItem(0, "Recap", "In plain words: $evidence.",
                if (study.mode == "quiz") "What happens first?" else "", evidence))), usage)
            request.task == "explain" -> TaskResult(Draft.Explanation("In plain words: $evidence.", evidence), usage)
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
        )
    }
}
