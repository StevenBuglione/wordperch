package wordperch.connector

import java.io.InputStream
import java.math.BigDecimal
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption
import java.nio.file.attribute.PosixFilePermissions
import java.time.Duration
import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.*
import wordperch.intelligence.PlanTrial
import wordperch.intelligence.Qualification

/** The only route this developer lab can reach: one free catalog variant at one upstream.
 * Free endpoints may log prompts or train on them, so the only text it can send is the
 * compiled-in fictional fixture. There is no argument, file or server that supplies text. */
internal object FreeRoute {
    const val model = "meta/muse-ember-1.1:free"
    const val upstream = "meta"
    const val provider = "Meta"
    const val limitCents = 1L
    const val maxOutput = 1024
    const val keyLabel = "WordPerch free lab"
    const val instruction = "Explain the fictional sentence in one short sentence. Use only the facts stated."
    private val ceiling = BigDecimal.valueOf(limitCents, 2)

    /** [dated] is the catalog's canonical slug with the variant, as generation records report it. */
    class Endpoint(val name: String, val context: Long, val dated: String) {
        override fun toString() = "FreeEndpoint($upstream)"
    }

    class KeyReadback(
        val limit: BigDecimal, val remaining: BigDecimal, val usage: BigDecimal,
        val freeTier: Boolean?, val freeDailyRemaining: Long?, val expires: String?,
    ) {
        override fun toString() = "KeyReadback(redacted)"
    }

    class Receipt(
        val generation: String, val model: String, val provider: String, val promptTokens: Int,
        val completionTokens: Int, val reasoningTokens: Int?, val finish: String, val cost: BigDecimal,
        val text: String,
    ) {
        override fun toString() = "FreeReceipt(redacted)"
    }

    /** Only this exact slug. No other free model, paid sibling, router alias or fallback list. */
    fun requireModel(slug: String) {
        if (slug != model) throw ProviderFailure(Problem.MODEL)
    }

    /** A synthetic sentence is the only accepted input. */
    fun requireSynthetic(text: String) {
        if (text != Qualification.fixtureText) throw ProviderFailure(Problem.EVIDENCE)
    }

    private fun zero(value: JsonElement): Boolean {
        val primitive = value as? JsonPrimitive ?: return false
        val content = primitive.content
        if (content.length > 32 || !content.matches(Regex("[0-9]{1,6}([.][0-9]{1,18})?"))) return false
        return content.toBigDecimal().signum() == 0
    }

    /** Every billed dimension at zero, in the catalog and on the approved endpoint. */
    private fun free(pricing: JsonObject, ignore: Set<String> = emptySet()): Boolean =
        "prompt" in pricing && "completion" in pricing &&
            pricing.filterKeys { it !in ignore }.values.all(::zero)

    /** Recheck before every live run. Refuse if the variant is no longer zero-priced, or if the
     * upstream tag could match a second endpoint, a service tier or another provider. */
    fun verify(catalog: JsonObject, endpoints: JsonObject): Endpoint = checked(Problem.ROUTE) {
        val entry = catalog.getValue("data").jsonArray.map { it.jsonObject }.single { it.string("id") == model }
        val canonical = entry.string("canonical_slug")
        require(canonical.matches(Regex("meta/muse-ember-1[.]1-[0-9]{8}")))
        require(free(entry.getValue("pricing").jsonObject))
        require(JsonPrimitive("text") in entry.getValue("architecture").jsonObject.getValue("output_modalities").jsonArray)
        val data = endpoints.getValue("data").jsonObject
        require(data.string("id") == model)
        val matches = data.getValue("endpoints").jsonArray.map { it.jsonObject }.filter {
            val tag = it.string("tag")
            tag == upstream || tag.startsWith("$upstream/")
        }
        val item = matches.single()
        require(item.string("tag") == upstream && item.string("provider_name") == provider &&
            item.string("model_id") == model && item["status"] == JsonPrimitive(0) &&
            item.optional("service_tier") == null)
        require(free(item.getValue("pricing").jsonObject, ignore = setOf("discount")))
        val supported = item.getValue("supported_parameters").jsonArray
        require(listOf("max_tokens", "reasoning").all { JsonPrimitive(it) in supported })
        val context = item.number("context_length").longValueExact()
        require(context >= 4096 && item.number("max_completion_tokens").longValueExact() >= maxOutput)
        Endpoint(item.string("name").take(120), context, "$canonical:free")
    }

