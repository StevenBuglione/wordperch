package wordperch.connector

import wordperch.study.providers.Capability
import wordperch.study.providers.Distribution
import wordperch.study.providers.InferencePath
import wordperch.study.providers.Permission
import java.math.BigDecimal
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.*
import wordperch.intelligence.Qualification

/** Input from an independent route review. No production issuer is enabled. An endpoint name,
 * a provider logo, and the request's zdr flag cannot establish these account settings. */
internal class RouterReview(
    val slot: String, val revision: String, val model: String, val tag: String, val provider: String,
    val strictRetention: Boolean, val personalCreditsOnly: Boolean, val validUntil: Long,
    val connectedKeysExcluded: Boolean, val accountCreditUsd: BigDecimal?,
) {
    override fun toString() = "RouterReview(redacted)"
}

/** A provider name alone does not establish the actual upstream endpoint.
 * Keep independently reviewed routing evidence separate from the usage payload. */
internal class RouterUsage(
    val slot: String, val revision: String, val endpoint: String, val generation: JsonObject,
) {
    override fun toString() = "RouterUsage(redacted)"
}

internal sealed interface RouterCharge {
    data object Unsent : RouterCharge
    data object Unconfirmed : RouterCharge
    data class Verified(val usd: BigDecimal) : RouterCharge
}

internal class RouterReceipt(val provider: String, val model: String, val usd: BigDecimal, val text: String) {
    override fun toString() = "RouterReceipt(redacted)"
}

/** Synthetic contract for one approved OpenRouter Explain attempt. No public transport, arbitrary
 * text, keys from the server, retries, automatic provider choice, or fallback model. */
