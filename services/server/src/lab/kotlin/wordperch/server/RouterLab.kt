package wordperch.server

import java.math.BigDecimal
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.time.Duration
import kotlin.system.exitProcess
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import wordperch.intelligence.Qualification
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.Usage
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.ReaderKeys
import wordperch.server.providers.Retention
import wordperch.server.providers.RouterRoute
import wordperch.server.vault.VaultSecret

/**
 * Lab sources only (src/lab, never on a test classpath). The live check of the server's in-process OpenRouter provider
 * (#17), started by `tools/dev/intelligence-lab openrouter-server` on the developer's own workstation.
 *
 * It uses only the free-only key #68's lab keeps (USD 0.01 limit, no reset), and only a `:free` model whose every
 * price is zero. The provider runs with [Retention.FREE_SAMPLE], which refuses any endpoint with a non-zero price.
 * The only text it can send is the compiled-in fictional sentence. It reads the kept key and never writes, rotates,
 * signs out of or erases it; see docs/v2.0/intelligence/provider-lab.md to end it. It prints categories, ids and
 * counts, never the key.
 *
 *     RouterLab check|explain|cancel|record GENERATION [model endpoint]
 *
 * - `check` sends nothing: the key's record, the account's privacy filter, and the endpoint's parameter names.
 * - `explain` sends one task and matches its receipt to OpenRouter's generation record.
 * - `cancel` sends one task, cancels it as soon as its generation id arrives, and reads what OpenRouter billed.
 * - `record` reads one earlier generation through the provider, sending nothing.
 */
internal object RouterLab {
    private const val READER = "lab-owner"
    private const val MODEL = "meta/muse-ember-1.1:free"
    private const val ENDPOINT = "meta"
    private val http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build()