    /** OpenRouter's own filter of the catalog by this account's privacy settings and guardrails.
     * Absence means the account forbids the route; the lab never works around it. */
    fun permitted(userModels: JsonObject): Boolean = checked(Problem.INCOMPATIBLE) {
        userModels.getValue("data").jsonArray.any { it.jsonObject.string("id") == model }
    }

    /** The key must be a personal, non-resetting USD 0.01 key, so a paid request cannot spend more. */
    fun readback(body: JsonObject, now: Long): KeyReadback = checked(Problem.LIMIT) {
        val data = body.getValue("data").jsonObject
        require(data["is_management_key"] == JsonPrimitive(false))
        require(data["is_provisioning_key"] == JsonPrimitive(false))
        require(data["organization_id"] == JsonNull && data["limit_reset"] == JsonNull)
        require(data["include_byok_in_limit"] == null || data["include_byok_in_limit"] is JsonPrimitive)
        val limit = data.number("limit")
        require(limit.compareTo(ceiling) == 0)
        val remaining = data.number("limit_remaining")
        require(remaining > BigDecimal.ZERO && remaining <= limit)
        val expires = data.optional("expires_at")
        if (expires != null) require(Instant.parse(expires).epochSecond > now + 60)
        val daily = data["free_model_daily_requests"]?.takeUnless { it == JsonNull }?.jsonObject
        KeyReadback(
            limit, remaining, data.number("usage"),
            (data["is_free_tier"] as? JsonPrimitive)?.booleanOrNull,
            daily?.number("remaining")?.longValueExact(), expires,
        )
    }

    /** One request body. No `models` list, router alias or transforms. Routing controls keep it
     * on the approved upstream. max_price zero is a second price guard next to the key ceiling. */
    fun packet(stream: Boolean): JsonObject = buildJsonObject {
        requireModel(model)
        requireSynthetic(Qualification.fixtureText)
        put("model", model)
        put("max_tokens", maxOutput)
        put("stream", stream)
        putJsonObject("reasoning") { put("effort", "minimal"); put("exclude", true) }
        putJsonArray("messages") {
            addJsonObject { put("role", "system"); put("content", instruction) }
            addJsonObject { put("role", "user"); put("content", Qualification.fixtureText) }
        }
        putJsonObject("provider") {
            putJsonArray("only") { add(upstream) }
            put("allow_fallbacks", false)
            put("require_parameters", true)
            // Free endpoints may collect prompts. Only the fictional fixture is ever sent.
            put("data_collection", "allow")
            putJsonObject("max_price") { put("prompt", 0); put("completion", 0); put("request", 0) }
        }
    }

    /** Match the response to the independent generation record. Any difference fails. */
    fun receipt(response: JsonObject, record: JsonObject, dated: String): Receipt = checked(Problem.RESPONSE) {
        require(dated.startsWith("meta/muse-ember-1.1-") && dated.endsWith(":free"))
        fun ours(slug: String) = slug == model || slug == dated
        val generation = response.string("id")
        require(generation.matches(Regex("gen-[A-Za-z0-9_-]{1,128}")))
        require(response["error"] == null && response.string("provider") == provider)
        require(ours(response.string("model")))
        val choice = response.getValue("choices").jsonArray.single().jsonObject
        val message = choice.getValue("message").jsonObject
        require(choice.string("finish_reason") == "stop" && message.string("role") == "assistant" &&
            message["tool_calls"].let { it == null || it == JsonNull || it.jsonArray.isEmpty() } &&
            message.optional("refusal") == null)
        val text = message.string("content").trim()
        require(text.length in 1..600 && text.none { it.isISOControl() })
        val usage = response.getValue("usage").jsonObject
        val input = usage.number("prompt_tokens").intValueExact()
        val output = usage.number("completion_tokens").intValueExact()
        require(input in 1..2048 && output in 1..maxOutput && usage.number("total_tokens").intValueExact() == input + output)
        require(usage["is_byok"] == null || usage["is_byok"] == JsonPrimitive(false))
        val cost = usage.number("cost")
        require(cost.signum() == 0)
        val report = record.getValue("data").jsonObject
        require(report.string("id") == generation && report.string("provider_name") == provider &&
            ours(report.string("model")) && report.string("finish_reason") == "stop")
        // OpenRouter records `streamed` for its own upstream call, true even for this
        // non-streamed request. It is reported, not matched. Only the default tier passes.
        require(report["cancelled"] == JsonPrimitive(false) && report["is_byok"] == JsonPrimitive(false) &&
            report.optional("router") == null && report.optional("service_tier") in setOf(null, "default"))
        require(report.number("native_tokens_prompt").intValueExact() == input &&
            report.number("native_tokens_completion").intValueExact() == output)
        require(report.number("total_cost").signum() == 0 && report.number("usage").signum() == 0)
        val reasoning = report["native_tokens_reasoning"]?.takeUnless { it == JsonNull }?.let {
            report.number("native_tokens_reasoning").intValueExact()
        }
        Receipt(generation, report.string("model"), provider, input, output, reasoning, "stop", cost, text)
    }
}

