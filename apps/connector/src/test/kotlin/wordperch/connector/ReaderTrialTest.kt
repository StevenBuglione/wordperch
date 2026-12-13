package wordperch.connector

import wordperch.study.providers.textOnly
import wordperch.study.providers.AccountAction
import wordperch.study.providers.AccountCommand
import wordperch.study.providers.Provider
import kotlin.test.*
import kotlinx.serialization.json.Json
import wordperch.intelligence.*

class ReaderTrialTest {
    private val key = DeviceKey.generate()
    private var link = Binding("http://127.0.0.1:8785", "install", "reader", "computer", key.publicKey)
    private val operation = java.util.UUID.randomUUID().toString()
    private val account = Account(link, Route.CHATGPT)
    private val vault = TestVault()
    private var kind = PlanTrial.live
    private var clock = 10L
    private val record = Connection(Registration("client", "subject"), Session("secret-value", 600, plan = true))
    private var choices = listOf(Choice("provider-slug", "Sample A", textOnly))
    private var calls = 0
    private var challenge = nonce()
    private var release = true
    private val events = mutableListOf<String>()
    private lateinit var task: PendingTask
    private fun post(event: RuntimeEvent): RuntimeReply {
        assertEquals(challenge, event.challenge)
        assertTrue(DeviceKey.verifies(key.publicKey, event.statement(link), event.signature))
        assertFalse(Json.encodeToString(event).contains("secret-value"))
        assertFalse(Json.encodeToString(event).contains("provider-slug"))
        challenge = nonce()
        events.add(event.action)
        when (event.action) {
            "catalog" -> {
                val menu = Json.decodeFromString<Map<String, String>>(event.result)
                assertEquals("Sample A", menu.values.single())
                task = PendingTask("request", link.fingerprint(), "Reader", "session", Qualification.recipe,
                    menu.keys.single(), "openai", "chatgpt-plan", event.plan, Qualification.fixtureText, kind, clock + 90, nonce())
                if (NoteTrial.supported(kind)) task = task.copy(id = java.util.UUID.randomUUID().toString(),
                    recipe = NoteTrial.recipe, session = nonce(), context = nonce(), expires = clock + 70)
                if (kind == PassagePlan.kind) task = task.copy(id = operation, session = nonce(), context = nonce(),
                    recipe = PassagePlan.recipe, passage = "Elin handed the blue atlas to Rowan.", expires = clock + 70)
                return RuntimeReply("listed", challenge)
            }
            "poll" -> return RuntimeReply("ready", challenge, task = task)
            "claim" -> return RuntimeReply("claimed", challenge, dispatch = task.fingerprint())
            "dispatch" -> return RuntimeReply("dispatch", challenge, dispatch = if (release) task.fingerprint() else null)
            "decline" -> return RuntimeReply("declined", challenge)
            "limit", "failed", "changed" -> return RuntimeReply(event.action, challenge)
            else -> error("Unexpected publication")
        }
    }
    private fun setup(): ReaderTrial {
        vault.save(account, record)
        val runtime = Runtime(key, link, challenge, ::post) { clock }
        return ReaderTrial(runtime, kind, vault, account, { choices }) { clock }.also { it.announce() }
    }
    private fun unexpected(token: String, body: String): String = fail("Unapproved exchange")

