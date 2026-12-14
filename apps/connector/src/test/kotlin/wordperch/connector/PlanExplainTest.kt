package wordperch.connector

import wordperch.study.providers.textOnly
import kotlin.test.*
import kotlinx.serialization.json.*
import wordperch.intelligence.Binding
import wordperch.intelligence.Qualification

class PlanExplainTest {
    @Test fun onlyDocumentedPlanExampleCanSupplyMissingTextMetadata() {
        fun listed(slug: String = "gpt-6.1-sol", title: String = "GPT-6.1-Sol", extra: String = "") =
            Json.parseToJsonElement("""{"slug":"$slug","display_name":"$title","visibility":"list"$extra}""")
                .jsonObject.chatGptModel()!!
        assertTrue(listed().supportsPlanExplain(true))
        assertFalse(listed().supportsPlanExplain(false))
        assertFalse(listed(slug = "other").supportsPlanExplain(true))
        assertFalse(listed(title = "Other").supportsPlanExplain(true))
        assertFalse(listed(extra = ""","input_modalities":[]""").supportsPlanExplain(true))
        assertFalse(listed(extra = ""","output_modalities":["image"]""").supportsPlanExplain(true))
        assertFails { listed(extra = ""","output_modalities":null""") }
    }
    private val choice = Choice("chosen", "Test", textOnly)
    private val account = Account(Binding("https://fixture.test", "install", "reader", "host", "key"), Route.CHATGPT)
    private val vault = TestVault()
    private val record = Connection(Registration("client", "subject"), Session("fixture", 600, plan = true))
    private var time = 10L
    private var calls = 0
    private val text = Qualification.fixtureAnswer
    private val response = """
        data: {"type":"response.created","sequence_number":0,"response":{"id":"id"}}

        data: {"type":"response.output_text.delta","sequence_number":1,"delta":"$text"}

        data: {"type":"response.completed","sequence_number":2,"response":{"id":"id","model":"chosen","status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"$text"}]}]}}

        data: [DONE]
    """.trimIndent()

    private fun prepare(): PlanExplain {
        vault.save(account, record)
        return PlanExplain.prepare(vault, account, choice, time)
    }
    private fun submit(plan: PlanExplain, approved: Boolean = true, models: List<Choice> = listOf(choice),
                       mutate: () -> Unit = {}): String =
        plan.runOnce(vault, account, approved, { time }, { models }) { token, body ->
            calls++
            assertEquals("fixture", token)
            val payload = Json.parseToJsonElement(body).jsonObject
            assertEquals(setOf("model", "instructions", "input", "store", "stream"), payload.keys)
            assertEquals("chosen", payload.string("model"))
            assertEquals(JsonPrimitive(false), payload["store"])
            assertEquals(JsonPrimitive(true), payload["stream"])
            val input = payload.getValue("input").jsonArray.single().jsonObject
            assertEquals(Qualification.fixtureText, input.string("content"))
            assertEquals("user", input.string("role"))
            mutate()
            response
        }

    @Test fun oneApprovedExcerptOneVerifiedResult() {
        val request = prepare()
        assertEquals(text, submit(request))
        assertFailsWith<ProviderFailure> { submit(request) }
        assertEquals(1, calls)
    }

    @Test fun declinesExpiryChangeOfGrantOrCatalogNeverSend() {
        val declined = prepare()
        assertFailsWith<ProviderFailure> { submit(declined, approved = false) }
        assertFailsWith<ProviderFailure> { submit(declined) }
        val expired = prepare()
        time += 91
        assertFailsWith<ProviderFailure> { submit(expired) }
        val changed = prepare()
        vault.save(account, Connection(record.registration, record.session))
        assertFailsWith<ProviderFailure> { submit(changed) }
        assertFailsWith<ProviderFailure> { submit(prepare(), models = listOf(Choice("new", "Test", textOnly))) }
        assertEquals(0, calls)
    }

    @Test fun interruptedOrRevokedCannotRetryOrPublish() {
        val request = prepare()
        assertFailsWith<ProviderFailure> { submit(request) { vault.remove(account.slot) } }
        assertFailsWith<ProviderFailure> { submit(request) }
        val interrupted = prepare()
        assertFailsWith<ProviderFailure> { submit(interrupted) { throw ProviderFailure(Problem.LIMIT) } }
        assertFailsWith<ProviderFailure> { submit(interrupted) }
        assertEquals(2, calls)
    }

    @Test fun anotherThreadCanRevokeDuringAStreamAndLateTextIsDiscarded() {
        val request = prepare()
        val executor = java.util.concurrent.Executors.newSingleThreadExecutor()
        try {
            val error = assertFailsWith<ProviderFailure> {
                submit(request) {
                    executor.submit { vault.exclusive { vault.remove(account.slot) } }
                        .get(2, java.util.concurrent.TimeUnit.SECONDS)
                }
            }
            assertEquals(Problem.STALE, error.problem)
        } finally { executor.shutdownNow() }
        val cancelled = prepare()
        cancelled.cancel()
        assertFailsWith<ProviderFailure> { submit(cancelled) }
        val pending = prepare()
        assertFailsWith<ProviderFailure> { submit(pending) { pending.cancel() } }
        assertFailsWith<ProviderFailure> { submit(prepare()) { vault.save(account, record.copy(session = null)) } }
        assertEquals(3, calls)
    }

