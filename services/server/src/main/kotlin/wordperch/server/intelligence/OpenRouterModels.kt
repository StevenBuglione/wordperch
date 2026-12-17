package wordperch.server.intelligence

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.study.AiModel
import java.math.BigDecimal
import java.math.RoundingMode
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Clock
import java.time.Duration

/**
 * OpenRouter's public model list (#241), for the chat's model selector: every model a reader's key could reach, with
 * what each is good for, how much it reads at once, whether it reasons, calls tools or reads images, and its price.
 *
 * The list is public and needs no key, so asking for it sends nothing about any reader or book. It is fetched at
 * most every [fresh] and kept when a later fetch fails; with no list at all the selector shows the reader's one route.
 */
internal class OpenRouterModels(
    private val fetch: () -> String? = { download(PUBLIC) },
    private val clock: Clock = Clock.systemUTC(),
    private val fresh: Duration = Duration.ofHours(6),
) {
    @Volatile private var cached: List<AiModel>? = null
    @Volatile private var fetchedAt = Long.MIN_VALUE / 2

    /** The models, free ones first and each part sorted by name, or null when OpenRouter has never answered. */
    @Synchronized
    fun all(): List<AiModel>? {
        val now = clock.millis()
        if (cached == null || now - fetchedAt > fresh.toMillis()) {
            fetchedAt = now
            runCatching { fetch()?.let(::parse) }.getOrNull()?.takeIf { it.isNotEmpty() }?.let { cached = it }
        }
        return cached
    }

    companion object {
        private val json = Json { ignoreUnknownKeys = true }
        private val MILLION = BigDecimal(1_000_000)
        private val LINK = Regex("""\[([^\]]+)]\([^)]*\)""")

        /** OpenRouter's public list. */
        val PUBLIC: URI = URI("https://openrouter.ai/api/v1/models")

        /**
         * Where the list is fetched: OpenRouter's own, or for tests only (#268) `WORDPERCH_OPENROUTER_MODELS_URL`, a
         * stand-in on https or on this machine, so a comparison of two servers never reaches the network.
         */
        fun address(env: Map<String, String>): URI {
            val set = env["WORDPERCH_OPENROUTER_MODELS_URL"]?.trim()?.takeIf(String::isNotEmpty) ?: return PUBLIC
            val uri = URI(set)
            require(uri.scheme == "https" || uri.scheme == "http" && uri.host in setOf("127.0.0.1", "localhost", "[::1]", "::1")) {
                "WORDPERCH_OPENROUTER_MODELS_URL must be https, or http on this machine."
            }
            return uri
        }

        fun download(address: URI): String? {
            val http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1)
                .connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build()
            val request = HttpRequest.newBuilder(address).timeout(Duration.ofSeconds(20))
                .header("Accept", "application/json").GET().build()
            val response = http.send(request, HttpResponse.BodyHandlers.ofString())
            return response.body().takeIf { response.statusCode() == 200 && it.length < 8_000_000 }
        }

        /** Text-answering models only: an image or audio generator can't write an answer. */
        fun parse(body: String): List<AiModel> {
            val data = json.parseToJsonElement(body).jsonObject["data"]?.jsonArray ?: return emptyList()
            return data.mapNotNull { (it as? JsonObject)?.let(::model) }
                .distinctBy { it.id }
                .sortedWith(compareBy<AiModel>({ !it.free }, { it.label.lowercase() }))
        }

        private fun JsonObject.string(key: String) = this[key]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
        private fun JsonObject.strings(key: String) = (this[key] as? JsonArray)?.mapNotNull { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }.orEmpty()

        private fun model(o: JsonObject): AiModel? {
            val id = o.string("id")?.takeIf { it.length in 3..200 && it.all { c -> c.isLetterOrDigit() || c in "/:._-" } } ?: return null
            val architecture = o["architecture"] as? JsonObject
            val outputs = architecture?.strings("output_modalities").orEmpty()
            if (outputs.isNotEmpty() && "text" !in outputs) return null
            val inputs = architecture?.strings("input_modalities").orEmpty()
            val parameters = o.strings("supported_parameters")
            val pricing = o["pricing"] as? JsonObject
            val input = pricing?.string("prompt")?.toBigDecimalOrNull()
            val output = pricing?.string("completion")?.toBigDecimalOrNull()
            val free = id.endsWith(":free")
            // A negative price is OpenRouter's "varies" router; it can't be shown as a price.
            val price = if (free || input == null || output == null || input.signum() < 0 || output.signum() < 0) null
                else "$" + perMillion(input) + " in · $" + perMillion(output) + " out per M"
            val name = (o.string("name") ?: id).removeSuffix("(free)").trim().take(80)
            return AiModel(
                id = id, label = name,
                description = o.string("description")?.let(::firstSentence),
                context = (o["context_length"]?.let { runCatching { it.jsonPrimitive.intOrNull }.getOrNull() })?.takeIf { it > 0 },
                reasoning = "reasoning" in parameters || "include_reasoning" in parameters,
                tools = "tools" in parameters,
                vision = "image" in inputs,
                free = free, price = price, section = if (free) "free" else "paid",
            )
        }

        private fun perMillion(perToken: BigDecimal): String {
            val m = perToken.multiply(MILLION)
            return (if (m < BigDecimal.ONE) m.setScale(3, RoundingMode.HALF_UP) else m.setScale(2, RoundingMode.HALF_UP))
                .stripTrailingZeros().let { if (it.scale() < 2 && it >= BigDecimal.ONE) it.setScale(2) else it }.toPlainString()
        }

        /** The description's first sentence, without Markdown links, cut to one line. */
        private fun firstSentence(text: String): String? {
            val plain = text.replace(LINK, "$1").replace("**", "").replace('\n', ' ').trim()
            if (plain.isEmpty()) return null
            val end = Regex("""(?<=[.!?])\s""").find(plain)?.range?.first ?: plain.length
            val sentence = plain.substring(0, end).trim()
            return if (sentence.length <= 140) sentence else sentence.take(139).trimEnd() + "…"
        }
    }
}
