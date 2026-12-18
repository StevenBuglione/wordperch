package wordperch.connector

import kotlinx.serialization.json.*
import wordperch.study.providers.*

internal enum class Problem {
    CALLBACK, IDENTITY, STORAGE, SIGN_IN, REVOKE, PLAN, LIMIT, NETWORK, INCOMPATIBLE, ROUTE, STALE,
    ORDER, RESPONSE, MODEL, OUTPUT, EVIDENCE, EVENT,
}

/** No response, URL, exception chain or credential can become a diagnostic. */
internal class ProviderFailure(val problem: Problem) : Exception(problem.name)

internal inline fun <T> checked(problem: Problem, action: () -> T): T = try {
    action()
} catch (failure: ProviderFailure) {
    throw failure
} catch (_: Exception) {
    throw ProviderFailure(problem)
}

internal enum class Endpoint(val url: String, val contentType: String? = null, val authenticated: Boolean = false) {
    KEYS("$ISSUER/.well-known/jwks.json"),
    TOKEN("$ISSUER/api/accounts/oauth/token", "application/x-www-form-urlencoded"),
    REVOKE("$ISSUER/api/accounts/oauth/revoke", "application/x-www-form-urlencoded"),
    MODELS("$RESOURCE/models", authenticated = true),
    ROUTER_EXCHANGE("https://openrouter.ai/api/v1/auth/keys", "application/json"),
    ROUTER_KEY("https://openrouter.ai/api/v1/key", authenticated = true),
    ROUTER_MODELS("https://openrouter.ai/api/v1/models"),
}

internal class Call(val endpoint: Endpoint, val body: String? = null, val bearer: String? = null) {
    init {
        require((body != null) == (endpoint.contentType != null) && (bearer != null) == endpoint.authenticated)
        require((body?.length ?: 0) <= 65536)
        bearer?.opaque(16384)
    }
    override fun toString() = "Call($endpoint)"
}

internal fun interface Transport {
    fun send(call: Call): String
}

internal fun Transport.json(call: Call): JsonObject = checked(Problem.INCOMPATIBLE) {
    Json.parseToJsonElement(send(call)).jsonObject
}

internal fun JsonObject.string(key: String) = getValue(key).jsonPrimitive.also { require(it.isString) }.content
internal fun JsonObject.optional(key: String) = if (get(key) == null || get(key) == JsonNull) null else string(key)
internal fun JsonObject.number(key: String) = getValue(key).jsonPrimitive.also {
    require(!it.isString && it.content.length <= 32)
}.content.toBigDecimal().also { require(it.scale() in -10..18) }

/** Model metadata is an upper bound. Absent provider metadata never makes a route eligible. */
internal fun JsonObject.modalities(): Modalities {
    fun values(field: String) = this[field]?.jsonArray.orEmpty().mapNotNull {
        when (it.jsonPrimitive.contentOrNull) {
            "text" -> Modality.TEXT
            "image" -> Modality.IMAGE
            "audio" -> Modality.VOICE
            else -> null
        }
    }.toSet()
    return Modalities(values("input_modalities"), values("output_modalities"))
}

/** OpenAI's Sign in with ChatGPT catalog does not require input/output modality
 * arrays. Their Responses example documents this exact model for text. Never
 * widen an explicit restriction, another slug, or another provider's catalog.
 * https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference */
internal fun JsonObject.chatGptModel(): Choice? {
    if (optional("visibility") != "list") return null
    val slug = string("slug")
    val title = string("display_name")
    val advertised = modalities()
    if (slug != "gpt-6.1-sol" || !title.equals("GPT-6.1-Sol", ignoreCase = true))
        return Choice(slug, title, advertised)
    return Choice(slug, title, Modalities(
        if ("input_modalities" in this) advertised.input else textOnly.input,
        if ("output_modalities" in this) advertised.output else textOnly.output,
    ))
}

internal class Choice(val slug: String, val title: String, val advertised: Modalities = Modalities()) {
    init {
        require(slug.length in 1..160 && slug.matches(Regex("[a-zA-Z0-9_./:-]+")))
        require(title.isNotBlank() && title.length <= 140 && title.none {
            it.isISOControl() || it.category == CharCategory.FORMAT || it.category == CharCategory.LINE_SEPARATOR
        })
    }
}

internal fun Route.permits(endpoint: Endpoint): Boolean = when (this) {
    Route.CHATGPT -> endpoint in setOf(Endpoint.TOKEN, Endpoint.KEYS, Endpoint.MODELS, Endpoint.REVOKE)
    Route.OPENROUTER -> endpoint == Endpoint.ROUTER_EXCHANGE || endpoint == Endpoint.ROUTER_KEY
}
