package wordperch.ui.screens.notebook

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.client.ReaderNoteInput
import wordperch.client.WordPerchClient
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** A flashcard or note offered on two study screens, or saved again after a lost reply, stays one note. */
class NoteSavesTest {
    private val card = ReaderNoteInput("ch2.xhtml", 40, 64, "The tide bell rang twice.",
        "Question: Why did the bell ring?\nAnswer: The tide had turned.\n\n#flashcard", 2)

    private class Server(var fail: Boolean = false, var hold: CompletableDeferred<Unit>? = null) {
        val ids = ArrayList<String>()
        val client = WordPerchClient("https://books.example", engine = HttpClient(MockEngine { request ->
            val id = Json.parseToJsonElement((request.body as TextContent).text).jsonObject["id"]!!.jsonPrimitive.content
            ids += id
            hold?.await()
            if (fail) respond("", HttpStatusCode.BadGateway)
            else respond("""{"id":"$id","bookId":"book","href":"ch2.xhtml","start":40,"end":64,"quote":"The tide bell rang twice.",
                "body":"","visibility":"private","revision":1,"createdAt":1,"updatedAt":1}""", HttpStatusCode.OK,
                headersOf(HttpHeaders.ContentType, "application/json"))
        }))
    }

    @Test fun theSameCardFromTheFeedbackAndResultsScreensIsSavedOnce() = runTest {
        val saves = NoteSaves()
        val server = Server()
        val feedback = saves.key("server.reader", "book", card)
        val results = saves.key("server.reader", "book", card.copy())
        assertEquals(feedback, results)
        assertTrue(saves.save(server.client, feedback, "book", card))
        assertFalse(saves.save(server.client, results, "book", card))
        assertEquals(1, server.ids.size)
        assertTrue(results in saves.saved)
    }

    @Test fun aRetryAfterALostReplyReusesTheIdAndADoubleTapSendsNothing() = runTest {
        val saves = NoteSaves()
        val server = Server(fail = true)
        val key = saves.key("server.reader", "book", card)
        assertFailsWith<Exception> { saves.save(server.client, key, "book", card) }
        assertFalse(key in saves.saved)
        assertFalse(key in saves.working)
        server.fail = false
        val gate = CompletableDeferred<Unit>()
        server.hold = gate
        val first = async { saves.save(server.client, key, "book", card) }
        testScheduler.advanceUntilIdle()
        assertTrue(key in saves.working)
        assertFalse(saves.save(server.client, key, "book", card))
        gate.complete(Unit)
        assertTrue(first.await())
        assertEquals(2, server.ids.size)
        assertEquals(1, server.ids.distinct().size)
    }

    @Test fun anotherCardReaderOrPassageGetsItsOwnNote() {
        val saves = NoteSaves()
        val key = saves.key("server.reader", "book", card)
        val others = listOf(
            saves.key("server.another", "book", card),
            saves.key("server.reader", "other", card),
            saves.key("server.reader", "book", card.copy(start = 41)),
            saves.key("server.reader", "book", card.copy(body = card.body.replace("turned", "risen"))),
        )
        assertTrue(others.none { it == key })
        assertTrue(others.map(saves::id).toSet().size == others.size)
        assertNotEquals(saves.id(key), saves.id(others.first()))
        assertEquals(saves.id(key), saves.id(key))
    }
}