internal class RouterExplain private constructor(
    private val review: RouterReview, private val rates: Rates, private val end: Long,
) {
    private val used = AtomicBoolean()
    private val cancelled = AtomicBoolean()
    val passage get() = Qualification.fixtureText
    val model get() = review.model
    val endpoint get() = review.tag
    val recipient get() = "OpenRouter · ${review.provider}"
    val payer get() = "Personal OpenRouter credits"
    val estimatedCeilingUsd get() = rates.estimate
    override fun toString() = "RouterExplain(redacted)"
    @Volatile var charge: RouterCharge = RouterCharge.Unsent
        private set

    @Synchronized fun cancel() { cancelled.set(true) }

    // Linearize cancellation and the dispatch decision. Never hold the monitor
    // while waiting for the transport or reconciling the independent receipt.
    @Synchronized private fun dispatch() {
        if (cancelled.get()) throw ProviderFailure(Problem.STALE)
        charge = RouterCharge.Unconfirmed
    }

    private data class Rates(val input: BigDecimal, val output: BigDecimal) {
        val estimate get() = input * maxInput.toBigDecimal() + output * maxOutput.toBigDecimal()
        fun controls() = buildJsonObject {
            // Endpoint prices are per token. Routing limits are USD per million tokens.
            put("prompt", input.movePointRight(6))
            put("completion", output.movePointRight(6))
            put("request", 0)
        }
    }

    companion object {
        private const val maxInput = 512
        private const val maxOutput = 96
        private const val labLimitCents = 1L
        private val ceiling = BigDecimal.valueOf(labLimitCents, 2)
        private val exact = Regex("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*")

        private fun verifiedRates(review: RouterReview, data: JsonObject): Rates = checked(Problem.ROUTE) {
            require(review.strictRetention && review.personalCreditsOnly && review.connectedKeysExcluded)
            val model = review.model
            require(exact.matches(model) && !model.startsWith("openrouter/", true) &&
                !model.endsWith("latest", true) && data.string("id") == model)
            val architecture = data.getValue("architecture").jsonObject
            require(InferencePath.ROUTER.permits(Capability.explain, Permission.REVIEWED_KEY,
                Distribution.FIXTURE, architecture.modalities(), setOf(Capability.explain)))
            val tag = review.tag
            require(tag.matches(Regex("[a-z0-9][a-z0-9_-]*(/[a-z0-9][a-z0-9_-]*){0,2}")))
            Choice(model, review.provider)
            // A base slug can include other regional and service-tier endpoints. Reject ambiguity.
            val item = data.getValue("endpoints").jsonArray.map { it.jsonObject }.single {
                val name = it.string("tag")
                name == tag || name.startsWith("$tag/")
            }
            require(item.string("tag") == tag && item.string("provider_name") == review.provider &&
                item.string("model_id") == model && item["status"] == JsonPrimitive(0) && item.optional("service_tier") == null)
            require(item.number("context_length") >= (maxInput + maxOutput).toBigDecimal() &&
                item.number("max_completion_tokens") >= maxOutput.toBigDecimal())
            if (item["max_prompt_tokens"] != null && item["max_prompt_tokens"] != JsonNull)
                require(item.number("max_prompt_tokens") >= maxInput.toBigDecimal())
            require(JsonPrimitive("max_completion_tokens") in item.getValue("supported_parameters").jsonArray)
            val pricing = item.getValue("pricing").jsonObject
            fun price(field: String): BigDecimal {
                val value = pricing.string(field)
                require(value.matches(Regex("[0-9]{1,6}([.][0-9]{1,18})?")))
                return value.toBigDecimal().stripTrailingZeros()
            }
            // No additional billing dimensions have passed review for this recipe.
            require(pricing.keys.all { it in setOf("prompt", "completion") || price(it).signum() == 0 })
            require(price("request").signum() == 0)
            Rates(price("prompt"), price("completion")).also {
                require(it.input.signum() > 0 && it.output.signum() > 0)
                val credit = review.accountCreditUsd ?: throw ProviderFailure(Problem.LIMIT)
                if (it.estimate > ceiling || credit < it.estimate) throw ProviderFailure(Problem.LIMIT)
            }
        }

        fun prepare(
            vault: Vault, account: Account, review: RouterReview, router: OpenRouter,
            now: Long, endpoints: JsonObject,
        ): RouterExplain {
            val rates = verifiedRates(review, endpoints)
            val plan = RouterExplain(review, rates, minOf(now + 90, review.validUntil))
            plan.checkSession(vault, account, now)
            plan.checkBudget(router.balance(account))
            plan.checkSession(vault, account, now)
            return plan
        }
    }

    private fun checkSession(vault: Vault, account: Account, time: Long) = vault.exclusive {
        if (account.route != Route.OPENROUTER || account.slot != review.slot || cancelled.get() || time >= end)
            throw ProviderFailure(Problem.STALE)
        val record = vault.connection(account)
        val session = record?.usableSession
        if (record?.revision != review.revision || session?.limitCents != labLimitCents ||
            session.expires <= end) throw ProviderFailure(Problem.STALE)
    }

    private fun checkBudget(balance: OpenRouter.Balance) {
        if (balance.remaining < estimatedCeilingUsd || balance.expires <= end) throw ProviderFailure(Problem.LIMIT)
    }

    fun runOnce(
        vault: Vault, account: Account, router: OpenRouter, approved: Boolean, now: () -> Long,
        refresh: () -> Pair<RouterReview, JsonObject>, reconcile: (String) -> RouterUsage,
        exchange: (JsonObject) -> JsonObject,
    ): RouterReceipt {
        if (!used.compareAndSet(false, true) || !approved) throw ProviderFailure(Problem.STALE)
        checkSession(vault, account, now())
        val (fresh, endpoints) = checked(Problem.ROUTE) { refresh() }
        if (fresh.slot != review.slot || fresh.revision != review.revision || fresh.model != model ||
            fresh.tag != endpoint || fresh.provider != review.provider || fresh.validUntil < end ||
            verifiedRates(fresh, endpoints) != rates) throw ProviderFailure(Problem.STALE)
        checkBudget(router.balance(account))
        val packet = buildJsonObject {
            put("model", model)
            put("max_completion_tokens", maxOutput)
            put("stream", false)
            putJsonArray("messages") {
                addJsonObject { put("role", "system"); put("content", "Explain the fictional sentence in one short sentence. Use only the facts stated.") }
                addJsonObject { put("role", "user"); put("content", passage) }
            }
            putJsonObject("provider") {
                putJsonArray("only") { add(endpoint) }
                put("allow_fallbacks", false)
                put("require_parameters", true)
                put("data_collection", "deny")
                put("zdr", true)
                put("max_price", rates.controls())
            }
        }
        checkSession(vault, account, now())
        dispatch()
        val response = checked(Problem.NETWORK) { exchange(packet) }
        checkSession(vault, account, now())
        val receipt = checked(Problem.RESPONSE) {
            val generation = response.string("id")
            require(generation.matches(Regex("gen-[A-Za-z0-9_-]{1,128}")))
            require(response["error"] == null && response.string("provider") == review.provider &&
                response.string("model") == model)
            val result = response.getValue("choices").jsonArray.single().jsonObject
            val message = result.getValue("message").jsonObject
            require(result.string("finish_reason") == "stop" && message.string("role") == "assistant" &&
                message["tool_calls"] == null && message["function_call"] == null && message.optional("refusal") == null)
            val text = message.string("content")
            if (text != Qualification.fixtureAnswer) throw ProviderFailure(Problem.EVIDENCE)
            val usage = response.getValue("usage").jsonObject
            val input = usage.number("prompt_tokens").intValueExact()
            val output = usage.number("completion_tokens").intValueExact()
            require(input in 1..maxInput && output in 1..maxOutput && usage["is_byok"] == JsonPrimitive(false) &&
                usage.number("total_tokens").intValueExact() == input + output)
            val cost = usage.number("cost")
            val expected = rates.input * input.toBigDecimal() + rates.output * output.toBigDecimal()
            require(cost.compareTo(expected) == 0 && cost <= estimatedCeilingUsd)
            checkSession(vault, account, now())
            val evidence = checked(Problem.NETWORK) { reconcile(generation) }
            require(evidence.slot == review.slot && evidence.revision == review.revision && evidence.endpoint == endpoint)
            val report = evidence.generation.getValue("data").jsonObject
            require(report.string("id") == generation && report.string("provider_name") == review.provider &&
                report.string("model") == model && report.string("finish_reason") == "stop")
            require(report["cancelled"] == JsonPrimitive(false) && report["is_byok"] == JsonPrimitive(false) &&
                report["streamed"] == JsonPrimitive(false) && report.optional("router") == null &&
                report.optional("service_tier") == null)
            require(report.number("native_tokens_prompt").intValueExact() == input &&
                report.number("native_tokens_completion").intValueExact() == output &&
                report.number("total_cost").compareTo(cost) == 0)
            RouterReceipt(review.provider, model, cost, text)
        }
        checkSession(vault, account, now())
        return synchronized(this) {
            if (cancelled.get()) throw ProviderFailure(Problem.STALE)
            charge = RouterCharge.Verified(receipt.usd)
            receipt
        }
    }
}