/** Fixed OpenRouter URLs for the free lab. No redirects, proxies or caller-chosen hosts. */
internal class FreeTransport {
    private val client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
        .followRedirects(HttpClient.Redirect.NEVER).connectTimeout(Duration.ofSeconds(6)).build()

    /** A failed request keeps OpenRouter's short error text so a refused route can be diagnosed. */
    class Refused(val status: Int, val reason: String) : Exception("HTTP $status")

    companion object {
        private const val base = "https://openrouter.ai/api/v1"
        const val catalog = "$base/models"
        const val endpoints = "$base/models/${FreeRoute.model}/endpoints"
        const val key = "$base/key"
        const val userModels = "$base/models/user"
        const val complete = "$base/chat/completions"
        fun generation(id: String): String {
            require(id.matches(Regex("gen-[A-Za-z0-9_-]{1,128}")))
            return "$base/generation?id=$id"
        }

        fun reason(body: String): String = runCatching {
            Json.parseToJsonElement(body).jsonObject.getValue("error").jsonObject.string("message")
        }.getOrDefault("").filter { it.code in 32..126 }.take(240)
    }

    private fun request(url: String, bearer: String?, body: JsonObject?, seconds: Long): HttpRequest {
        require(url == catalog || url == endpoints || url == key || url == userModels || url == complete || url.startsWith("$base/generation?id=gen-"))
        val builder = HttpRequest.newBuilder(URI(url)).timeout(Duration.ofSeconds(seconds))
            .header("Accept", if (body?.get("stream") == JsonPrimitive(true)) "text/event-stream" else "application/json")
            .header("Cache-Control", "no-store")
        bearer?.let { builder.header("Authorization", "Bearer ${it.opaque(1024)}") }
        if (body != null) {
            require(url == complete)
            builder.header("Content-Type", "application/json").POST(HttpRequest.BodyPublishers.ofString(body.toString()))
        }
        return builder.build()
    }

    fun json(url: String, bearer: String? = null, body: JsonObject? = null): JsonObject {
        val pending = client.sendAsync(request(url, bearer, body, 90)) { LimitedResponse(8L * 1024 * 1024) }
        val reply = try { pending.get(95, TimeUnit.SECONDS) } catch (failure: Exception) {
            throw ProviderFailure(Problem.NETWORK)
        } finally { pending.cancel(true) }
        val text = reply.body().decodeToString(throwOnInvalidSequence = true)
        if (reply.statusCode() != 200) throw Refused(reply.statusCode(), reason(text))
        return checked(Problem.INCOMPATIBLE) { Json.parseToJsonElement(text).jsonObject }
    }

    /** Server-sent events. Returning true from [chunk] aborts the connection at once. */
    fun stream(bearer: String, body: JsonObject, chunk: (JsonObject) -> Boolean): Boolean {
        require(body["stream"] == JsonPrimitive(true))
        val reply = try {
            client.send(request(complete, bearer, body, 90), HttpResponse.BodyHandlers.ofInputStream())
        } catch (_: Exception) { throw ProviderFailure(Problem.NETWORK) }
        val input: InputStream = reply.body()
        input.use { source ->
            val reader = source.bufferedReader()
            if (reply.statusCode() != 200) throw Refused(reply.statusCode(), reason(reader.readText().take(65536)))
            var read = 0
            while (true) {
                val line = reader.readLine() ?: return false
                read += line.length
                if (read > 4 * 1024 * 1024) throw ProviderFailure(Problem.INCOMPATIBLE)
                if (!line.startsWith("data: ")) continue
                val data = line.removePrefix("data: ")
                if (data == "[DONE]") return false
                val event = checked(Problem.INCOMPATIBLE) { Json.parseToJsonElement(data).jsonObject }
                if (chunk(event)) return true
            }
        }
    }
}

