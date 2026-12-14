package wordperch.connector

import java.math.BigDecimal
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import kotlin.test.*
import kotlinx.serialization.json.*
import wordperch.intelligence.Qualification

class FreeRouterLabTest {
    private fun catalog(prompt: String = "0", extra: Pair<String, String>? = null, id: String = FreeRoute.model) =
        buildJsonObject {
            putJsonArray("data") {
                addJsonObject {
                    put("id", "meta/muse-ember")
                    putJsonObject("pricing") { put("prompt", "0.0000001"); put("completion", "0.0000005") }
                    putJsonObject("architecture") { putJsonArray("output_modalities") { add("text") } }
                }
                addJsonObject {
                    put("id", id)
                    put("canonical_slug", "meta/muse-ember-1.1-20261208")
                    putJsonObject("pricing") {
                        put("prompt", prompt); put("completion", "0")
                        extra?.let { put(it.first, it.second) }
                    }
                    putJsonObject("architecture") { putJsonArray("output_modalities") { add("text") } }
                }
            }
        }

    private fun endpoint(
        tag: String = "meta", provider: String = "Meta", completion: String = "0", status: Int = 0,
        tier: String? = null, parameters: List<String> = listOf("max_tokens", "reasoning", "temperature"),
    ) = buildJsonObject {
        put("name", "$provider | ${FreeRoute.model}")
        put("model_id", FreeRoute.model)
        put("context_length", 1048576)
        put("max_completion_tokens", 943718)
        putJsonObject("pricing") { put("prompt", "0"); put("completion", completion); put("discount", 0) }
        put("provider_name", provider)
        put("tag", tag)
        put("service_tier", tier?.let(::JsonPrimitive) ?: JsonNull)
        put("status", status)
        putJsonArray("supported_parameters") { parameters.forEach { add(it) } }
    }

    private fun endpoints(vararg items: JsonObject) = buildJsonObject {
        putJsonObject("data") {
            put("id", FreeRoute.model)
            putJsonArray("endpoints") { items.forEach { add(it) } }
        }
    }

    private val google = endpoint(tag = "google-vertex/global", provider = "Google")

    @Test fun acceptsOnlyTheZeroPricedVariantAtTheApprovedUpstream() {
        val verified = FreeRoute.verify(catalog(), endpoints(google, endpoint()))
        assertEquals("Meta | ${FreeRoute.model}", verified.name)
        assertEquals("meta/muse-ember-1.1-20261208:free", verified.dated)
        val refused = listOf(
            catalog(prompt = "0.0000001") to endpoints(endpoint()),
            catalog(extra = "web_search" to "0.0025") to endpoints(endpoint()),
            catalog(id = "meta/muse-ember-1.1") to endpoints(endpoint()),
            catalog() to endpoints(google),
            catalog() to endpoints(endpoint(completion = "0.000001")),
            catalog() to endpoints(endpoint(status = -1)),
            catalog() to endpoints(endpoint(tier = "flex")),
            catalog() to endpoints(endpoint(provider = "Other")),
            catalog() to endpoints(endpoint(), endpoint(tag = "meta/priority")),
            catalog() to endpoints(endpoint(parameters = listOf("reasoning"))),
        )
        for ((models, listing) in refused) assertEquals(Problem.ROUTE, assertFailsWith<ProviderFailure> {
            FreeRoute.verify(models, listing)
        }.problem)
    }

    @Test fun refusesEveryOtherModelAndAnyTextButTheFixture() {
        for (slug in listOf("meta/muse-ember", "meta/muse-ember-1.1", "openrouter/free", "openrouter/auto", "")) {
            assertEquals(Problem.MODEL, assertFailsWith<ProviderFailure> { FreeRoute.requireModel(slug) }.problem)
        }
        FreeRoute.requireModel(FreeRoute.model)
        FreeRoute.requireSynthetic(Qualification.fixtureText)
        assertEquals(Problem.EVIDENCE, assertFailsWith<ProviderFailure> {
            FreeRoute.requireSynthetic("It was the best of times, it was the worst of times.")
        }.problem)
    }

