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

        fun location(env: Map<String, String>, home: Path): Path {
            val state = env["XDG_STATE_HOME"]?.takeIf { it.isNotEmpty() }?.let(Path::of) ?: home.resolve(".local/state")
            require(state.isAbsolute) { "XDG_STATE_HOME must be absolute" }
            return state.resolve("wordperch/lab/openrouter")
        }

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

internal object FreeRouterLab {
    private val out = System.out

    private fun say(text: String) { out.println(text); out.flush() }
    private fun confirm(word: String): Boolean = readlnOrNull()?.trim()?.uppercase() == word

    private fun owner(): Int = Files.getAttribute(
        Files.createTempFile("wordperch-owner", ".probe").also { it.toFile().deleteOnExit() }, "unix:uid",
    ) as Int

    private fun forbidden(): List<Path> {
        val home = Path.of(System.getProperty("user.home"))
        return listOf(Path.of("").toAbsolutePath(), home.resolve("wordperch-stable"))
    }

    private fun profile(create: Boolean): KeptVault? = KeptVault.open(
        KeptVault.location(System.getenv(), Path.of(System.getProperty("user.home"))),
        ProviderLab.local(Route.OPENROUTER).slot, forbidden(), owner(), create,
    )

    private fun removalNote(created: String?) = buildString {
        append("Local key erased. This does not disable it at OpenRouter.\n")
        append("Disable or delete it at https://openrouter.ai/settings/keys: the key labelled \"")
        append(FreeRoute.keyLabel).append("\" with a USD 0.01 limit")
        if (created != null) append(", created ").append(created)
        append(". Leave every other key unchanged.")
    }

    private fun signOut() {
        val vault = profile(create = false)
        if (vault == null) { say("No kept OpenRouter lab key."); return }
        val created = runCatching { Files.readString(vault.created).trim() }.getOrNull()
        vault.erase()
        say("Removed the kept lab profile.")
        say(removalNote(created))
    }

    private fun routeCheck(http: FreeTransport): FreeRoute.Endpoint {
        val endpoint = FreeRoute.verify(http.json(FreeTransport.catalog), http.json(FreeTransport.endpoints))
        say("Route  ${FreeRoute.model} -> ${FreeRoute.provider} (${FreeRoute.upstream}) only. Price 0 per token, rechecked ${Instant.now()}.")
        return endpoint
    }

    private fun readback(http: FreeTransport, bearer: String): FreeRoute.KeyReadback {
        val key = FreeRoute.readback(http.json(FreeTransport.key, bearer), Instant.now().epochSecond)
        say("Key    limit USD ${key.limit.toPlainString()}, no reset, remaining USD ${key.remaining.toPlainString()}, " +
            "used USD ${key.usage.toPlainString()}, management no, provisioning no" +
            (key.freeTier?.let { ", free tier ${if (it) "yes" else "no"}" } ?: "") +
            (key.freeDailyRemaining?.let { ", free requests left today $it" } ?: "") +
            (if (key.expires == null) ", no expiry" else ", expires ${key.expires}"))
        if (!FreeRoute.permitted(http.json(FreeTransport.userModels, bearer))) {
            say("Your OpenRouter privacy settings or guardrails exclude ${FreeRoute.model}. Review them at https://openrouter.ai/settings/privacy. Nothing was sent.")
            throw ProviderFailure(Problem.ROUTE)
        }
        say("Policy your account settings permit this route (checked with this key).")
        return key
    }

    private fun consent(endpoint: FreeRoute.Endpoint, key: FreeRoute.KeyReadback, action: String): Boolean {
        say("""
            |
            |Explain with OpenRouter  •  free developer route
            |  Sends     the fixed fictional sentence "${Qualification.fixtureText}"
            |  To        OpenRouter, then ${FreeRoute.provider} (endpoint ${FreeRoute.upstream}) only. No fallback provider or model.
            |  Model     ${FreeRoute.model}
            |  Price     USD 0 per prompt and completion token, read from the catalog just now
            |  Payer     Your OpenRouter account. This key's ceiling is USD ${key.limit.toPlainString()} with no reset.
            |  Privacy   Free endpoints may log prompts and use them for training. Synthetic text only.
            |  Action    $action
            |Type EXPLAIN to send once. Anything else cancels.
        """.trimMargin())
        return confirm("EXPLAIN")
    }

