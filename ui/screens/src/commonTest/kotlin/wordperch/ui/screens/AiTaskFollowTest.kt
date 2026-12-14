package wordperch.ui.screens

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import wordperch.client.KeyValueStore
import wordperch.client.ReaderProfile
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.study.AiTaskStatus
import wordperch.ui.tokens.Device
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private const val THREAD = """{"id":"t-1","title":"Who is Jory?","mode":"ask","book":"b-1","bookTitle":"The Harbor","createdAt":1,"updatedAt":2}"""

/** The indicator and Activity read the server's task stream for whoever is signed in (#211, #212). Synthetic tasks. */
class AiTaskFollowTest {
    private class Tasks(val path: String) {
        val asked = mutableListOf<String>()
        val engine = MockEngine { request ->
            val p = request.url.encodedPath
            asked += "${request.method.value} $p"
            val json = headersOf(HttpHeaders.ContentType, "application/json")
            val task = """{"id":"op-1","kind":"ask","status":"running","title":"Who is Jory?","startedAt":1,"cancellable":true}"""
            when (p) {
                path -> respond("""{"running":[$task],"recent":[]}""", HttpStatusCode.OK, json)
                "$path/events" -> respond("""{"type":"snapshot","tasks":[$task]}""" + "\n", HttpStatusCode.OK,
                    headersOf(HttpHeaders.ContentType, "application/x-ndjson"))
                "$path/op-1/cancel" -> respond(task.replace("\"running\"", "\"stopped\"").replace("true", "false"), HttpStatusCode.OK, json)
                "/api/v2/me/ai/threads" -> respond("""{"threads":[$THREAD]}""", HttpStatusCode.OK, json)
                "/api/v2/me/ai/threads/t-1" -> respond("""{"thread":$THREAD,"messages":[{"id":"m-1","thread":"t-1","role":"reader",
                    "parts":[{"type":"text","text":"Who is Jory?"}],"createdAt":1}]}""", HttpStatusCode.OK, json)
                "/api/v2/me/ai/models" -> respond("""{"accounts":[{"id":"account:claude","provider":"anthropic","label":"Claude",
                    "monogram":"C","costLine":"Uses your plan's limits","privacyLine":"Sent to Anthropic","models":[{"id":"m","label":"m"}]}],
                    "defaults":{"ask":{"account":"account:claude"}}}""", HttpStatusCode.OK, json)
                else -> respond("", HttpStatusCode.NotFound)
            }
        }
    }

    private class TasksPlatform(val tasks: Tasks, override val device: Device = Device.PHONE) : Platform {
        override val store = object : KeyValueStore {
            val map = hashMapOf("server" to "https://books.example")
            override fun get(key: String) = map[key]
            override fun put(key: String, value: String) { map[key] = value }
            override fun remove(key: String) { map.remove(key) }
        }
        override val deviceName = "Test"
        override fun openUrl(url: String) = Unit
        override fun client(server: String, cookies: StoredCookies) =
            WordPerchClient(server, cookies, engine = io.ktor.client.HttpClient(tasks.engine))
    }

    @Test fun aSignedInReaderFollowsTheirTasksAndStopReachesTheServer() = runTest {
        val tasks = Tasks("/api/v2/me/ai/tasks")
        val model = AppModel(TasksPlatform(tasks), backgroundScope)
        assertNull(model.aiActivity, "nothing to follow before sign-in")
        model.signedIn(ReaderProfile("reader-1", "Reader", "reader"))
        val feed = assertNotNull(model.aiActivity)
        assertEquals(listOf("op-1"), feed.tasks.first { it.isNotEmpty() }.map { it.id })
        feed.cancel("op-1")
        assertTrue("POST /api/v2/me/ai/tasks/op-1/cancel" in tasks.asked)
        assertEquals(AiTaskStatus.STOPPED, feed.tasks.value.single().status)
    }

    @Test fun aSignedInReaderChatsInTheirServersConversations() = runTest {
        val model = AppModel(TasksPlatform(Tasks("/api/v2/me/ai/tasks")), backgroundScope)
        assertNull(model.aiChats, "no conversations before sign-in")
        model.signedIn(ReaderProfile("reader-1", "Reader", "reader"))
        val chats = assertNotNull(model.aiChats)
        assertEquals(listOf("t-1"), chats.threads.first { it.isNotEmpty() }.map { it.id })
        assertEquals("account:claude", chats.models.first { it.accounts.isNotEmpty() }.defaults["ask"]?.account)
        assertEquals(listOf("m-1"), chats.messages("t-1").first { it.isNotEmpty() }.map { it.id })
        // Activity's Open goes to the task's conversation.
        assertNotNull(model.openAiThread).invoke(wordperch.study.AiTask("op-1", wordperch.study.AiTaskKind.ASK, AiTaskStatus.DONE,
            title = "Who is Jory?", book = "b-1", thread = "t-1", mode = "ask", startedAt = 1))
        assertEquals(Route.Chat(thread = "t-1", book = "b-1", mode = "ask"), model.route)
    }

    @Test fun signingOutStopsFollowing() = runTest {
        val model = AppModel(TasksPlatform(Tasks("/api/v2/me/ai/tasks")), backgroundScope)
        model.signedIn(ReaderProfile("reader-1", "Reader", "reader"))
        assertNotNull(model.aiActivity)
        model.signOut()
        // Sign-out finishes after the server call, off the test's clock.
        kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            kotlinx.coroutines.withTimeout(5_000) { while (model.aiActivity != null) kotlinx.coroutines.delay(10) }
        }
        assertNull(model.aiActivity)
        assertNull(model.aiChats)
    }
}
