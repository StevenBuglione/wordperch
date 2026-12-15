package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskStatus
import wordperch.study.AiTasks
import wordperch.study.AiThread
import wordperch.study.AiThreads
import wordperch.study.AiModel
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.IntelligenceState
import wordperch.study.ModelOption
import wordperch.server.intelligence.AiModelCatalog
import wordperch.study.AiThreadPage
import java.time.Duration
import wordperch.server.providers.AccountRoutes
import wordperch.plugin.api.AccountStatus
import wordperch.server.vault.CredentialVault
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.VaultKeys
import wordperch.study.AiSendResult

/**
 * Saved AI conversations (#211): threads, messages answered as tasks, search, Stop. They are answered by the reader's
 * own account only, here a stand-in OpenRouter route with a synthetic key and synthetic text.
 */
class AiThreadTest {
    @get:Rule val directory = TemporaryFolder()
    private val json = Json { ignoreUnknownKeys = true }

    private suspend inline fun <reified T> read(response: HttpResponse): T {
        val text = response.bodyAsText()
        assertEquals(HttpStatusCode.OK, response.status, text)
        return json.decodeFromString<T>(text)
    }

    /** The answer's words are the model's: a card titled with the question never says the question back (#211). */
    @Test fun anAnswerNeverRepeatsTheQuestionAsItsWords() {
        val answer = wordperch.server.assistant.AskAnswer("what the last chapter about", title = "what the last chapter about",
            facts = listOf("Mara walks home."), because = "She left the key with Jory.", written = true)
        val parts = wordperch.server.assistant.askParts(answer)
        val words = (parts.parts.first() as AiPart.Text).text
        assertEquals("• Mara walks home.\n\nShe left the key with Jory.", words)
        assertEquals("Mara walks home.", parts.line)
        val named = wordperch.server.assistant.askParts(answer.copy(title = "Mara"))
        assertEquals("Mara\n• Mara walks home.\n\nShe left the key with Jory.", (named.parts.first() as AiPart.Text).text)
    }

    @Test fun theModelSheetSaysWhatEachAccountCostsAndWhereTextGoes() {
        val free = AiModelCatalog.account(ModelOption("account:or", "vendor/model:free", "OpenRouter", "openrouter", listOf("ask"), billing = "metered"))
        assertEquals("Free · OpenRouter", free.label)
        assertEquals("No cost", free.costLine)
        assertEquals("Free models may keep what's sent", free.privacyLine)
        assertTrue(free.free)
        assertNull(free.account)
        assertEquals(AiModel("vendor/model:free", "vendor/model", free = true, section = "free"), free.models.single())
        val plan = AiModelCatalog.account(ModelOption("account:claude", "a-model", "Claude", "anthropic", listOf("ask"),
            status = "needs_sign_in", billing = "allowance"))
        assertEquals("Claude", plan.label)
        assertEquals("your plan", plan.account)
        assertEquals("Uses your plan's limits", plan.costLine)
        assertEquals("Sent to Anthropic under your account's settings", plan.privacyLine)
        assertEquals("Sign in again in Settings", plan.models.single().hint)
        val chosen = mapOf("words" to AiModelChoice("account:gone"))
        val models = AiModelCatalog.of(IntelligenceState(models = listOf(ModelOption("account:claude", "a-model", "Claude", "anthropic",
            listOf("ask"), billing = "allowance")), automaticModelId = "account:claude"), chosen)
        assertEquals(mapOf("ask" to "account:claude", "explain" to "account:claude", "words" to "account:claude"),
            models.defaults.mapValues { it.value.account }, "a pick that's no longer offered falls back")
        // This server's own model is never offered or made a default, even when "auto" would pick it.
        val local = ModelOption("local:fixture", "fixture", "Ollama", "local", listOf("ask"), billing = "local")
        val mixed = AiModelCatalog.of(IntelligenceState(models = listOf(local, ModelOption("account:claude", "a-model", "Claude",
            "anthropic", listOf("ask"), billing = "allowance")), automaticModelId = "local:fixture"), mapOf("ask" to AiModelChoice("local:fixture")))
        assertEquals(listOf("account:claude"), mixed.accounts.map { it.id })
        assertTrue(mixed.defaults.values.all { it.account == "account:claude" }, mixed.defaults.toString())
        assertEquals(AiModels(), AiModelCatalog.of(IntelligenceState(models = listOf(local), automaticModelId = "local:fixture"), emptyMap()))
    }