    private fun record(http: FreeTransport, bearer: String, id: String): JsonObject {
        // Read-only lookups of one generation, never a new request. The record can lag the
        // response by more than a minute. If it is still missing, reconcile later with `record`.
        repeat(36) { attempt ->
            try { return http.json(FreeTransport.generation(id), bearer) } catch (refused: FreeTransport.Refused) {
                if (refused.status != 404 || attempt == 35) {
                    say("Record for generation ${id.take(12)}… not available yet. Reconcile later with: openrouter-free --keep-signin record $id")
                    throw refused
                }
            }
            Thread.sleep(5000)
        }
        error("unreachable")
    }

    private fun explain(http: FreeTransport, bearer: String) {
        val endpoint = routeCheck(http)
        val key = readback(http, bearer)
        if (!consent(endpoint, key, "One request, not streamed, then match its generation record.")) {
            say("Cancelled before sending. Nothing was sent."); return
        }
        // Recheck price and ceiling immediately before the single dispatch.
        routeCheck(http)
        readback(http, bearer)
        val response = http.json(FreeTransport.complete, bearer, FreeRoute.packet(stream = false))
        val id = response.string("id")
        summarize(response)
        val receipt = FreeRoute.receipt(response, record(http, bearer, id), endpoint.dated)
        say("""
            |Receipt  generation ${receipt.generation.take(12)}…  model ${receipt.model}  provider ${receipt.provider}
            |         prompt ${receipt.promptTokens}  completion ${receipt.completionTokens}${receipt.reasoningTokens?.let { " (reasoning $it)" } ?: ""}  finish ${receipt.finish}  cost USD ${receipt.cost.toPlainString()}
            |         matches the generation record on id, model, provider, tokens, finish, not cancelled, BYOK off, no router, default tier, cost 0
            |Answer   ${receipt.text}
            |Fixture  ${if (PlanTrial.validAnswer(receipt.text)) "matches the fixed custody and place check" else "does not match the fixed custody and place check (human review)"}
        """.trimMargin())
        readback(http, bearer)
    }

    /** What the response itself claims, shown before the independent record is consulted. */
    private fun summarize(response: JsonObject) {
        val usage = response["usage"] as? JsonObject
        val choice = (response["choices"] as? JsonArray)?.singleOrNull() as? JsonObject
        fun value(source: JsonObject?, name: String) =
            (source?.get(name) as? JsonPrimitive)?.content?.filter { it.code in 32..126 }?.take(80) ?: "none"
        say("Response generation ${value(response, "id").take(12)}…  model ${value(response, "model")}  provider ${value(response, "provider")}  " +
            "prompt ${value(usage, "prompt_tokens")}  completion ${value(usage, "completion_tokens")}  " +
            "finish ${value(choice, "finish_reason")}  cost USD ${value(usage, "cost")}")
    }