    private fun say(text: String) { println(text); System.out.flush() }
    private fun confirm(word: String) = readlnOrNull()?.trim()?.uppercase() == word

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        val options = args.toMutableList()
        val mode = options.removeFirstOrNull()
        val generation = if (mode == "record") options.removeFirstOrNull() else null
        require(mode in setOf("check", "explain", "cancel", "record") && options.size in setOf(0, 2) &&
            (mode != "record" || generation?.matches(Regex("gen-[A-Za-z0-9_-]{1,128}")) == true)) {
            "Usage: RouterLab check|explain|cancel|record GENERATION [model endpoint]"
        }
        val model = options.getOrNull(0) ?: MODEL
        val endpoint = options.getOrNull(1) ?: ENDPOINT
        // Retention.FREE_SAMPLE itself refuses anything but a :free variant.
        val route = RouterRoute(model, endpoint, BigDecimal("0.0001"), Retention.FREE_SAMPLE)
        say("""
            WordPerch  •  server OpenRouter provider lab (#17)
            Developer check on your own workstation, with the kept free-only lab key. Only $model on endpoint $endpoint,
            and only while every price is zero. Only the compiled-in fictional sentence can be sent.
        """.trimIndent())
        val keys = KeptKey.open() ?: run {
            say("No kept OpenRouter lab key at the lab's openrouter/key.json. The free-route lab that created it was retired with the device connector (#260).")
            exitProcess(2)
        }
        val provider = OpenRouterProvider(keys, route)
        val code = try {
            runBlocking {
                when (mode) {
                    "check" -> check(keys, route)
                    "explain" -> explain(provider, keys, route)
                    "cancel" -> cancel(provider, keys, route)
                    else -> record(provider, generation!!)
                }
            }
        } catch (failure: ProviderFailure) {
            say("Stopped: ${failure.problem}${failure.detail?.let { " · $it" } ?: ""}. Nothing was retried.")
            1
        }
        say("The kept key is unchanged. To end it, disable it at openrouter.ai and remove the lab's openrouter folder.")
        exitProcess(code)
    }

    /** Read-only: what the provider will check before sending, shown field by field. */
    private suspend fun check(keys: KeptKey, route: RouterRoute): Int {
        val key = keys.bearer()
        val record = get("key", key)?.get("data") as? JsonObject ?: return refused("the key's record")
        fun field(name: String) = (record[name] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.content?.take(40) ?: "none"
        say("Key       limit USD ${field("limit")}, remaining USD ${field("limit_remaining")}, reset ${field("limit_reset")}, " +
            "management ${field("is_management_key")}, organization ${if (field("organization_id") == "none") "none" else "SET"}")
        val user = get("models/user", key)?.get("data") as? JsonArray ?: return refused("the account's model filter")
        val permitted = user.any { (it as? JsonObject)?.get("id") == JsonPrimitive(route.model) }
        say("Privacy   the account's settings ${if (permitted) "permit" else "EXCLUDE"} ${route.model}")
        val listing = get("models/${route.model}/endpoints", key)?.get("data") as? JsonObject ?: return refused("the endpoint listing")
        val item = (listing["endpoints"] as? JsonArray)?.mapNotNull { it as? JsonObject }
            ?.filter { (it["tag"] as? JsonPrimitive)?.content?.let { tag -> tag == route.endpoint || tag.startsWith("${route.endpoint}/") } == true }
        if (item?.size != 1) { say("Endpoint  ${item?.size ?: 0} listings match ${route.endpoint}; the provider needs exactly one"); return 1 }
        val parameters = (item.single()["supported_parameters"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.content }.orEmpty()
        say("Endpoint  ${route.endpoint}: provider ${(item.single()["provider_name"] as? JsonPrimitive)?.content}, " +
            "pricing ${item.single()["pricing"]}")
        say("Params    ${parameters.sorted().joinToString(" ")}")
        val missing = OpenRouterProvider.REQUIRED_PARAMETERS - parameters.toSet()
        say("Required  ${OpenRouterProvider.REQUIRED_PARAMETERS.joinToString(" ")}: " +
            if (missing.isEmpty()) "all listed under these names" else "MISSING ${missing.joinToString(" ")}")
        return if (permitted && missing.isEmpty()) 0 else 1
    }

    private fun request(onReference: (String) -> Unit = {}) =
        TaskRequest(READER, "explain", listOf(Qualification.fixtureText), onReference = onReference)

    private fun consent(route: RouterRoute, action: String): Boolean {
        say("""
            |
            |Explain with OpenRouter  •  free developer route, through the server's provider
            |  Sends     the fixed fictional sentence "${Qualification.fixtureText}"
            |  To        OpenRouter, then endpoint ${route.endpoint} only. No fallback provider or model.
            |  Model     ${route.model}, refused unless every price is zero
            |  Payer     Your OpenRouter account, through the kept key with its USD 0.01 limit
            |  Privacy   Free endpoints may log prompts. Synthetic text only.
            |  Action    $action
            |Type EXPLAIN to send once. Anything else cancels.
        """.trimMargin())
        return confirm("EXPLAIN")
    }

    private suspend fun explain(provider: OpenRouterProvider, keys: KeptKey, route: RouterRoute): Int {
        if (check(keys, route) != 0) { say("The route doesn't qualify. Nothing was sent."); return 1 }
        if (!consent(route, "One streamed task, then match its receipt to the generation record (up to about three minutes).")) {
            say("Cancelled before sending. Nothing was sent."); return 0
        }
        val started = System.nanoTime()
        val result = provider.run(request { say("Sent      generation ${it.take(16)}… named by the first event") })
        say("Answered  in ${(System.nanoTime() - started) / 1_000_000} ms, receipt matched OpenRouter's generation record")
        receipt(result.usage)
        val draft = result.draft as Draft.Explanation
        say("Meaning   ${draft.meaning.filter { it.code in 32..126 }.take(300)}")
        say("Evidence  ${draft.evidence.filter { it.code in 32..126 }.take(200)} (an exact quote of the sentence)")
        return 0
    }

    private suspend fun cancel(provider: OpenRouterProvider, keys: KeptKey, route: RouterRoute): Int = kotlinx.coroutines.coroutineScope {
        if (check(keys, route) != 0) { say("The route doesn't qualify. Nothing was sent."); return@coroutineScope 1 }
        if (!consent(route, "One streamed task, cancelled as soon as its generation id arrives, then read what OpenRouter billed.")) {
            say("Cancelled before sending. Nothing was sent."); return@coroutineScope 0
        }
        val reference = CompletableDeferred<String>()
        val task = async(Dispatchers.Default) { provider.run(request { reference.complete(it) }) }
        val id = try { withTimeout(60_000) { reference.await() } } catch (late: Exception) {
            task.cancel()
            say("No generation id within a minute. Cancelled; nothing was retried.")
            return@coroutineScope 1
        }
        task.cancel()
        val outcome = runCatching { task.await() }.exceptionOrNull()
        say("Cancelled generation ${id.take(16)}… ${if (outcome is kotlinx.coroutines.CancellationException) "before its answer" else "after it ended ($outcome)"}")
        // OpenRouter's record lagged one to three minutes in #68's run. Reading it sends nothing.
        repeat(26) { attempt ->
            if (attempt > 0) delay(10_000)
            provider.usage(READER, id)?.let { billed ->
                say("Billed    as OpenRouter recorded it:")
                receipt(billed)
                return@coroutineScope if (billed.cost == 0L) 0 else 1
            }
        }
        say("OpenRouter has no record yet. Reconcile later with: tools/dev/intelligence-lab openrouter-server record $id")
        1
    }

    private suspend fun record(provider: OpenRouterProvider, id: String): Int {
        val billed = provider.usage(READER, id) ?: run { say("OpenRouter has no record of ${id.take(16)}… yet."); return 1 }
        receipt(billed)
        return 0
    }

    private fun receipt(usage: Usage) = say("Receipt   ${usage.reference?.take(16)}…  model ${usage.model}  prompt ${usage.inputUnits}  " +
        "completion ${usage.outputUnits}  cost ${usage.cost} millionths ${usage.currency}  to ${usage.destinations.joinToString()}")

    private fun refused(what: String): Int { say("OpenRouter didn't return $what. Nothing was sent."); return 1 }

    private fun get(path: String, key: String): JsonObject? {
        val request = HttpRequest.newBuilder(URI("https://openrouter.ai/api/v1/$path")).timeout(Duration.ofSeconds(30))
            .header("Authorization", "Bearer $key").GET().build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofString())
        if (response.statusCode() != 200) { say("OpenRouter answered ${response.statusCode()} for $path"); return null }
        return runCatching { Json.parseToJsonElement(response.body()) as? JsonObject }.getOrNull()
    }

    /**
     * The key #68's lab keeps, read only. The profile must be a 0700 folder and the key a 0600 file, both the
     * developer's own, outside the repository and the household install. Nothing here writes, links or removes it.
     */
    internal class KeptKey(private val file: Path) : ReaderKeys {
        companion object {
            fun open(): KeptKey? {
                val home = Path.of(System.getProperty("user.home"))
                val profile = wordperch.lab.LiveLab.profile("openrouter", System.getenv(), home)
                if (!Files.exists(profile, NOFOLLOW_LINKS)) return null
                val owner = Files.getAttribute(home, "unix:uid") as Int
                require(listOf(profile, profile.parent).none(Files::isSymbolicLink) && Files.isDirectory(profile, NOFOLLOW_LINKS) &&
                    Files.getAttribute(profile, "unix:uid", NOFOLLOW_LINKS) == owner &&
                    Files.getPosixFilePermissions(profile, NOFOLLOW_LINKS) == PosixFilePermissions.fromString("rwx------")) {
                    "The kept lab profile must be a 0700 directory owned by you"
                }
                val real = profile.toRealPath()
                require(listOf(Path.of("").toAbsolutePath(), home.resolve("wordperch-stable"))
                    .none { Files.exists(it) && real.startsWith(it.toRealPath()) }) {
                    "The kept lab profile must be outside the repository and the household install"
                }
                val file = profile.resolve("key.json")
                if (!Files.exists(file, NOFOLLOW_LINKS)) return null
                require(!Files.isSymbolicLink(file) && Files.isRegularFile(file, NOFOLLOW_LINKS) &&
                    Files.getAttribute(file, "unix:uid", NOFOLLOW_LINKS) == owner &&
                    Files.getPosixFilePermissions(file, NOFOLLOW_LINKS) == PosixFilePermissions.fromString("rw-------")) {
                    "The kept key must be a 0600 regular file owned by you"
                }
                return KeptKey(file)
            }
        }

        /** The kept lab connection: its session's bearer, unless the connection is under recovery. */
        fun bearer(): String {
            val connection = Json.parseToJsonElement(Files.readString(file)) as JsonObject
            require(connection["recovery"] == null || connection["recovery"] == JsonNull) { "The kept key is under recovery" }
            val bearer = ((connection["session"] as? JsonObject)?.get("bearer") as? JsonPrimitive)?.content
            require(bearer != null && bearer.matches(Regex("sk-or-v1-[0-9a-f]{64}"))) { "The kept profile holds no OpenRouter key" }
            return bearer
        }

        override fun has(reader: String) = reader == READER
        override fun key(reader: String) = if (reader == READER) VaultSecret(bearer()) else null
        override fun link(reader: String, key: String) = error("The lab never replaces the kept key")
        override fun refused(reader: String) = say("OpenRouter refused the kept key. It was left as it is.")
        override fun remove(reader: String) = error("The lab never removes the kept key")
        override fun toString() = "KeptKey(redacted)"
    }
}
