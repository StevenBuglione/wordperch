package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.SpendConsents
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The reader's one-time consent to a provider that sends text off the server on their own key, and their spend
 * bounds (#17). Only rows in a temporary database; no provider is reached.
 */
class AiConsentRoutesTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"

    private fun serve(check: suspend Scope.() -> Unit) = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            Scope(client, f).check()
        }
    }

    private inner class Scope(val client: HttpClient, val f: IntelligenceFixture) {
        val reader get() = "$readerCookie=${f.reader}"
        val other get() = "$readerCookie=${f.other}"
        val tv get() = "$displayCookie=${f.tv}"

        suspend fun get(provider: String, cookie: String = reader) =
            client.get("/api/v2/me/ai/$provider/consent") { header(HttpHeaders.Cookie, cookie) }
        suspend fun put(provider: String, body: String, cookie: String = reader, from: String = origin) =
            client.put("/api/v2/me/ai/$provider/consent") {
                header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, from)
                contentType(ContentType.Application.Json); setBody(body)
            }
        suspend fun delete(provider: String, cookie: String = reader) = client.delete("/api/v2/me/ai/$provider/consent") {
            header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, origin)
        }
        suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject
        fun JsonObject.text(name: String) = this[name]!!.jsonPrimitive.content
    }

    @Test fun theTermsNameTheProviderWhereTheTextGoesAndTheBound() = serve {
        val response = get("openrouter")
        assertEquals(HttpStatusCode.OK, response.status)
        assertEquals("no-store", response.headers[HttpHeaders.CacheControl])
        val terms = json(response)
        assertEquals("OpenRouter", terms.text("label"))
        assertEquals(listOf("openrouter.ai"), terms["recipients"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("https://openrouter.ai/settings/keys", terms.text("keysPage"))
        // Readers' keys run through OpenCode (#157).
        assertTrue("passages go through OpenCode to OpenRouter" in terms.text("dataHandling"))
        assertEquals("true", terms.text("metered"))
        assertEquals(20_000L, terms["defaults"]!!.jsonObject.text("perTask").toLong())
        assertEquals(JsonNull, terms["consent"] ?: JsonNull)
    }

    @Test fun aReaderAllowsOnceChangesTheBoundsAndWithdraws() = serve {
        val given = json(put("openrouter", """{"perTask":20000,"daily":200000}""").also { assertEquals(HttpStatusCode.OK, it.status) })
        assertEquals("1", given.text("revision"))
        assertEquals("USD", given.text("currency"))
        // A second first consent, or a change against a consent the reader didn't see, is a conflict.
        assertEquals(HttpStatusCode.Conflict, put("openrouter", """{"perTask":20000,"daily":200000}""").status)
        assertEquals(HttpStatusCode.Conflict, put("openrouter", """{"perTask":50000,"daily":500000,"revision":7}""").status)
        val changed = json(put("openrouter", """{"perTask":50000,"daily":500000,"revision":1}"""))
        assertEquals("2" to "50000", changed.text("revision") to changed.text("perTask"))
        assertEquals("2", json(get("openrouter"))["consent"]!!.jsonObject.text("revision"))
        // Only this reader's consent.
        assertNull(json(get("openrouter", other))["consent"]?.takeUnless { it == JsonNull })
        assertEquals(HttpStatusCode.NoContent, delete("openrouter").status)
        assertNull(json(get("openrouter"))["consent"]?.takeUnless { it == JsonNull })
    }

    @Test fun boundsOutsideTheRangeOrAProviderWithoutCostsRefuseBounds() = serve {
        for (body in listOf("""{"perTask":0,"daily":200000}""", """{"perTask":300000,"daily":200000}""",
            """{"perTask":20000,"daily":20000000}""", """{"perTask":2000000,"daily":5000000}""", "{}", """{"perTask":20000}""")) {
            val refused = put("openrouter", body)
            assertEquals(HttpStatusCode.UnprocessableEntity, refused.status, body)
            assertTrue("intelligence_spend_invalid" in refused.bodyAsText(), body)
        }
        // OpenAI reports no cost per request: consent without bounds, and the screen points to its limits page.
        val terms = json(get("openai"))
        assertEquals("false", terms.text("metered"))
        assertEquals("https://platform.openai.com/settings/organization/limits", terms.text("limitsPage"))
        assertEquals(HttpStatusCode.UnprocessableEntity, put("openai", """{"perTask":20000,"daily":200000}""").status)
        val given = json(put("openai", "{}"))
        assertEquals(JsonNull, given["perTask"] ?: JsonNull)
        assertEquals(JsonNull, given["daily"] ?: JsonNull)
    }

    @Test fun onlyTheReaderOnATrustedDeviceCanConsent() = serve {
        assertEquals(HttpStatusCode.Forbidden, get("openrouter", tv).status)
        assertEquals(HttpStatusCode.Forbidden, put("openrouter", """{"perTask":20000,"daily":200000}""", tv).status)
        assertEquals(HttpStatusCode.Forbidden, put("openrouter", """{"perTask":20000,"daily":200000}""", from = "https://elsewhere.test").status)
        assertEquals(HttpStatusCode.Unauthorized, client.get("/api/v2/me/ai/openrouter/consent").status)
        assertEquals(HttpStatusCode.NotFound, get("claude").status)
        assertEquals(HttpStatusCode.NotFound, put("ollama", "{}").status)
    }

    /** The bound holds from receipts: reported costs, and every unconfirmed or running request at its ceiling. */
    @Test fun theDailyBoundCountsReceiptsAndStopsTheNextRequest() = serve {
        var clock = 2_000_000_000L
        fun receipt() = wordperch.server.providers.LedgerReceipt(f.store, "one", "book", "explain", "synthetic/reader-1",
            "openrouter", "unknown", { clock })
        // Without consent, nothing is recorded or sent.
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> { receipt().sending() }.reason)
        put("openrouter", """{"perTask":20000,"daily":50000}""")
        // A finished request counts what OpenRouter reported: 24 millionths.
        val finished = receipt()
        finished.sending()
        assertEquals(20_000L, finished.ceiling)
        finished.settle(wordperch.server.providers.TaskReceipt.Outcome.Finished(wordperch.plugin.api.Usage(model = "synthetic/reader-1",
            inputUnits = 120, outputUnits = 30, cost = 24, currency = "USD", reference = "gen-1")))
        // An unknown request counts at its ceiling, and one still running holds its ceiling too.
        receipt().also { it.sending(); it.settle(wordperch.server.providers.TaskReceipt.Outcome.UNKNOWN) }
        val spend = f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "one", clock) }.spend.single()
        assertEquals(20_024L, spend.spent)
        assertNull(f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "one", clock) }.stoppedBy)
        // 20,024 + 20,000 running + 20,000 more would pass 50,000: the next request is refused before anything is sent.
        val running = receipt().also { it.sending() }
        assertEquals("spend", f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "one", clock) }.stoppedBy)
        assertEquals("intelligence_limit_spend", assertFailsWith<ReaderFailure> { receipt().sending() }.reason)
        // A refusal costs nothing, and the bound counts only the last 24 hours.
        running.settle(wordperch.server.providers.TaskReceipt.Outcome.REFUSED)
        assertEquals(20_024L, f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "one", clock) }.spend.single().spent)
        clock += 86_400
        assertEquals(0L, f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "one", clock) }.spend.single().spent)
        receipt().sending()
        // Another reader's spend and other providers' requests never count here.
        assertTrue(f.store.transaction { wordperch.server.providers.Intelligence.summary(it, "two", clock) }.spend.isEmpty())
    }

    /** "Check again" bills an unknown request the provider named from its own record, and sends nothing (#17). */
    @Test fun checkingAgainBillsAnUnknownRequestAsTheProviderRecordedIt() = serve {
        put("openrouter", """{"perTask":20000,"daily":200000}""")
        fun unknown(reference: String?) = wordperch.server.providers.LedgerReceipt(f.store, "one", "book", "explain",
            "synthetic/reader-1", "openrouter", "unknown", { 2_000_000_000L }).also { receipt ->
            kotlinx.coroutines.runBlocking {
                receipt.sending()
                reference?.let(receipt::reference)
                receipt.settle(wordperch.server.providers.TaskReceipt.Outcome.UNKNOWN)
            }
        }
        val asked = mutableListOf<String>()
        val record = wordperch.plugin.api.Usage(model = "synthetic/reader-1", inputUnits = 97, outputUnits = 25, cost = 0,
            currency = "USD", reference = "gen-9")
        suspend fun check(id: String) = f.library.checkReceipt(f.reader, id) { reader, provider, reference ->
            asked += "$reader:$provider:$reference"; record.takeIf { reference == "gen-9" }
        }
        // Not recorded yet: it stays unknown, and can be checked again later.
        val late = unknown("gen-late")
        assertEquals("unknown", check(late.id).charge)
        // Recorded: billed as reported, a confirmed $0, no longer uncertain.
        val named = unknown("gen-9")
        val billed = check(named.id)
        assertEquals("confirmed" to 0L, billed.charge to billed.cost)
        assertEquals(97L to 25L, billed.inputTokens to billed.outputTokens)
        assertTrue(!billed.uncertain)
        // Without a reference, or marked not charged by the reader, nothing is looked up.
        val anonymous = unknown(null)
        check(anonymous.id)
        val marked = unknown("gen-9")
        f.store.transaction { wordperch.server.providers.Intelligence.resolve(it, "one", marked.id, true) }
        assertEquals("not_charged", check(marked.id).resolution)
        assertEquals(listOf("one:openrouter:gen-late", "one:openrouter:gen-9"), asked)
        // Another reader can't check this reader's receipt.
        assertFailsWith<ReaderFailure> { f.library.checkReceipt(f.other, named.id) { _, _, _ -> record } }
    }

    @Test fun noConsentSendsNothingAndAnUnpricedProviderReservesNoCeiling() = serve {
        f.store.transaction { db ->
            assertEquals("remote_provider_consent_required",
                assertFailsWith<ReaderFailure> { SpendConsents.reserve(db, "one", "openrouter", 0) }.reason)
            assertEquals("remote_provider_consent_required",
                assertFailsWith<ReaderFailure> { SpendConsents.reserve(db, "one", "openai", 0) }.reason)
        }
        put("openrouter", """{"perTask":20000,"daily":40000}""")
        put("openai", "{}")
        f.store.transaction { db ->
            assertEquals(20_000L, SpendConsents.reserve(db, "one", "openrouter", 0))
            assertNull(SpendConsents.reserve(db, "one", "openai", 0))
            assertTrue(SpendConsents.required("openrouter") && SpendConsents.required("openai"))
            assertTrue(!SpendConsents.required("claude") && !SpendConsents.required(null))
        }
    }
}
