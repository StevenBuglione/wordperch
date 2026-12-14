package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import wordperch.study.AiMessage
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiTaskEvent
import wordperch.study.AiThread
import wordperch.study.AiThreads
import wordperch.study.AiModelChoice
import wordperch.study.AiThreadChange
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModels
import wordperch.study.AiThreadPage
import wordperch.study.AiSend
import wordperch.study.AiSendResult
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The client's saved conversations (#211): the list, an open thread, sending, and answers from the stream. Synthetic. */
class AiConversationsTest {
    private val json = Json { classDiscriminator = "type"; encodeDefaults = false }
    private val headers = headersOf(HttpHeaders.ContentType, "application/json")
    private fun thread(id: String, at: Long, pinned: Boolean = false, live: String? = null) =
        AiThread(id, "Thread $id", "ask", book = "book", pinned = pinned, createdAt = at, updatedAt = at, liveTask = live)

    @Test fun anOpenThreadGetsItsAnswerFromTheStreamAndTheListStaysInOrder() = runTest {
        val sends = mutableListOf<AiSend>()
        val engine = MockEngine { request ->
            val path = request.url.encodedPath
            when {
                path == "/api/v2/me/ai/threads" && request.method == HttpMethod.Get ->
                    respond(json.encodeToString(AiThreads(listOf(thread("old", 1), thread("pinned", 0, pinned = true)))), HttpStatusCode.OK, headers)
                path == "/api/v2/me/ai/threads/old" ->
                    respond(json.encodeToString(AiThreadPage(thread("old", 1), emptyList())), HttpStatusCode.OK, headers)
                path == "/api/v2/me/ai/threads/old/messages" -> {
                    val send = json.decodeFromString<AiSend>(request.body.toByteArray().decodeToString())
                    sends += send
                    val message = AiMessage(send.operationId, "old", AiRole.READER, listOf(AiPart.Text(send.text)), createdAt = 5)
                    respond(json.encodeToString(AiSendResult(message, thread("old", 5, live = send.operationId), send.operationId)),
                        HttpStatusCode.OK, headers)
                }
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
        val client = WordPerchClient("https://library.test", engine = HttpClient(engine))
        val activity = AiActivity(client, backgroundScope)
        val chats = AiConversations(client, activity, backgroundScope, operation = { "00000000-0000-4000-8000-000000000001" })
        chats.refresh()
        assertEquals(listOf("pinned", "old"), chats.threads.value.map { it.id }, "pinned first")
        chats.open("old")
        val sent = chats.send("old", "Who has the iron key?", choice = AiModelChoice("account:claude", "opus"))
        assertEquals(AiSend("Who has the iron key?", "00000000-0000-4000-8000-000000000001", choice = AiModelChoice("account:claude", "opus")), sends.single())
        assertEquals("00000000-0000-4000-8000-000000000001", sent.task)
        assertEquals("00000000-0000-4000-8000-000000000001", chats.threads.value.first { it.id == "old" }.liveTask)

        // The answer arrives on the task stream; the same message twice is kept once.
        val answer = AiMessage("answer-1", "old", AiRole.ASSISTANT, listOf(AiPart.Text("Jory has it.")), task = sent.task, createdAt = 9)
        activity.apply(AiTaskEvent.Message(answer))
        activity.apply(AiTaskEvent.Message(answer))
        activity.apply(AiTaskEvent.Thread(thread("old", 9)))
        val page = chats.page("old").first { it != null && it.messages.size == 2 && it.thread.liveTask == null }!!
        assertEquals(listOf(AiRole.READER, AiRole.ASSISTANT), page.messages.map { it.role })
        assertEquals(listOf("pinned", "old"), chats.threads.value.map { it.id })

        // An archived thread leaves the list; a message for a thread that isn't open changes nothing here.
        chats.apply(AiTaskEvent.Thread(thread("old", 10).copy(archived = true)))
        assertEquals(listOf("pinned"), chats.threads.value.map { it.id })
        chats.apply(AiTaskEvent.Message(answer.copy(id = "elsewhere", thread = "other")))
        assertTrue(chats.page("other").first() == null)
    }

    @Test fun aNewThreadShowsItsFirstSendAndAReadThatCrossesASendKeepsIt() = runTest {
        var choice: AiModelChoice? = null
        val engine = MockEngine { request ->
            val path = request.url.encodedPath
            when {
                path == "/api/v2/me/ai/threads" && request.method == HttpMethod.Post ->
                    respond(json.encodeToString(thread("new", 1)), HttpStatusCode.OK, headers)
                path == "/api/v2/me/ai/models" -> respond(json.encodeToString(AiModels(
                    listOf(AiModelAccount("account:claude", "anthropic", "Claude", "C", costLine = "Uses your plan's limits",
                        privacyLine = "Sent to Anthropic", models = listOf(AiModel("opus", "Opus")))),
                    mapOf("ask" to AiModelChoice("account:claude")))), HttpStatusCode.OK, headers)
                // A read that began before the send: it doesn't have the reader's message yet.
                path == "/api/v2/me/ai/threads/new" && request.method == HttpMethod.Get ->
                    respond(json.encodeToString(AiThreadPage(thread("new", 1), emptyList())), HttpStatusCode.OK, headers)
                path == "/api/v2/me/ai/threads/new" -> {
                    choice = json.decodeFromString<AiThreadChange>(request.body.toByteArray().decodeToString()).choice
                    respond(json.encodeToString(thread("new", 2).copy(choice = choice)), HttpStatusCode.OK, headers)
                }
                path == "/api/v2/me/ai/threads/new/messages" -> {
                    val send = json.decodeFromString<AiSend>(request.body.toByteArray().decodeToString())
                    val message = AiMessage(send.operationId, "new", AiRole.READER, listOf(AiPart.Text(send.text)), createdAt = 5)
                    respond(json.encodeToString(AiSendResult(message, thread("new", 5, live = send.operationId), send.operationId)),
                        HttpStatusCode.OK, headers)
                }
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
        val client = WordPerchClient("https://library.test", engine = HttpClient(engine))
        val chats = AiConversations(client, AiActivity(client, backgroundScope), backgroundScope)
        assertEquals("account:claude", chats.refreshModels().defaults["ask"]?.account)
        chats.create("ask", "book")
        chats.send("new", "Who has the iron key?")
        assertEquals(1, chats.page("new").first()!!.messages.size, "a new thread shows its first send at once")
        chats.open("new")
        assertEquals(listOf("Who has the iron key?"), chats.page("new").first()!!.messages.map { (it.parts.single() as AiPart.Text).text },
            "a read that crossed the send keeps the reader's message")
        chats.choose("new", AiModelChoice("account:claude", "opus"))
        assertEquals(AiModelChoice("account:claude", "opus"), choice)
        assertEquals(AiModelChoice("account:claude", "opus"), chats.models.value.defaults["ask"], "a pick becomes the mode's default")
    }
}
