package wordperch.server.providers

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import kotlinx.coroutines.Dispatchers
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.PassagePlan
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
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
import wordperch.server.library.ReaderFailure
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot

/**
 * A reader's own OpenAI API key, used in the server process for tool-free tasks (#170). The key lives in that reader's
 * vault slot and is opened only for that reader's request. There is no household key, retry, rerouting or fallback to
 * another account or provider. Off until its inference path qualifies; see
 * `docs/v2.0/intelligence/providers.md#chatgpt-and-codex-on-the-household-server`.
 *
 * "Signing in" is linking a key: the reader opens OpenAI's own key page and pastes a key, which is checked with a
 * request that generates nothing before it is stored. No key, response body or passage ever reaches an error.
 */
internal class OpenAiKeyProvider(
    private val vault: CredentialVault,
    /** The qualified model. A request naming any other model is refused. */
    private val model: String,
    private val base: URI = URI("https://api.openai.com"),
    private val client: HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(15))
        .followRedirects(HttpClient.Redirect.NEVER).build(),
) : IntelligenceProvider, ReaderAccounts {
    init {
        require(MODEL.matches(model)) { "model id" }
        require(base.scheme == "https" || (base.scheme == "http" && base.host in setOf("127.0.0.1", "localhost"))) { "https only" }
    }

    override val declaration = DECLARATION
    override val accounts: ReaderAccounts get() = this

    /** The one model the owner configured for this route (#202). */
    override suspend fun models(reader: String) = listOf(ModelInfo(model, model.take(60)))
    override fun toString() = "OpenAiKeyProvider"

    private val host get() = base.host

    override suspend fun status(reader: String): AccountStatus = withContext(Dispatchers.IO) {
        if (vault.state(reader, VaultSlot.OPENAI) == "linked") AccountStatus.CONNECTED else AccountStatus.SIGNED_OUT
    }

    override suspend fun beginSignIn(reader: String): SignIn = object : SignIn {
        override val authorizeUrl = KEY_PAGE
        override val domain = "platform.openai.com"
        override fun toString() = "SignIn(redacted)"

        override fun prepare(pasted: String): String {
            val key = pasted.removePrefix(PASTE_START).removeSuffix(PASTE_END).trim().removePrefix(PASTE_START).removeSuffix(PASTE_END).trim()
            if (!KEY.matches(key)) throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT, describe(key))
            return key
        }

        // Checked against OpenAI with a request that generates nothing, then sealed in the reader's vault.
        override suspend fun submit(code: String): AccountStatus {
            val reply = try {
                send(HttpRequest.newBuilder(base.resolve("/v1/models")).GET().header("Authorization", "Bearer $code")
                    .timeout(Duration.ofSeconds(20)).build())
            } catch (failure: ProviderFailure) {
                throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, failure.detail)
            }
            if (reply.statusCode() != 200) throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "OpenAI refused the key (HTTP ${reply.statusCode()})")
            withContext(Dispatchers.IO) {
                try { vault.link(reader, VaultSlot.OPENAI, code) } catch (refused: ReaderFailure) {
                    throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, refused.reason)
                }
            }
            return AccountStatus.CONNECTED
        }

        override fun cancel() {}
    }

    /** Removes the key from the vault. Revoking it is the reader's step on OpenAI's key page. */
    override suspend fun disconnect(reader: String): Disconnection = withContext(Dispatchers.IO) {
        vault.removeSlot(reader, VaultSlot.OPENAI)
        Disconnection.REMOVED
    }

    override suspend fun run(request: TaskRequest): TaskResult {
        if (request.task != "explain" || request.study != null || request.passages.size != 1 || (request.model != null && request.model != model))
            throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val passage = request.passages.single()
        val key = withContext(Dispatchers.IO) {
            try { vault.use(request.reader, VaultSlot.OPENAI) { it.reveal() } } catch (missing: ReaderFailure) {
                throw ProviderFailure(ProviderProblem.SIGNED_OUT, missing.reason)
            }
        }
        val body = buildJsonObject {
            put("model", model)
            put("store", false)
            put("instructions", PassagePlan.instructions)
            put("input", passage)
            putJsonArray("tools") {}
            put("max_output_tokens", MAX_OUTPUT)
            putJsonObject("text") {
                putJsonObject("format") {
                    put("type", "json_schema")
                    put("name", "explanation")
                    put("strict", true)
                    put("schema", SCHEMA)
                }
            }
        }.toString()
        val reply = send(HttpRequest.newBuilder(base.resolve("/v1/responses"))
            .POST(HttpRequest.BodyPublishers.ofString(body))
            .header("Authorization", "Bearer $key").header("Content-Type", "application/json")
            .timeout(Duration.ofSeconds(90)).build())
        if (reply.statusCode() != 200) throw withContext(Dispatchers.IO) { refusal(request.reader, reply) }
        val json = runCatching { Json.parseToJsonElement(reply.body()).jsonObject }.getOrNull()
            ?: throw ProviderFailure(ProviderProblem.FAILED, "OpenAI's response was not JSON")
        val status = json["status"]?.jsonPrimitive?.contentOrNull
        if (status != "completed") throw ProviderFailure(ProviderProblem.FAILED, "the response ended as ${safe(status)}")
        val texts = json["output"]?.let { runCatching { it.jsonArray }.getOrNull() }.orEmpty().flatMap { item ->
            val o = item as? JsonObject ?: return@flatMap emptyList()
            when (o["type"]?.jsonPrimitive?.contentOrNull) {
                "message" -> o["content"]?.let { runCatching { it.jsonArray }.getOrNull() }.orEmpty().mapNotNull { part ->
                    val p = part as? JsonObject ?: return@mapNotNull null
                    when (p["type"]?.jsonPrimitive?.contentOrNull) {
                        "output_text" -> p["text"]?.jsonPrimitive?.contentOrNull
                        else -> throw ProviderFailure(ProviderProblem.FAILED, "the answer held a refusal or other content")
                    }
                }
                "reasoning" -> emptyList()
                // No tools were offered, so any other item means the request did not run as declared.
                else -> throw ProviderFailure(ProviderProblem.FAILED, "the response held an unexpected item")
            }
        }
        val answer = texts.singleOrNull()?.let { PassagePlan.answer(it, passage) }
            ?: throw ProviderFailure(ProviderProblem.FAILED, "the answer was not grounded in the passage")
        val usage = json["usage"] as? JsonObject
        return TaskResult(Draft.Explanation(answer.meaning, answer.evidence), Usage(
            model = json["model"]?.jsonPrimitive?.contentOrNull?.takeIf(MODEL::matches),
            inputUnits = usage?.get("input_tokens")?.jsonPrimitive?.longOrNull,
            outputUnits = usage?.get("output_tokens")?.jsonPrimitive?.longOrNull,
            // OpenAI's response reports no price, so the receipt leaves cost unknown rather than estimating it.
            reference = json["id"]?.jsonPrimitive?.contentOrNull?.takeIf(REFERENCE::matches),
            destinations = listOf(host),
        ))
    }

    /** One exchange. Cancelling the caller cancels the exchange, which closes the connection. Never retried. */
    private suspend fun send(request: HttpRequest): HttpResponse<String> = try {
        val exchange = client.sendAsync(request, HttpResponse.BodyHandlers.ofString())
        // cancel(true) is what makes the client abort the exchange and close the connection; await() alone uses false.
        suspendCancellableCoroutine { waiting ->
            waiting.invokeOnCancellation { exchange.cancel(true) }
            exchange.whenComplete { reply, failure ->
                if (failure == null) waiting.resume(reply)
                else waiting.resumeWithException((failure as? java.util.concurrent.CompletionException)?.cause ?: failure)
            }
        }
    } catch (failure: java.io.IOException) {
        throw ProviderFailure(ProviderProblem.UNAVAILABLE, "OpenAI could not be reached (${failure.javaClass.simpleName})")
    }

    /**
     * What a refused request means. Only OpenAI's error code, checked against a short pattern, is kept: its message
     * can repeat part of the key.
     */
    private fun refusal(reader: String, reply: HttpResponse<String>): ProviderFailure {
        val code = runCatching {
            Json.parseToJsonElement(reply.body()).jsonObject["error"]?.jsonObject?.get("code")?.jsonPrimitive?.contentOrNull
        }.getOrNull()?.takeIf(CODE::matches)
        val detail = "HTTP ${reply.statusCode()}" + (code?.let { " $it" } ?: "")
        return when {
            reply.statusCode() == 401 -> {
                runCatching { vault.needsRelink(reader, VaultSlot.OPENAI) }
                ProviderFailure(ProviderProblem.SIGNED_OUT, detail)
            }
            reply.statusCode() == 429 && code == "insufficient_quota" -> ProviderFailure(ProviderProblem.ACCOUNT, detail)
            reply.statusCode() == 403 || reply.statusCode() == 404 -> ProviderFailure(ProviderProblem.ACCOUNT, detail)
            reply.statusCode() == 429 || reply.statusCode() >= 500 -> ProviderFailure(ProviderProblem.UNAVAILABLE, detail)
            else -> ProviderFailure(ProviderProblem.FAILED, detail)
        }
    }

    private fun safe(text: String?) = text?.takeIf(CODE::matches) ?: "unknown"

    /** Says what is wrong with a pasted key without repeating it. */
    private fun describe(key: String) = when {
        key.isEmpty() -> "nothing was pasted"
        key.any { it == '\n' || it == '\r' } -> "the paste had more than one line"
        key.any(Char::isWhitespace) -> "the paste had spaces"
        !key.startsWith("sk-") -> "an OpenAI API key starts with sk-"
        else -> "the key's length or characters are not an OpenAI API key's (${key.length} characters)"
    }

    companion object {
        const val KEY_PAGE = "https://platform.openai.com/api-keys"
        private const val MAX_OUTPUT = 2000
        private const val PASTE_START = "\u001b[200~"
        private const val PASTE_END = "\u001b[201~"
        private val KEY = Regex("sk-[A-Za-z0-9_-]{20,400}")
        private val MODEL = Regex("[A-Za-z0-9][A-Za-z0-9._:-]{0,99}")
        private val CODE = Regex("[a-z][a-z0-9_]{0,39}")
        private val REFERENCE = Regex("[A-Za-z0-9_-]{1,120}")

        private val SCHEMA = buildJsonObject {
            put("type", "object")
            putJsonObject("properties") {
                putJsonObject("meaning") { put("type", "string") }
                putJsonObject("evidence") { put("type", "string") }
            }
            putJsonArray("required") { add("meaning"); add("evidence") }
            put("additionalProperties", false)
        }

        val DECLARATION = ProviderDeclaration(
            id = "openai",
            label = "OpenAI API",
            execution = Execution.IN_PROCESS,
            destination = Destination.REMOTE,
            recipient = "openai",
            payer = "personal-credits",
            account = AccountModel.READER_KEY,
            tasks = listOf(TaskCapability("explain")),
            disclosure = Disclosure(
                cost = "Billed to your own OpenAI API account at OpenAI's prices. WordPerch and your household pay nothing.",
                dataHandling = "The passage goes to OpenAI's API with storage off. Your API organization's data settings apply.",
                licensing = "OpenAI's API terms and usage policies apply to your account.",
                signIn = "Create a key on OpenAI's own page and paste it here. It's kept only in your vault on this server.",
            ),
            // The one host it reaches: its default address's (#71).
            hosts = listOf("api.openai.com"),
            // Readers manage their keys on OpenAI's platform site, beside the API host (#202).
            branding = Branding(monogram = "OA", site = "platform.openai.com"),
            models = ModelDiscovery(ModelSource.CONFIGURED),
        )
    }
}