    @Test fun personalApprovalIsBoundToOneOperationReaderAndSavedModel() {
        kind = PassagePlan.kind
        val reader = "profile"
        link = link.copy(reader = digest("reader", link.installation, reader))
        val local = personalAccount(personalScope(link.origin, reader), AccountCommand(
            reader, Provider.CHATGPT, AccountAction.STATUS, 2))
        val saved = record.copy(preferred = PreferredModel(choices.single()))
        vault.save(local, saved)
        fun start(id: String = reader, slot: String = local.slot) = ReaderTrial(
            Runtime(key, link, challenge, ::post) { clock }, kind, vault, local, { choices },
            PersonalSelection(id, slot, operation, saved.revision, requireNotNull(saved.preferred))) { clock }
        assertFailsWith<IllegalArgumentException> { start("another") }
        assertFailsWith<IllegalArgumentException> { start(slot = nonce()) }
        val trial = start()
        trial.announce()
        val original = task
        for (wrong in listOf(original.copy(id = java.util.UUID.randomUUID().toString()),
                original.copy(initiator = "TV"), original.copy(billing = "api"), original.copy(passage = "short"),
                original.copy(recipe = NoteTrial.recipe), original.copy(model = nonce()))) {
            task = wrong
            assertFailsWith<IllegalArgumentException> { trial.review({ _, _ -> fail() }, ::unexpected) }
        }
        task = original
        assertFailsWith<ProviderFailure> {
            trial.review({ _, _ ->
                vault.save(local, saved.copy(preferred = null, revision = nonce()))
                true
            }, ::unexpected)
        }
        assertEquals("changed", events.last())
        assertFalse("claim" in events || "dispatch" in events)
        assertFailsWith<IllegalStateException> { trial.review({ _, _ -> true }, ::unexpected) }
    }

    @Test fun personalResponseRequiresAnExactPlainTextQuoteAndNoGeneratedControls() {
        val excerpt = "Elin handed the blue atlas to Rowan."
        val valid = """{"meaning":"Elin passed the blue atlas to Rowan.","evidence":"the blue atlas"}"""
        assertNotNull(PassagePlan.answer(valid, excerpt))
        for (bad in listOf(valid.replace("blue atlas", "green atlas"), valid.replace("passed", "<button>"),
            valid.dropLast(1) + ""","action":"delete"}""", valid + valid, valid.replace("passed", "https://example.org")))
            assertNull(PassagePlan.answer(bad, excerpt))
    }

    @Test fun noTextSupportCannotBeListedOrSilentlyLostDuringApproval() {
        val withdrawn = Choice("provider-slug", "Sample A")
        val eligible = choices.single()
        choices = listOf(withdrawn)
        assertFailsWith<IllegalArgumentException> { setup() }
        assertTrue(events.isEmpty())
        choices = listOf(Choice("image-only", "Not eligible"), eligible)
        val trial = setup()
        assertFailsWith<ProviderFailure> {
            trial.poll({ choices = listOf(withdrawn); true }, ::unexpected)
        }
        assertEquals(listOf("catalog", "poll", "claim", "changed"), events)
    }

    @Test fun declineConsumesRequestAndDoesNotRefreshOrDispatch() {
        val trial = setup()
        assertTrue(trial.poll({ false }, ::unexpected))
        assertFailsWith<IllegalStateException> { trial.poll({ true }, ::unexpected) }
        assertEquals(listOf("catalog", "poll", "decline"), events)
    }

    @Test fun cannotSwapReaderPassageAccountModelOrBilling() {
        val trial = setup()
        val first = task
        for (invalid in listOf(first.copy(initiator = "TV"), first.copy(passage = "Other"),
            first.copy(binding = nonce()), first.copy(billing = "credits"), first.copy(revision = nonce()),
            first.copy(context = PlanTrial.fixture), first.copy(model = "provider-slug"), first.copy(expires = clock))) {
            task = invalid
            assertFailsWith<IllegalArgumentException> { trial.poll({ fail("Unexpected approval") }, ::unexpected) }
        }
        assertTrue(events.all { it == "catalog" || it == "poll" })
    }

    @Test fun catalogChangeDuringConsentCancelsBeforeDispatch() {
        val trial = setup()
        assertFailsWith<ProviderFailure> {
            trial.poll({ choices = listOf(Choice("provider-slug", "Another name", textOnly)); true }, ::unexpected)
        }
        assertEquals(listOf("catalog", "poll", "claim", "changed"), events)
    }