    @Test fun packetPinsTheRouteAndCarriesOnlyTheFixture() {
        for (stream in listOf(false, true)) {
            val packet = FreeRoute.packet(stream)
            assertEquals(setOf("model", "max_tokens", "stream", "reasoning", "messages", "provider"), packet.keys)
            assertEquals(FreeRoute.model, packet.string("model"))
            assertEquals(JsonPrimitive(stream), packet["stream"])
            val messages = packet.getValue("messages").jsonArray.map { it.jsonObject }
            assertEquals(listOf(FreeRoute.instruction, Qualification.fixtureText), messages.map { it.string("content") })
            val provider = packet.getValue("provider").jsonObject
            assertEquals(buildJsonArray { add("meta") }, provider["only"])
            assertEquals(JsonPrimitive(false), provider["allow_fallbacks"])
            assertEquals(JsonPrimitive(true), provider["require_parameters"])
            assertTrue(provider.getValue("max_price").jsonObject.values.all { it.jsonPrimitive.int == 0 })
            assertFalse("models" in packet || "route" in packet || "transforms" in packet)
        }
    }

    private fun key(
        limit: String = "0.01", reset: JsonElement = JsonNull, management: Boolean = false, remaining: String = "0.01",
    ) = buildJsonObject {
        putJsonObject("data") {
            put("label", "sk-or-v1-redacted")
            put("limit", JsonPrimitive(BigDecimal(limit)))
            put("limit_remaining", JsonPrimitive(BigDecimal(remaining)))
            put("limit_reset", reset)
            put("usage", 0)
            put("is_free_tier", true)
            put("is_management_key", management)
            put("is_provisioning_key", false)
            put("organization_id", JsonNull)
            put("expires_at", JsonNull)
            putJsonObject("free_model_daily_requests") { put("limit", 50); put("remaining", 49); put("used", 1) }
        }
    }

    @Test fun keyMustBeAOneCentNonResettingPersonalKey() {
        val readback = FreeRoute.readback(key(), 0)
        assertEquals(0, readback.limit.compareTo(BigDecimal("0.01")))
        assertEquals(49, readback.freeDailyRemaining)
        assertFalse("sk-or" in readback.toString())
        for (body in listOf(key(limit = "0.02", remaining = "0.02"), key(reset = JsonPrimitive("monthly")),
            key(management = true), key(remaining = "0"))) {
            assertEquals(Problem.LIMIT, assertFailsWith<ProviderFailure> { FreeRoute.readback(body, 0) }.problem)
        }
    }

    @Test fun accountPolicyMustListTheFreeVariant() {
        fun listing(vararg ids: String) = buildJsonObject { putJsonArray("data") { ids.forEach { addJsonObject { put("id", it) } } } }
        assertTrue(FreeRoute.permitted(listing("meta/muse-ember", FreeRoute.model)))
        assertFalse(FreeRoute.permitted(listing("meta/muse-ember")))
        assertEquals(Problem.INCOMPATIBLE, assertFailsWith<ProviderFailure> { FreeRoute.permitted(buildJsonObject {}) }.problem)
    }

    private fun response(provider: String = "Meta", cost: String = "0", completion: Int = 20, byok: Boolean = false) =
        buildJsonObject {
            put("id", "gen-123-synthetic")
            put("provider", provider)
            put("model", FreeRoute.model)
            putJsonArray("choices") {
                addJsonObject {
                    put("finish_reason", "stop")
                    putJsonObject("message") { put("role", "assistant"); put("content", Qualification.fixtureAnswer) }
                }
            }
            putJsonObject("usage") {
                put("prompt_tokens", 30); put("completion_tokens", completion); put("total_tokens", 30 + completion)
                put("cost", JsonPrimitive(BigDecimal(cost))); put("is_byok", byok)
            }
        }

    private val dated = "meta/muse-ember-1.1-20261208:free"