    @Test fun aThreadKeepsTheQuestionsAndAnswersAndEachAnswerIsATask() = testApplication {
        val root = directory.root.toPath()
        IntelligenceFixture(root).use { f -> coroutineScope {
            val origin = "https://books.test"
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"),
                true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "/app", root), setup, f.provider) }
            val reader = "$readerCookie=${f.reader}"
            val base = "/app/api/v2/me/ai/threads"
            suspend fun send(method: String, path: String, body: String? = null, session: String = reader): HttpResponse {
                val build: io.ktor.client.request.HttpRequestBuilder.() -> Unit = {
                    header(HttpHeaders.Cookie, session); header(HttpHeaders.Origin, origin)
                    if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
                }
                return when (method) {
                    "GET" -> client.get(path, build)
                    "PATCH" -> client.patch(path, build)
                    "DELETE" -> client.delete(path, build)
                    else -> client.post(path, build)
                }
            }
            val threads = f.store.aiThreads
            // The reader's own OpenRouter account, connected and allowed: the only kind of model a conversation uses.
            val router = StandInRouter()
            val vault = CredentialVault(f.store, { f.library.vaultKey })
            val openRouter = OpenRouterProvider(VaultKeys(vault), StandInRouter.ROUTE, router.base, Reconciliation(4, Duration.ofMillis(20)))
            val account = "account:openrouter"
            try {
                val thread = read<AiThread>(send("POST", base, """{"mode":"ask","book":"book"}"""))
                assertEquals("The key", thread.bookTitle)
                assertEquals("New conversation", thread.title)
                assertEquals("Ask", thread.preview)

                // A conversation needs one of the reader's accounts: this server's own model is never used or saved.
                assertNull(thread.choice)
                val unchosen = send("POST", "$base/${thread.id}/messages", """{"text":"Who has the iron key?","operationId":"${UUID.randomUUID()}"}""")
                assertEquals(HttpStatusCode.UnprocessableEntity, unchosen.status)
                assertTrue(unchosen.bodyAsText().contains("ai_model_required"))
                assertEquals(HttpStatusCode.UnprocessableEntity,
                    send("PATCH", "$base/${thread.id}", """{"choice":{"account":"${f.provider.choiceId}"}}""").status)
                assertEquals(0, read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.size)
                assertEquals(emptyList(), read<AiModels>(send("GET", "/app/api/v2/me/ai/models")).accounts, "this server's model isn't offered")

                // The model reasons, and OpenRouter returns its reasoning (#215).
                router.listing = StandInRouter.listing(StandInRouter.endpoint(
                    parameters = """"max_tokens","temperature","response_format","structured_outputs","reasoning""""))
                // The reader connects their OpenRouter account: a thread with no pick now shows and uses it.
                setup.active!!.accounts = AccountRoutes(listOf(AccountRoutes.openRouter(openRouter, StandInRouter.MODEL)))
                val signIn = openRouter.beginSignIn("one")
                assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(router.good)))
                f.store.transaction { db ->
                    wordperch.server.providers.SpendConsents.accept(db, "one", "openrouter", wordperch.study.ConsentChange(20_000, 200_000), 1_700_000_000)
                }
                assertEquals(account, read<AiThreadPage>(send("GET", "$base/${thread.id}")).thread.choice?.account)

                // A message is saved at once and answered in the background, as a task linked to the thread.
                val heard = async(start = CoroutineStart.UNDISPATCHED) {
                    withTimeout(10_000) { f.store.aiTasks.events("one").filterIsInstance<AiTaskEvent.Message>().first { it.message.role == AiRole.ASSISTANT } }
                }
                val operation = UUID.randomUUID().toString()
                val streamed = async(start = CoroutineStart.UNDISPATCHED) {
                    withTimeout(10_000) { f.store.aiTasks.events("one").filterIsInstance<AiTaskEvent.Text>().first { it.id == operation } }
                }
                val thought = async(start = CoroutineStart.UNDISPATCHED) {
                    withTimeout(10_000) { f.store.aiTasks.events("one").filterIsInstance<AiTaskEvent.Reasoning>().first { it.id == operation } }
                }
                val sent = read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                    """{"text":"Who has the iron key?","operationId":"$operation",
                    "context":[{"kind":"selection","label":"Selection · Chapter 1","quote":"the old iron key","locator":"c1.xhtml#10"}]}"""))
                assertEquals("the old iron key", sent.message.context.single().quote)
                assertEquals(operation, sent.message.id)
                assertEquals(listOf<AiPart>(AiPart.Text("Who has the iron key?")), sent.message.parts)
                assertEquals("Who has the iron key?", sent.thread.title, "a new thread takes its first question as its title")
                threads.settled(thread.id)
                assertEquals(thread.id, heard.await().message.thread)
                val page = read<AiThreadPage>(send("GET", "$base/${thread.id}"))
                assertEquals(listOf(AiRole.READER, AiRole.ASSISTANT), page.messages.map { it.role })
                val answer = page.messages.last()
                // OpenRouter answers a conversation in prose (#215): the model's words, streamed as they came, and the
                // passage its [1] cites, never a schema it has to follow.
                // The model's own reasoning comes first, only as OpenRouter returned it, then its words.
                assertEquals(listOf("reasoning", "text", "citation"), answer.parts.map { it::class.simpleName!!.lowercase() })
                val reasoning = answer.parts.first() as AiPart.Reasoning
                assertEquals("Passage 1 says who has the key.", reasoning.text)
                assertEquals(wordperch.study.AiReasoningSource.SUMMARY, reasoning.source)
                assertTrue(reasoning.seconds!! >= 1 && reasoning.startedAt != null)
                assertEquals(AiTaskEvent.Reasoning(operation, "Passage 1 says who has the key.", wordperch.study.AiReasoningSource.SUMMARY), thought.await())
                val said = (answer.parts[1] as AiPart.Text).text
                assertEquals("**Jory** has it. Mara left the old iron key with him beside the river [1], then walked home before the rain [1].", said)
                val cited = answer.parts.filterIsInstance<AiPart.Citation>().single()
                assertEquals(1, cited.n)
                assertEquals(1, cited.chapter)
                assertTrue(cited.quote!!.contains("iron key"), cited.quote)
                assertTrue(answer.parts.none { it is AiPart.Card || it is AiPart.Problem }, answer.parts.toString())
                assertTrue(streamed.await().delta.isNotEmpty(), "the answer streamed onto the task")
                assertTrue(router.sent.last().toString().let { "response_format" !in it && "cite the passage" in it })
                assertEquals(account, page.thread.choice?.account, "the default account answered, and is the thread's from now on")
                assertEquals("Ask · Jory has it. Mara left the old iron key with him beside the river, then walked home before the rain.",
                    page.thread.preview)
                assertNull(page.thread.liveTask)
                assertEquals(2, page.thread.messages)
                // The model ran, so the answer names its task, and the task names the thread and the message.
                assertEquals(operation, answer.task)
                assertEquals(account, answer.provider?.id)
                assertEquals("OpenRouter", answer.provider?.label)
                assertNotNull(answer.sent)
                val task = json.decodeFromString<AiTasks>(send("GET", "/app/api/v2/me/ai/tasks").bodyAsText()).recent.first { it.id == operation }
                assertEquals(thread.id, task.thread)
                assertEquals(operation, task.message)
                assertEquals(AiTaskStatus.DONE, task.status)

                // A retry of the same send is the same message, not a second question.
                assertEquals(operation, read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                    """{"text":"Who has the iron key?","operationId":"$operation"}""")).message.id)
                assertEquals(2, read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.size)

                // The model's answer comes back, never the question: a reply with nothing the passages back up, or that
                // isn't an answer at all, fails its task and says so (#211), rather than echo the reader's words as done.
                for (mode in listOf(StandInRouter.Completion.EMPTY_ANSWER, StandInRouter.Completion.UNGROUNDED)) {
                    router.nextCompletion(mode)
                    val attempt = UUID.randomUUID().toString()
                    read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                        """{"text":"Who has the iron key now?","operationId":"$attempt"}"""))
                    threads.settled(thread.id)
                    val reply = read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.last()
                    assertEquals(AiRole.ASSISTANT, reply.role, mode.name)
                    assertTrue(reply.parts.none { it is AiPart.Text }, "$mode: ${reply.parts}")
                    val problem = reply.parts.filterIsInstance<AiPart.Problem>().single()
                    assertEquals(listOf(AiPart.Reasoning::class, AiPart.Problem::class), reply.parts.map { it::class },
                        "$mode: what the model thought stays, before why no answer came")
                    val failed = json.decodeFromString<AiTasks>(send("GET", "/app/api/v2/me/ai/tasks").bodyAsText()).recent.first { it.id == attempt }
                    assertEquals(AiTaskStatus.FAILED, failed.status, mode.name)
                    assertEquals(problem.code, failed.problem)
                    assertEquals(thread.id, failed.thread)
                    assertEquals(attempt, reply.task)
                    assertEquals("ai_answer_empty", problem.code, mode.name)
                    assertEquals("The model didn't answer this time. Try again or pick another model.", problem.message)
                    assertTrue(problem.retryable)
                    assertTrue(failed.retryable)
                }

                // Search covers titles and what was said; another reader sees nothing; the TV sees its reader's.
                assertEquals(listOf(thread.id), read<AiThreads>(send("GET", "$base?q=iron")).threads.map { it.id })
                assertEquals(emptyList(), read<AiThreads>(send("GET", "$base?q=lighthouse")).threads)
                assertEquals(listOf(thread.id), read<AiThreads>(send("GET", "$base?book=book&mode=ask")).threads.map { it.id })
                val stranger = "$readerCookie=${f.other}"
                assertEquals(emptyList(), read<AiThreads>(send("GET", base, session = stranger)).threads)
                assertEquals(HttpStatusCode.NotFound, send("GET", "$base/${thread.id}", session = stranger).status)
                assertEquals(listOf(thread.id), read<AiThreads>(send("GET", "/app/api/v2/display/me/ai/threads",
                    session = "$displayCookie=${f.tv}")).threads.map { it.id })

                // One answer at a time; Stop ends it on the server and the thread says it was stopped.
                suspend fun streaming(before: Int) = withContext(Dispatchers.IO) {
                    withTimeout(10_000) { while (router.posts() <= before) kotlinx.coroutines.delay(10) }
                }
                router.stallNextCompletion()
                val posted = router.posts()
                val second = UUID.randomUUID().toString()
                val writing = read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                    """{"text":"And where is it now?","operationId":"$second"}"""))
                assertEquals(second, writing.thread.liveTask)
                assertEquals("Ask · writing", writing.thread.preview)
                streaming(posted)
                val busy = send("POST", "$base/${thread.id}/messages",
                    """{"text":"Hello?","operationId":"${UUID.randomUUID()}"}""")
                assertEquals(HttpStatusCode.Conflict, busy.status, busy.bodyAsText())
                assertEquals(HttpStatusCode.OK, send("POST", "$base/${thread.id}/stop").status)
                threads.settled(thread.id)
                assertTrue(withContext(Dispatchers.IO) { router.closed.await(10, TimeUnit.SECONDS) }, "Stop closed the stream")
                val stopped = read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.last()
                // What the model thought before the Stop stays (#215), then why the answer ended.
                assertEquals(listOf(AiPart.Reasoning::class, AiPart.Problem::class), stopped.parts.map { it::class })
                assertEquals("ai_task_stopped", (stopped.parts.last() as AiPart.Problem).code)
                assertEquals(AiTaskStatus.STOPPED, json.decodeFromString<AiTasks>(
                    send("GET", "/app/api/v2/me/ai/tasks").bodyAsText()).recent.first { it.id == second }.status)

                // Stop from Activity, on the answer's task, stops the answer the same way.
                router.stallNextCompletion()
                val before = router.posts()
                val third = UUID.randomUUID().toString()
                read<AiSendResult>(send("POST", "$base/${thread.id}/messages", """{"text":"Who lit the lantern?","operationId":"$third"}"""))
                streaming(before)
                assertEquals(HttpStatusCode.OK, send("POST", "/app/api/v2/me/ai/tasks/$third/cancel").status)
                threads.settled(thread.id)
                assertEquals("ai_task_stopped", (read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.last().parts.last() as AiPart.Problem).code)

                // A saved choice that isn't one of the reader's accounts now, such as this server's model from before or an
                // account they removed, reads as their default account, in the list, the page and the stream.
                for (stale in listOf(f.provider.choiceId, "account:gone")) {
                    f.store.transaction { db ->
                        db.prepareStatement("UPDATE ai_thread SET choice=? WHERE id=?").use {
                            it.setString(1, """{"account":"$stale"}"""); it.setString(2, thread.id); it.executeUpdate()
                        }
                    }
                    assertEquals(account, read<AiThreadPage>(send("GET", "$base/${thread.id}")).thread.choice?.account, stale)
                    assertEquals(account, read<AiThreads>(send("GET", base)).threads.single { it.id == thread.id }.choice?.account, stale)
                }

                // Renamed, pinned and archived; archived threads are listed apart.
                val renamed = read<AiThread>(send("PATCH", "$base/${thread.id}", """{"title":"The iron key","pinned":true,"archived":true}"""))
                assertEquals("The iron key", renamed.title)
                assertTrue(renamed.pinned && renamed.archived)
                assertEquals(emptyList(), read<AiThreads>(send("GET", base)).threads)
                assertEquals(listOf(thread.id), read<AiThreads>(send("GET", "$base?archived=true")).threads.map { it.id })

                // Explain asks about the selected passage: the model is sent the reader's words and the quote.
                val explain = read<AiThread>(send("POST", base, """{"mode":"explain","book":"book","choice":{"account":"$account"}}"""))
                router.sent.clear()
                read<AiSendResult>(send("POST", "$base/${explain.id}/messages",
                    """{"text":"Explain this passage","operationId":"${UUID.randomUUID()}",
                    "context":[{"kind":"selection","label":"Selection · Chapter 1","quote":"keep the lantern lit until morning"}]}"""))
                threads.settled(explain.id)
                val explained = read<AiThreadPage>(send("GET", "$base/${explain.id}")).messages.last()
                assertEquals(AiRole.ASSISTANT, explained.role)
                assertTrue(explained.parts.none { it is AiPart.Problem }, explained.parts.toString())
                assertTrue(router.sent.any { it.toString().contains("Explain this passage: “keep the lantern lit until morning”") },
                    router.sent.toString())
                assertTrue(read<AiThreadPage>(send("GET", "$base/${explain.id}")).thread.preview!!.startsWith("Explain · "))

                // The composer's model sheet lists the reader's accounts only, never this server's own model, and a mode's
                // default follows the reader's last pick.
                val sheet = read<AiModels>(send("GET", "/app/api/v2/me/ai/models"))
                val routed = sheet.accounts.single()
                assertEquals(account, routed.id)
                assertEquals("openrouter", routed.provider)
                assertEquals(account, sheet.defaults["words"]?.account, "with no pick yet, a mode defaults to the connected account")
                read<AiThread>(send("PATCH", "$base/${explain.id}", """{"choice":{"account":"$account","model":"${routed.models.single().id}"}}"""))
                assertEquals(AiModelChoice(account, routed.models.single().id), read<AiModels>(send("GET", "/app/api/v2/me/ai/models")).defaults["explain"])
                assertEquals(listOf(account), read<AiModels>(send("GET", "/app/api/v2/display/me/ai/models", session = "$displayCookie=${f.tv}"))
                    .accounts.map { it.id })

                // A mode a thread doesn't answer yet says so before saving anything.
                val recap = read<AiThread>(send("POST", base, """{"mode":"recap","book":"book"}"""))
                val refused = send("POST", "$base/${recap.id}/messages", """{"text":"Recap please","operationId":"${UUID.randomUUID()}"}""")
                assertEquals(HttpStatusCode.UnprocessableEntity, refused.status, refused.bodyAsText())
                assertEquals(0, read<AiThreadPage>(send("GET", "$base/${recap.id}")).messages.size)

                // Deleting a thread deletes its messages.
                assertEquals(HttpStatusCode.NoContent, send("DELETE", "$base/${thread.id}").status)
                assertEquals(HttpStatusCode.NotFound, send("GET", "$base/${thread.id}").status)
                assertEquals(HttpStatusCode.Forbidden, client.delete("$base/${recap.id}") {
                    header(HttpHeaders.Cookie, reader); header(HttpHeaders.Origin, "https://untrusted.test")
                }.status)
            } finally { setup.active?.close(); router.close() }
        } }
    }
}
