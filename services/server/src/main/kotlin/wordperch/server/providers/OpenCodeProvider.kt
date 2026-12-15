package wordperch.server.providers

import java.math.BigDecimal
import java.time.Instant
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import wordperch.intelligence.opencode.OpenCodeContainers
import wordperch.intelligence.opencode.OpenCodeFailure
import wordperch.intelligence.opencode.OpenCodeOutcome
import wordperch.intelligence.opencode.OpenCodeProblem
import wordperch.intelligence.opencode.OpenCodeRelay
import wordperch.intelligence.opencode.OpenCodeRelease
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Execution
import wordperch.plugin.api.HarnessRecipe
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.LaunchMode
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignInMethod
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.api.Usage

/**
 * A reader's OpenRouter route (#207, #241): their own free model, or the zero-retention one when they turned Free models
 * only off; or, for one chat answer, the model they picked in the chat's model menu, as [model].
 */
internal typealias ReaderRoute = (reader: String, model: String?) -> OpenRouterProvider

/**
 * Readers' OpenRouter keys, run only through OpenCode (#157): the owner's one standard harness for API keys. Every
 * tool-free task (Explain, Ask, Word, X-Ray, quiz, recap) runs as one OpenCode session in the agent sandbox.
 *
 * [router] holds the reader's key and does everything but send: before anything leaves the server it checks the key,
 * the account's privacy filter, the one named endpoint and its price (only a free endpoint passes, #172), and builds the
 * one completion request. OpenCode then writes that request itself, through the key relay, which replaces the routing,
 * the schema and the length with the server's and adds the key (#162). Afterwards the relay's log must show exactly
 * one completion, and OpenRouter's own record of it must match what the relay saw (#159), before the draft is checked
 * against the passages. [router]'s own in-process route is never used for a reader.
 */