    @Test fun changedCredentialAfterConsentCannotUseAnotherSession() {
        val trial = setup()
        assertFailsWith<ProviderFailure> {
            trial.poll({ vault.save(account, record.copy(revision = nonce())); true }, ::unexpected)
        }
        assertEquals(listOf("catalog", "poll", "changed"), events)
    }

    @Test fun expiryAfterConsentPreventsClaim() {
        val trial = setup()
        assertFailsWith<ProviderFailure> { trial.poll({ clock += 90; true }, ::unexpected) }
        assertEquals(listOf("catalog", "poll", "changed"), events)
    }

    @Test fun missingDispatchProofStopsExchange() {
        val trial = setup()
        release = false
        assertFailsWith<IllegalStateException> { trial.poll({ true }, ::unexpected) }
        assertEquals(listOf("catalog", "poll", "claim", "dispatch", "failed"), events)
    }

    @Test fun noteApprovalCannotBeSubstitutedOrReuseTheOrdinaryTrial() {
        kind = NoteTrial.live
        val trial = setup()
        val original = task
        for (invalid in listOf(task.copy(initiator = "TV"), task.copy(billing = "none"),
            task.copy(passage = task.passage + " Extra text."), task.copy(context = "household"),
            task.copy(recipe = Qualification.recipe), task.copy(revision = nonce()), task.copy(model = nonce()),
            task.copy(destination = "notes-sample"), task.copy(expires = clock + 71))) {
            task = invalid
            assertFailsWith<IllegalArgumentException> { trial.poll({ fail("Untrusted approval") }, ::unexpected) }
        }
        task = original
        val decision = LocalDecision { clock }
        assertFailsWith<IllegalArgumentException> { decision.request(choices.single(), task) { fail() } }
        val error = assertFailsWith<ProviderFailure> {
            trial.review({ selected, pending ->
                decision.note(kind, selected, pending) {
                    assertTrue(it.live)
                    assertEquals("Sample A", it.model)
                    assertEquals(Qualification.fixtureText, it.passage)
                    assertTrue(decision.answer(it.id, true))
                }
            }) { token, packet ->
                assertEquals("secret-value", token)
                assertEquals("dispatch", events.last())
                assertTrue(Qualification.fixtureText in packet)
                assertFalse(task.context in packet || task.binding in packet || task.model in packet)
                calls++
                throw ProviderFailure(Problem.LIMIT)
            }
        }
        assertEquals(Problem.LIMIT, error.problem)
        assertEquals(listOf("claim", "dispatch", "limit"), events.takeLast(3))
        assertFailsWith<IllegalStateException> { trial.poll({ true }, ::unexpected) }
        assertEquals(1, calls)
    }

    @Test fun lostReplyAfterApprovedNotesDispatchNeverRetriesOrLeaksTheRequest() {
        kind = NoteTrial.live
        val trial = setup()
        val failure = assertFailsWith<ProviderFailure> {
            trial.poll({ it == choices.single() }) { _, packet ->
                calls++
                assertTrue(Qualification.fixtureText in packet)
                throw java.io.IOException("lost response with secret-value")
            }
        }
        assertEquals(Problem.NETWORK, failure.problem)
        assertFalse("secret-value" in failure.toString())
        assertFailsWith<IllegalStateException> { trial.poll({ true }, ::unexpected) }
        assertEquals(1, calls)
        assertEquals(listOf("catalog", "poll", "claim", "dispatch", "failed"), events)
    }

    @Test fun noFallbackOrRetryAfterLimit() {
        val trial = setup()
        val failure = assertFailsWith<ProviderFailure> {
            trial.poll({ it == choices.single() }) { token, body ->
                assertEquals("secret-value", token)
                assertTrue(body.contains("provider-slug"))
                calls++
                throw ProviderFailure(Problem.LIMIT)
            }
        }
        assertEquals(Problem.LIMIT, failure.problem)
        assertFailsWith<IllegalStateException> { trial.poll({ true }, ::unexpected) }
        assertEquals(1, calls)
        assertEquals(listOf("catalog", "poll", "claim", "dispatch", "limit"), events)
    }
}