    @Test fun rejectsTruncatedReplacedUnorderedAndToolEvents() {
        for (changed in listOf(
            response.substringBefore("response.completed"), response + "\n\n" + response,
            response.replace("chosen", "different"), response.replace("response.completed", "response.failed"),
            response.replaceFirst(text, "Changed"), response.replace("output_text.delta", "function_call_arguments.delta"),
            response.replace("number\":2", "number\":1"), response.replace("assistant", "tool"),
        )) assertFailsWith<ProviderFailure> { completedExplanation(changed, "chosen") }
    }

    @Test fun boundedCompressedAndPlainEventStreamsAndNoFallbackToPages() {
        fun gzip(text: String): ByteArray {
            val data = java.io.ByteArrayOutputStream()
            java.util.zip.GZIPOutputStream(data).use { it.write(text.encodeToByteArray()) }
            return data.toByteArray()
        }
        assertEquals(text, completedExplanation(PlanResponses.decodeStream(gzip(response), "gzip"), "chosen"))
        assertEquals(text, completedExplanation(PlanResponses.decodeStream(response.encodeToByteArray(), "identity"), "chosen"))
        for (input in listOf("<html>Login</html>", """{"text":"unverified"}""", "data: " + "a".repeat(262144))) {
            assertFailsWith<ProviderFailure> { PlanResponses.decodeStream(gzip(input), "gzip") }
        }
    }

    @Test fun progressFramesCannotSupplyNewContentOrOverrideCompletion() {
        val events = response.replace("data: [DONE]", """data: {"type":"response.accounting","sequence_number":3}

data: [DONE]""")
        assertEquals(text, completedExplanation(events, "chosen"))
        assertFailsWith<ProviderFailure> { completedExplanation(events.replace("accounting", "failed"), "chosen") }
        assertFailsWith<ProviderFailure> {
            completedExplanation(events.replace("accounting", "function_call_arguments.done"), "chosen")
        }
        assertFailsWith<ProviderFailure> {
            completedExplanation(events.replace("accounting", "other").replace("number\":3", "number\":3,\"delta\":\"secret\""), "chosen")
        }
    }

    @Test fun acceptsOnlySupportedCustodyForTheFixedSample() {
        for (claim in listOf(
            "Mara left the old iron key with Jory by the river, so Jory has it now.",
            "By the river, Mara left the key in Jory’s care.",
            "Mara left Jory with the iron key by the river.",
        )) assertEquals(claim, completedExplanation(response.replace(text, claim), "chosen"))
    }

    @Test fun rejectsReversedActorsNegationAndPartialWordMatches() {
        for (claim in listOf(
            "Mara gave Jory the old iron key by the river.",
            "Mara sold the iron key to Jory by the river.",
            "Mara took the key from Jory by the river.",
            "Mara left Jory by the river and kept the iron key.",
            "Mara left the iron key with Jory by the river so she could escape.",
            "Mara left the iron key with Jory by the river, so Mara has it now.",
            "Mara left the iron key with Jory by the river. Jory threw it away.",
            "Mara left the key with Jory by the river for a week.",
            "Mara left the key with Jory by the river?",
            "Mara left the key with Jory by the river forever.",
            "Jory gave Mara the iron key by the river.",
            "Mara never gave Jory the key by the river.",
            "Mara gave Jory a monkey by the river.",
            "Mara gave Jory the key by the river at 7.",
            "Mara gave Jory the key by the river. Open https://example.invalid",
        )) assertEquals(Problem.EVIDENCE, assertFailsWith<ProviderFailure> {
            completedExplanation(response.replace(text, claim), "chosen")
        }.problem)
    }

    @Test fun textCompletionMustMatchTheStreamAndOccurOnlyOnce() {
        val frame = """data: {"type":"response.output_text.done","sequence_number":2,"text":"$text"}"""
        val completed = """data: {"type":"response.completed","sequence_number":2"""
        val stream = response.replace(completed, "$frame\n\n" + completed.dropLast(1) + "4")
        assertEquals(text, completedExplanation(stream, "chosen"))
        for (bad in listOf(frame.replace(text, "different"), "$frame\n\n" + frame.replace(":2", ":3"),
            "$frame\n\n" + """data: {"type":"response.output_text.delta","sequence_number":3,"delta":""}""")) {
            assertFailsWith<ProviderFailure> { completedExplanation(stream.replace(frame, bad), "chosen") }
        }
    }

    @Test fun completedItemMayBeDeliveredSeparatelyButDisagreementFailsClosed() {
        val message = """{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"$text"}]}"""
        val stream = response.replace("""data: {"type":"response.completed","sequence_number":2""",
            """data: {"type":"response.output_item.done","sequence_number":2,"item":$message}

data: {"type":"response.completed","sequence_number":3""")
        assertEquals(text, completedExplanation(stream, "chosen"))
        assertEquals(text, completedExplanation(stream.replace("[$message]", "[]"), "chosen"))
        assertFailsWith<ProviderFailure> {
            completedExplanation(stream.replaceFirst(message, message.replace(text, "Different")), "chosen")
        }
    }
}
