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

/** The OpenRouter free-route lab's entry point. Its route, transport and kept key live with the tests in FreeRoute.kt. */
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
        LabLogin.local(Route.OPENROUTER).slot, forbidden(), owner(), create,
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
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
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
        val account = LabLogin.local(Route.OPENROUTER)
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