internal class OpenCodeProvider(
    private val router: OpenRouterProvider,
    private val containers: () -> OpenCodeContainers,
    private val runs: AgentRuns? = null,
    private val seconds: Long = 180,
    /**
     * The route for [TaskRequest.reader]: their own free model, or the zero-retention one when they turned Free models
     * only off (#207). [router] holds every reader's key either way.
     */
    private val forReader: ReaderRoute = { _, _ -> router },
) : IntelligenceProvider {
    override val declaration = DECLARATION
    override val accounts: ReaderAccounts get() = router

    override suspend fun usage(reader: String, reference: String): Usage? = router.usage(reader, reference)

    /** The one model this reader's route pins for the session (#160, #202). */
    override suspend fun models(reader: String) = forReader(reader, null).models(reader)

    override suspend fun run(request: TaskRequest): TaskResult {
        // Every check before sending; a failure here means nothing was sent.
        val prepared = forReader(request.reader, request.model).prepare(request)
        if (prepared.freeOnly && prepared.ceiling.signum() != 0) throw ProviderFailure(ProviderProblem.UNAVAILABLE, "only free models run here")
        val harness = try { containers() } catch (failure: OpenCodeFailure) {
            throw ProviderFailure(ProviderProblem.UNAVAILABLE, failure.detail)
        }
        val started = Instant.now()
        val stopped = AtomicBoolean()
        val outcome = try {
            coroutineScope {
                val running = async(Dispatchers.IO) {
                    harness.run(prepared.key, prepared.model, prepared.pinned, prepared.prompt, seconds) { stopped.get() }
                }
                try { running.await() } catch (cancelled: CancellationException) {
                    // OpenCode's containers stop within a moment; the relay's connection to OpenRouter closes with them.
                    stopped.set(true)
                    throw cancelled
                }
            }
        } catch (cancelled: CancellationException) {
            runs?.ended(PROGRAM, prepared.task.name, started, "stopped")
            throw cancelled
        } catch (failure: OpenCodeFailure) {
            // A cancelled task's containers end with their own failure; the caller sees the cancellation.
            if (!currentCoroutineContext().isActive || failure.problem == OpenCodeProblem.CANCELLED) {
                runs?.ended(PROGRAM, prepared.task.name, started, "stopped")
                currentCoroutineContext().ensureActive()
            } else runs?.ended(PROGRAM, prepared.task.name, started, "failed", failure.detail)
            throw failed(failure)
        }
        val receipt = receipt(outcome)
        request.onReference(receipt.id)
        val result = try {
            prepared.settle(receipt.id, receipt.input, receipt.output, receipt.cost, outcome.text)
        } catch (failure: ProviderFailure) {
            runs?.ended(PROGRAM, prepared.task.name, started, "failed", failure.message)
            throw failure
        }
        runs?.ended(PROGRAM, prepared.task.name, started, "completed")
        return result
    }

    private class Receipt(val id: String, val input: Long, val output: Long, val cost: BigDecimal)

    /**
     * The one completion the relay forwarded, as it saw it. A refused request, a second completion or a missing usage
     * means the outcome can't be confirmed.
     */
    private fun receipt(outcome: OpenCodeOutcome): Receipt {
        fun unknown(why: String): Nothing = throw ProviderFailure(ProviderProblem.OUTCOME_UNKNOWN, why)
        // OpenRouter's rate limit refused every completion: nothing ran, so nothing was charged.
        if (outcome.completions.isNotEmpty() && outcome.completions.all { it.status == 429L })
            throw ProviderFailure(ProviderProblem.QUOTA, "OpenRouter is rate limiting the model")
        // A refused completion never reached OpenRouter; other refusals (a CONNECT, a catalogue) sent nothing at all.
        if (outcome.relay.any { it.decision == "deny" && it.path in OpenCodeRelay.COMPLETIONS })
            throw ProviderFailure(ProviderProblem.FAILED, "the key relay refused a completion from OpenCode")
        val completion = outcome.completions.singleOrNull() ?: unknown("OpenCode sent ${outcome.completions.size} completions, not one")
        val id = completion.generation?.takeIf { GENERATION.matches(it) } ?: unknown("the completion has no generation id")
        if (completion.status != 200L || completion.outcome != "complete") unknown("$id: the completion didn't finish")
        val usage = completion.usage ?: unknown("$id: no usage")
        val input = usage["prompt_tokens"]?.let(::count) ?: unknown("$id: no prompt tokens")
        val output = usage["completion_tokens"]?.let(::count) ?: unknown("$id: no completion tokens")
        val cost = usage["cost"]?.let(::decimal) ?: unknown("$id: no cost")
        return Receipt(id, input, output, cost)
    }

    private fun failed(failure: OpenCodeFailure) = when (failure.problem) {
        OpenCodeProblem.SANDBOX, OpenCodeProblem.RELAY -> ProviderFailure(ProviderProblem.UNAVAILABLE, failure.detail)
        OpenCodeProblem.TIMEOUT -> ProviderFailure(ProviderProblem.OUTCOME_UNKNOWN, failure.detail)
        // Every completion OpenRouter saw it refused for its rate limit; any other completion could have run.
        OpenCodeProblem.BUSY -> ProviderFailure(if (failure.relay.filter { it.completion }.all { it.status == 429L })
            ProviderProblem.QUOTA else ProviderProblem.OUTCOME_UNKNOWN, failure.detail)
        // Something may have been sent before the stop: only OpenRouter's record can say.
        OpenCodeProblem.MODEL, OpenCodeProblem.TOOL, OpenCodeProblem.FAILED, OpenCodeProblem.CANCELLED ->
            ProviderFailure(ProviderProblem.OUTCOME_UNKNOWN, failure.detail)
    }

    companion object {
        /** The recipe's program: its image, its update record and its runs. */
        const val PROGRAM = OpenCodeContainers.PROGRAM
        private val GENERATION = Regex("gen-[A-Za-z0-9_-]{1,128}")
        private val NUMBER = Regex("[0-9]{1,9}([.][0-9]{1,18})?([eE][-+]?[0-9]{1,2})?")

        private fun decimal(value: JsonElement): BigDecimal? {
            val primitive = value as? JsonPrimitive ?: return null
            if (primitive == JsonNull || !NUMBER.matches(primitive.content)) return null
            return primitive.content.toBigDecimal()
        }

        private fun count(value: JsonElement): Long? =
            decimal(value)?.stripTrailingZeros()?.takeIf { it.scale() <= 0 && it < Long.MAX_VALUE.toBigDecimal() }?.toLong()

        /** Readers' OpenRouter keys: the id, account and consent stay OpenRouter's; OpenCode is the harness. */
        val DECLARATION = ProviderDeclaration(
            id = OpenCodeContainers.PROVIDER,
            // Settings shows "OpenRouter through OpenCode" from the branding (#202, #207).
            label = "OpenRouter",
            execution = Execution.HARNESS,
            destination = Destination.REMOTE,
            recipient = "openrouter",
            payer = "personal-credits",
            account = AccountModel.READER_KEY,
            tasks = OpenRouterProvider.DECLARATION.tasks.map { TaskCapability(it.task, prose = it.prose) },
            disclosure = Disclosure(
                cost = "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. " +
                    "Turned off, a zero-retention endpoint answers from your own credits, within the limits you set. " +
                    "A key without a credit limit is refused.",
                dataHandling = "The passages go through OpenCode to OpenRouter and the one endpoint WordPerch names. " +
                    "Your key stays in your vault on this server and never enters OpenCode.",
                licensing = "OpenRouter's terms and the model provider's terms apply to your account and its use. " +
                    "OpenCode runs unmodified.",
                signIn = "Create a key with a credit limit on OpenRouter and paste it here. Removing it here doesn't " +
                    "disable it on OpenRouter: do that on OpenRouter's keys page.",
            ),
            // RecipeImages builds the image once the verified archive is unpacked (OpenCodeImage.layout).
            recipe = HarnessRecipe(
                program = PROGRAM,
                version = OpenCodeRelease.VERSION,
                source = OpenCodeRelease.SOURCE,
                sha256 = OpenCodeRelease.SHA256,
                launch = LaunchMode.ACP,
                egress = OpenCodeContainers.EGRESS.hosts,
                signIn = SignInMethod.PASTE_CODE,
                memoryMiB = 1024,
            ),
            // The account and its site stay OpenRouter's; OpenCode only carries the requests (#157).
            branding = Branding(monogram = "OR", site = "openrouter.ai", via = "OpenCode"),
            // One model per session, the one this reader's route names (#160): OpenCode is shown no other.
            models = ModelDiscovery(ModelSource.CONFIGURED),
        )
    }
}