/** Opt-in kept key for this workstation only. A 0700 directory and 0600 files, refused when
 * symlinked, shared, inside a repository or inside the household install. */
internal class KeptVault private constructor(val profile: Path, private val slot: String) : Vault {
    private val file = profile.resolve("key.json")
    val created: Path = profile.resolve("created")

    companion object {
        private val dirMode = PosixFilePermissions.fromString("rwx------")
        private val fileMode = PosixFilePermissions.fromString("rw-------")

        fun location(env: Map<String, String>, home: Path): Path = wordperch.lab.LiveLab.profile("openrouter", env, home)

        private fun uid(path: Path) = Files.getAttribute(path, "unix:uid", NOFOLLOW_LINKS) as Int

        fun open(profile: Path, slot: String, forbidden: List<Path>, owner: Int, create: Boolean): KeptVault? {
            val chain = listOf(profile.parent.parent, profile.parent, profile)
            require(chain.none(Files::isSymbolicLink)) { "The kept lab profile must not be a symlink" }
            if (!Files.exists(profile, NOFOLLOW_LINKS)) {
                if (!create) return null
                Files.createDirectories(chain.first().parent)
                for (folder in chain) if (!Files.exists(folder, NOFOLLOW_LINKS)) {
                    Files.createDirectory(folder, PosixFilePermissions.asFileAttribute(dirMode))
                    Files.setPosixFilePermissions(folder, dirMode)
                }
            }
            require(Files.isDirectory(profile, NOFOLLOW_LINKS) && uid(profile) == owner &&
                Files.getPosixFilePermissions(profile, NOFOLLOW_LINKS) == dirMode) {
                "The kept lab profile must be a 0700 directory owned by you"
            }
            val real = profile.toRealPath()
            require(forbidden.none { Files.exists(it) && real.startsWith(it.toRealPath()) }) {
                "The kept lab profile must be outside the repository and the household install"
            }
            return KeptVault(profile, slot)
        }
    }

    private fun checkFile(path: Path) {
        require(!Files.isSymbolicLink(path) && Files.isRegularFile(path, NOFOLLOW_LINKS) &&
            uid(path) == uid(profile) && Files.getPosixFilePermissions(path, NOFOLLOW_LINKS) == fileMode) {
            "Kept lab files must be 0600 regular files owned by you"
        }
    }

    private val monitor = Any()
    override fun <T> exclusive(block: () -> T): T = synchronized(monitor) {
        val lock = profile.resolve(".lock")
        FileChannel.open(lock, setOf(StandardOpenOption.CREATE, StandardOpenOption.WRITE, NOFOLLOW_LINKS),
            PosixFilePermissions.asFileAttribute(fileMode)).use { channel ->
            channel.lock().use { block() }
        }
    }

    override fun read(slot: String): String? {
        require(slot == this.slot)
        if (!Files.exists(file, NOFOLLOW_LINKS)) return null
        checkFile(file)
        return Files.readString(file)
    }

    fun write(path: Path, value: String) {
        require(path == file || path == created)
        val temp = Files.createTempFile(profile, ".write", ".tmp", PosixFilePermissions.asFileAttribute(fileMode))
        try {
            Files.writeString(temp, value)
            Files.move(temp, path, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        } finally { Files.deleteIfExists(temp) }
        checkFile(path)
    }

    override fun replace(slot: String, value: String) {
        require(slot == this.slot)
        write(file, value)
    }

    override fun remove(slot: String) {
        require(slot == this.slot)
        Files.deleteIfExists(file)
    }

    /** Erase every local file and the profile itself. Remote removal stays with the owner. */
    fun erase() {
        Files.list(profile).use { items -> items.toList() }.forEach { Files.delete(it) }
        Files.delete(profile)
    }
}

internal class MemoryVault : Vault {
    private val records = mutableMapOf<String, String>()
    override fun <T> exclusive(block: () -> T) = synchronized(this) { block() }
    override fun read(slot: String) = records[slot]
    override fun replace(slot: String, value: String) { records[slot] = value }
    override fun remove(slot: String) { records.remove(slot) }
}