    /** Late reconciliation of one earlier generation. A read-only lookup with no inference. */
    private fun lookup(http: FreeTransport, bearer: String, id: String) {
        val report = http.json(FreeTransport.generation(id), bearer).getValue("data").jsonObject
        fun field(name: String) = (report[name] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.content
            ?.filter { it.code in 32..126 }?.take(80) ?: "none"
        say("Record generation ${id.take(12)}…  model ${field("model")}  provider ${field("provider_name")}  " +
            "finish ${field("finish_reason")}  native ${field("native_finish_reason")}  cancelled ${field("cancelled")}  " +
            "streamed ${field("streamed")}  byok ${field("is_byok")}  router ${field("router")}  tier ${field("service_tier")}")
        say("       prompt ${field("native_tokens_prompt")}  completion ${field("native_tokens_completion")}  " +
            "reasoning ${field("native_tokens_reasoning")}  total cost USD ${field("total_cost")}  usage USD ${field("usage")}  " +
            "upstream cost ${field("upstream_inference_cost")}")
    }

    private fun cancelCheck(http: FreeTransport, bearer: String) {
        val endpoint = routeCheck(http)
        val key = readback(http, bearer)
        if (!consent(endpoint, key, "One streamed request, disconnected at its first event, then read its record.")) {
            say("Cancelled before sending. Nothing was sent."); return
        }
        routeCheck(http)
        readback(http, bearer)
        var id: String? = null
        var provider: String? = null
        val aborted = http.stream(bearer, FreeRoute.packet(stream = true)) { event ->
            if (event["error"] != null) throw ProviderFailure(Problem.RESPONSE)
            id = event.optional("id")
            provider = event.optional("provider")
            id != null
        }
        val generation = checkNotNull(id) { "No generation ID before the stream ended" }
        say("Stream ${if (aborted) "disconnected after its first event" else "finished before it could be cancelled"}  provider ${provider ?: "unreported"}")
        val report = record(http, bearer, generation).getValue("data").jsonObject
        fun field(name: String) = report[name]?.takeUnless { it == JsonNull }?.jsonPrimitive?.content ?: "none"
        say("Record generation ${generation.take(12)}…  model ${field("model")}  provider ${field("provider_name")}  " +
            "cancelled ${field("cancelled")}  streamed ${field("streamed")}  finish ${field("finish_reason")}  " +
            "completion ${field("native_tokens_completion")}  cost USD ${field("total_cost")}")
        val cost = report["total_cost"]?.jsonPrimitive?.content?.toBigDecimalOrNull()
        if (cost == null || cost.signum() != 0) throw ProviderFailure(Problem.LIMIT)
        if (field("provider_name") != FreeRoute.provider || field("model") !in setOf(FreeRoute.model, endpoint.dated))
            throw ProviderFailure(Problem.ROUTE)
        readback(http, bearer)
    }

    @JvmStatic fun main(args: Array<String>) {
        val options = args.toMutableList()
        val keep = options.remove("--keep-signin") || System.getenv("WORDPERCH_LAB_KEEP_SIGNIN") == "1"
        if (options == listOf("--sign-out")) { signOut(); return }
        val lookupId = if (options.size == 2 && options[0] == "record") options.removeAt(1) else null
        lookupId?.let { FreeTransport.generation(it) }
        val command = options.singleOrNull()
        require(command in setOf("status", "explain", "cancel", "record") && (command == "record") == (lookupId != null)) {
            "Usage: openrouter-free [--keep-signin] status|explain|cancel|record GENERATION, or openrouter-free --sign-out"
        }
        say("""
            WordPerch  •  OpenRouter free route lab
            Developer check on your own workstation. Only ${FreeRoute.model} through ${FreeRoute.provider}.
            Only the compiled-in fictional sentence can be sent. No book, library, note or server text.
        """.trimIndent())
        val http = FreeTransport()
        val account = ProviderLab.local(Route.OPENROUTER)
        val kept = if (keep) profile(create = true) else null
        val vault: Vault = kept ?: MemoryVault()
        val router = OpenRouter(vault, AccountTransport(Route.OPENROUTER))
        var failed = false
        var signedIn = false
        try {
            // Refuse before creating a key if the route is not free today.
            routeCheck(http)
            if (vault.connection(account)?.usableSession != null) {
                router.balance(account)
                say("Kept key found. Skipping sign-in.")
            } else {
                say("""
                    Connect OpenRouter. Approval creates a real key labelled "${FreeRoute.keyLabel}".
                    Keep the suggested USD 0.01 limit with no reset. Never paste or share the key.
                    ${if (kept != null) "The key is kept in ${kept.profile} for later runs until --sign-out." else "The key is discarded when this run ends."}
                    Type CONNECT to open your browser, or anything else to stop.
                """.trimIndent())
                if (!confirm("CONNECT")) { say("Cancelled before sign-in."); return }
                say("Complete sign-in in your system browser within fifteen minutes.")
                signedIn = true
                BrowserLogin(::openBrowser, timeoutSeconds = 900, keyLabel = FreeRoute.keyLabel).use {
                    router.connect(account, it, FreeRoute.limitCents)
                }
                kept?.write(kept.created, Instant.now().toString().take(16).replace('T', ' ') + " UTC\n")
                say("OpenRouter key verified${if (kept != null) " and kept" else ""}.")
            }
            val bearer = checkNotNull(vault.connection(account)?.usableSession).bearer
            when (command) {
                "status" -> readback(http, bearer)
                "explain" -> explain(http, bearer)
                "cancel" -> cancelCheck(http, bearer)
                "record" -> lookup(http, bearer, checkNotNull(lookupId))
            }
        } catch (refused: FreeTransport.Refused) {
            say("OpenRouter refused the request: HTTP ${refused.status}${if (refused.reason.isNotEmpty()) " · ${refused.reason}" else ""}")
            say("Nothing was retried.")
            failed = true
        } catch (failure: ProviderFailure) {
            say("Stopped: ${failure.problem}. Nothing was retried.")
            failed = true
        } finally {
            if (kept == null) {
                router.disconnect(account)
                if (signedIn) say(removalNote(null))
            } else if (vault.connection(account)?.usableSession != null) {
                say("Key kept for the next run. End with: tools/dev/intelligence-lab openrouter-free --sign-out")
            } else {
                say("No usable key is kept.")
                if (signedIn) say(removalNote(null))
            }
        }
        if (failed) kotlin.system.exitProcess(1)
    }
}
