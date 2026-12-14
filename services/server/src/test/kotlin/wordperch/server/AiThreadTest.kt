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
import wordperch.study.AiThreadPage
import wordperch.study.AiSendResult

/** Saved AI conversations (#211): threads, messages answered as tasks, search, Stop. A stand-in model and synthetic text. */
class AiThreadTest {
    @get:Rule val directory = TemporaryFolder()
    private val json = Json { ignoreUnknownKeys = true }

    private suspend inline fun <reified T> read(response: HttpResponse): T {
        val text = response.bodyAsText()
        assertEquals(HttpStatusCode.OK, response.status, text)
        return json.decodeFromString<T>(text)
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
            try {
                val thread = read<AiThread>(send("POST", base, """{"mode":"ask","book":"book"}"""))
                assertEquals("The key", thread.bookTitle)
                assertEquals("New conversation", thread.title)
                assertEquals("Ask", thread.preview)

                // A message is saved at once and answered in the background, as a task linked to the thread.
                f.reply = """{"title":"Jory has the iron key","facts":["Mara left the iron key with Jory."],"followUps":["Where is Mara now?"]}"""
                val heard = async(start = CoroutineStart.UNDISPATCHED) {
                    withTimeout(10_000) { f.store.aiTasks.events("one").filterIsInstance<AiTaskEvent.Message>().first { it.message.role == AiRole.ASSISTANT } }
                }
                val operation = UUID.randomUUID().toString()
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
                assertTrue(answer.parts.first() is AiPart.Text, answer.parts.toString())
                assertEquals("ask", (answer.parts.single { it is AiPart.Card } as AiPart.Card).kind)
                val said = (answer.parts.first() as AiPart.Text).text
                assertTrue(said.endsWith("\n• Mara left the iron key with Jory."), said)
                assertEquals(AiPart.FollowUps(listOf("Where is Mara now?")), answer.parts.last())
                assertEquals("Ask · " + said.lineSequence().first(), page.thread.preview)
                assertNull(page.thread.liveTask)
                assertEquals(2, page.thread.messages)
                // The model ran, so the answer names its task, and the task names the thread and the message.
                assertEquals(operation, answer.task)
                assertEquals("Home Library", answer.provider?.label)
                assertNotNull(answer.sent)
                val task = json.decodeFromString<AiTasks>(send("GET", "/app/api/v2/me/ai/tasks").bodyAsText()).recent.first { it.id == operation }
                assertEquals(thread.id, task.thread)
                assertEquals(operation, task.message)
                assertEquals(AiTaskStatus.DONE, task.status)

                // A retry of the same send is the same message, not a second question.
                assertEquals(operation, read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                    """{"text":"Who has the iron key?","operationId":"$operation"}""")).message.id)
                assertEquals(2, read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.size)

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
                val waiting = CountDownLatch(1)
                val calling = CountDownLatch(1)
                f.onChat = { calling.countDown(); waiting.await(10, TimeUnit.SECONDS) }
                val second = UUID.randomUUID().toString()
                val writing = read<AiSendResult>(send("POST", "$base/${thread.id}/messages",
                    """{"text":"And where is it now?","operationId":"$second"}"""))
                assertEquals(second, writing.thread.liveTask)
                assertEquals("Ask · writing", writing.thread.preview)
                assertTrue(withContext(Dispatchers.IO) { calling.await(10, TimeUnit.SECONDS) }, "the stand-in model was called")
                val busy = send("POST", "$base/${thread.id}/messages",
                    """{"text":"Hello?","operationId":"${UUID.randomUUID()}"}""")
                assertEquals(HttpStatusCode.Conflict, busy.status, busy.bodyAsText())
                assertEquals(HttpStatusCode.OK, send("POST", "$base/${thread.id}/stop").status)
                waiting.countDown()
                threads.settled(thread.id)
                val stopped = read<AiThreadPage>(send("GET", "$base/${thread.id}")).messages.last()
                assertEquals("ai_task_stopped", (stopped.parts.single() as AiPart.Problem).code)
                assertEquals(AiTaskStatus.STOPPED, json.decodeFromString<AiTasks>(
                    send("GET", "/app/api/v2/me/ai/tasks").bodyAsText()).recent.first { it.id == second }.status)
                f.onChat = {}

                // Renamed, pinned and archived; archived threads are listed apart.
                val renamed = read<AiThread>(send("PATCH", "$base/${thread.id}", """{"title":"The iron key","pinned":true,"archived":true}"""))
                assertEquals("The iron key", renamed.title)
                assertTrue(renamed.pinned && renamed.archived)
                assertEquals(emptyList(), read<AiThreads>(send("GET", base)).threads)
                assertEquals(listOf(thread.id), read<AiThreads>(send("GET", "$base?archived=true")).threads.map { it.id })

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
            } finally { setup.active?.close() }
        } }
    }
}