    private fun record(
        cancelled: Boolean = false, completion: Int = 20, cost: String = "0", model: String = dated,
        tier: String? = "default", router: String? = null,
    ) =
        buildJsonObject {
            putJsonObject("data") {
                put("id", "gen-123-synthetic"); put("model", model); put("provider_name", "Meta")
                put("finish_reason", "stop"); put("cancelled", cancelled); put("is_byok", false)
                put("streamed", true); put("router", router?.let(::JsonPrimitive) ?: JsonNull)
                put("service_tier", tier?.let(::JsonPrimitive) ?: JsonNull)
                put("native_tokens_prompt", 30); put("native_tokens_completion", completion)
                put("native_tokens_reasoning", 8)
                put("total_cost", JsonPrimitive(BigDecimal(cost))); put("usage", JsonPrimitive(BigDecimal(cost)))
            }
        }

    @Test fun receiptMatchesTheGenerationRecordOrFails() {
        val receipt = FreeRoute.receipt(response(), record(), dated)
        assertEquals(Qualification.fixtureAnswer, receipt.text)
        assertEquals(dated, receipt.model)
        FreeRoute.receipt(response(), record(model = FreeRoute.model, tier = null), dated)
        assertEquals(8, receipt.reasoningTokens)
        assertEquals(0, receipt.cost.signum())
        val mismatched = listOf(
            response(provider = "Google") to record(),
            response(cost = "0.0001") to record(),
            response(byok = true) to record(),
            response() to record(cancelled = true),
            response() to record(completion = 21),
            response() to record(cost = "0.0001"),
            response() to record(model = "meta/muse-ember-20261109"),
            response() to record(tier = "flex"),
            response() to record(router = "openrouter/auto"),
        )
        for ((reply, report) in mismatched) assertEquals(Problem.RESPONSE, assertFailsWith<ProviderFailure> {
            FreeRoute.receipt(reply, report, dated)
        }.problem)
    }

    @Test fun keptProfileIsPrivateOutsideTheRepositoryAndErasable() {
        val root = Files.createTempDirectory("free-lab")
        val owner = Files.getAttribute(root, "unix:uid") as Int
        val profile = KeptVault.location(mapOf("XDG_STATE_HOME" to root.resolve("state").toString()), root)
        val slot = ProviderLab.local(Route.OPENROUTER).slot
        val repo = Files.createDirectories(root.resolve("repo"))
        assertNull(KeptVault.open(profile, slot, listOf(repo), owner, create = false))
        val vault = assertNotNull(KeptVault.open(profile, slot, listOf(repo), owner, create = true))
        assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(profile)))
        assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(profile.parent)))
        val session = Session("fixture-secret", Long.MAX_VALUE, limitCents = 1)
        vault.exclusive { vault.save(ProviderLab.local(Route.OPENROUTER), Connection(session = session)) }
        assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(profile.resolve("key.json"))))
        val again = assertNotNull(KeptVault.open(profile, slot, listOf(repo), owner, create = false))
        assertEquals(session, again.connection(ProviderLab.local(Route.OPENROUTER))?.session)
        assertFails { again.read("another-slot") }

        Files.setPosixFilePermissions(profile.resolve("key.json"), PosixFilePermissions.fromString("rw-r--r--"))
        assertFails { again.read(slot) }
        Files.setPosixFilePermissions(profile, PosixFilePermissions.fromString("rwxr-xr-x"))
        assertFails { KeptVault.open(profile, slot, listOf(repo), owner, create = false) }
        Files.setPosixFilePermissions(profile, PosixFilePermissions.fromString("rwx------"))
        assertFails { KeptVault.open(profile, slot, listOf(repo), owner + 1, create = false) }

        again.erase()
        assertFalse(Files.exists(profile))

        val linked = KeptVault.location(mapOf("XDG_STATE_HOME" to root.resolve("linked").toString()), root)
        Files.createDirectories(linked.parent)
        Files.createSymbolicLink(linked, Files.createDirectories(root.resolve("elsewhere")))
        assertFails { KeptVault.open(linked, slot, listOf(repo), owner, create = true) }

        val inside = KeptVault.location(mapOf("XDG_STATE_HOME" to repo.resolve("state").toString()), root)
        assertFails { KeptVault.open(inside, slot, listOf(repo), owner, create = true) }
        assertFails { KeptVault.location(mapOf("XDG_STATE_HOME" to "relative"), root) }
        Path.of(root.toString()).toFile().deleteRecursively()
    }
}
