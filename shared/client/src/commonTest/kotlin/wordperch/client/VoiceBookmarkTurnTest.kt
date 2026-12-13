package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.*
import io.ktor.http.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlin.test.*
import wordperch.study.VoiceBookmarkGrant
import wordperch.study.VoiceBookmarkStart

class VoiceBookmarkTurnTest {
    private val place = ReaderBookmarkInput("one.xhtml", 15, "Only the reader has this text.")
    private val ticket = VoiceBookmarkGrant("c36db6fc-97bf-48c0-a887-b262cd74377a")
    private val mark = ReaderBookmark(ticket.operationId, "book", place.href, place.offset, place.excerpt)
    private val command = "Please add a bookmark here."

    @Test fun acceptsOnlyAnExplicitCompletedRequest() {
        for (phrase in listOf(command, "Please, add a book mark here!", "please add a bookmark here"))
            assertTrue(VoiceBookmarkTurn.command(phrase))
        for (phrase in listOf("", "Please add", "Please don't add a bookmark here.", "Do not $command",
            "$command Delete it.", command + command, "Please add a bookmark here in my other book",
            "Please send these notes.", "I already saved your bookmark."))
            assertFalse(VoiceBookmarkTurn.command(phrase), phrase)
    }

    @Test fun withdrawalIsSeparateFromSaveAndNeverMeansUndo() {
        for (text in listOf("Cancel", "Stop!", "Please cancel that.", "Never mind.", "Don’t add a bookmark here.")) {
            assertTrue(VoiceBookmarkTurn.withdrawal(text))
            assertFalse(VoiceBookmarkTurn.command(text))
        }
        for (text in listOf("Undo", "Cancel and $command", command, "Stop reading", "Do not stop", "Never", ""))
            assertFalse(VoiceBookmarkTurn.withdrawal(text))
    }

    @Test fun speechMustConfirmOnlyTheApprovedAction() {
        for (phrase in listOf("Your bookmark is saved.", "Done, your bookmark saved.", "Done, I’ve saved the bookmark.",
            "Sure, adding it now.Done, your bookmark saved.", "Bookmark added.", "Done, saved right here.",
            "I've bookmarked your place.", "Your bookmark's saved.", "I’ve saved your place.",
            "Your spot is saved.", "Saved your reading position.", "Done, I saved this spot for you."))
            assertTrue(VoiceBookmarkTurn.confirmation(phrase), phrase)
        for (phrase in listOf("", "Your bookmark is not saved.", "I can't add your bookmark.",
            "Bookmark saved?", "Bookmark saved. Bookmark saved.", "Sure, adding it now.",
            "Your bookmark could not be added.", "I saved the bookmark and deleted it.",
            "Saved 2 bookmarks", "I added a note.", "No bookmark saved.", "Saved it.", "Done.",
            "Done, I’ve saved the bookmark. Anything else?", "I didn't save your place.",
            "Your spot is saved, share the book.", "Saved your place?", "OKsaved your spot.",
            "Saved your spot in the next book.", "Saved your spot.\u200b", "Saved your password."))
            assertFalse(VoiceBookmarkTurn.confirmation(phrase), phrase)
    }

    @Test fun typographicPausesCannotHideExtraWordsOrChangeTheAction() {
        for (pause in listOf(" — ", "—", " – ", "\u00a0", "\u202f")) {
            val phrase = "Absolutely" + pause + "I’ve added a bookmark."
            assertTrue(VoiceBookmarkTurn.confirmation(phrase), phrase)
            for (unsafe in listOf("I’ve not added a bookmark.", "I’ll add a bookmark.", "Delete the bookmark.",
                "I’ve added a bookmark?", "I’ve added a bookmark？", "I’ve saved a bookmark. Try another.")) {
                assertFalse(VoiceBookmarkTurn.confirmation("Sure" + pause + unsafe), unsafe)
            }
            assertFalse(VoiceBookmarkTurn.command("Please" + pause + "add a bookmark here."))
        }
        for (control in listOf("\u202e", "\u200b", "\u2068", "\u0000", "\u2026", "\u061f")) {
            assertFalse(VoiceBookmarkTurn.confirmation("Done" + control + "I’ve saved a bookmark."))
        }
    }

    @Test fun manualRecoveryAfterTeardownIsSilentAndUndoCannotReplay() = runTest {
        withContext(Dispatchers.Default) {
            for (scenario in listOf("recovered", "wrong", "expired", "lost undo", "unexpected acknowledgment")) {
                lateinit var turn: VoiceBookmarkTurn
                val paths = mutableListOf<String>()
                val http = HttpClient(MockEngine { req ->
                    val path = req.url.encodedPath.substringAfterLast('/')
                    paths += path
                    if (path != "prepare") assertEquals(Json.encodeToString(ticket), req.body.toByteArray().decodeToString())
                    val headers = headersOf(HttpHeaders.ContentType, "application/json")
                    when (path) {
                        "prepare" -> respond(Json.encodeToString(ticket), headers = headers)
                        "commit" -> respond(Json.encodeToString(mark), headers = headers)
                        "cancel" -> respond("", HttpStatusCode.NoContent)
                        "receipt" -> {
                            if (paths.count { it == "receipt" } == 1) throw Error("Receipt lost")
                            assertFalse(turn.checkSaved())
                            if (scenario == "expired") respond("{}", HttpStatusCode.Conflict, headers)
                            else respond(Json.encodeToString(if (scenario == "wrong") mark.copy(offset = 999) else mark), headers = headers)
                        }
                        "undo" -> {
                            assertFalse(turn.undo())
                            if (scenario == "lost undo") throw Error("Receipt lost")
                            respond("", if (scenario == "unexpected acknowledgment") HttpStatusCode.OK else HttpStatusCode.NoContent)
                        }
                        else -> fail("Unexpected request")
                    }
                })
                try {
                    turn = VoiceBookmarkTurn(WordPerchClient("https://example.test", engine = http), "alice", "book", place)
                    assertTrue(turn.prepare())
                    assertFalse(turn.checkSaved())
                    assertFalse(turn.undo())
                    assertTrue(runCatching { turn.save(command) }.isFailure)
                    assertEquals(VoiceBookmarkTurn.Receipt.UNCONFIRMED, turn.receipt)
                    assertFalse(turn.undo())
                    val ok = scenario !in listOf("wrong", "expired")
                    assertEquals(ok, runCatching { turn.checkSaved() }.getOrDefault(false))
                    assertFalse(turn.acceptsReply("Bookmark saved."))
                    assertFalse(turn.checkSaved())
                    assertFalse(turn.prepare())
                    assertFalse(turn.save(command))
                    assertEquals(listOf("prepare", "commit", "receipt", "cancel", "receipt"), paths)
                    if (ok) {
                        assertEquals(VoiceBookmarkTurn.Receipt.VERIFIED, turn.receipt)
                        val removed = runCatching { turn.undo() }
                        if (scenario == "recovered") {
                            assertTrue(removed.getOrThrow())
                            assertEquals(VoiceBookmarkTurn.Receipt.REMOVED, turn.receipt)
                        } else {
                            assertTrue(removed.isFailure)
                            assertEquals(VoiceBookmarkTurn.Receipt.REMOVAL_UNKNOWN, turn.receipt)
                        }
                    } else assertEquals(VoiceBookmarkTurn.Receipt.UNAVAILABLE, turn.receipt)
                    assertFalse(turn.undo())
                    assertEquals(if (ok) 1 else 0, paths.count { it == "undo" })
                } finally { http.close() }
            }
        }
    }

    @Test fun onlyOneVerifiedReadbackCanPermitPlayback() = runTest {
        // MockEngine dispatches on a real clock. A virtual-time timeout can skip
        // directly to expiry before the simulated cancellation even reaches it.
        withContext(Dispatchers.Default) { verifyReadback() }
    }

    private suspend fun verifyReadback() {
        for (scenario in listOf("ok", "lost", "fetch", "mismatch", "stop", "interrupt", "wrong place", "changed",
                "missing", "negated", "denied", "stale", "bad excerpt", "stopped during recovery", "withdrawn")) {
            lateinit var turn: VoiceBookmarkTurn
            val requests = mutableListOf<String>()
            val http = HttpClient(MockEngine { req ->
                assertEquals(HttpMethod.Post, req.method)
                val path = req.url.encodedPath.removePrefix("/api/v2/books/book/intelligence/bookmark/")
                requests += path
                val payload = if (path == "prepare") Json.encodeToString(VoiceBookmarkStart("alice"))
                    else Json.encodeToString(ticket)
                assertEquals(payload, req.body.toByteArray().decodeToString())
                var status = HttpStatusCode.OK
                val body = when (path) {
                    "prepare" -> {
                        if (scenario == "stop") turn.stop()
                        Json.encodeToString(if (scenario == "mismatch") VoiceBookmarkGrant("id") else ticket)
                    }
                    "commit" -> {
                        if (scenario == "interrupt") turn.stop()
                        when (scenario) {
                            "fetch" -> throw Error("Dropped after commit")
                            "denied" -> status = HttpStatusCode.Forbidden
                            "lost", "stopped during recovery" -> status = HttpStatusCode.BadGateway
                        }
                        Json.encodeToString(if (scenario == "wrong place") mark.copy(offset = 0) else mark)
                    }
                    "receipt" -> {
                        if (scenario == "stopped during recovery") turn.stop()
                        if (scenario == "missing") status = HttpStatusCode.Conflict
                        Json.encodeToString(when (scenario) {
                            "changed" -> mark.copy(id = "different")
                            "bad excerpt" -> mark.copy(excerpt = "wrong")
                            "stale" -> mark.copy(bookId = "other")
                            else -> mark
                        })
                    }
                    "cancel" -> { status = HttpStatusCode.NoContent; "" }
                    else -> fail("Unexpected voice action $path")
                }
                respond(body, status, headersOf(HttpHeaders.ContentType, "application/json"))
            })
            turn = VoiceBookmarkTurn(WordPerchClient("https://example.test", engine = http), "alice", "book", place)
            assertFalse(turn.save(command))
            assertFalse(turn.withdraw("Cancel"))
            assertFalse(turn.acceptsReply("Your place is saved."))
            assertEquals(scenario !in setOf("stop", "mismatch"), turn.prepare())
            assertFalse(turn.prepare())
            if (scenario == "withdrawn") {
                assertTrue(turn.withdraw("Cancel"))
                assertFalse(turn.withdraw("Stop"))
                turn.cancelPending()
            }
            val verified = scenario in setOf("ok", "lost", "fetch")
            val result = runCatching { turn.save(if (scenario == "negated") "Don't $command" else command) }
            if (scenario in setOf("denied", "missing")) assertIs<ApiException>(result.exceptionOrNull())
            else assertEquals(verified, result.getOrThrow(), scenario)
            assertFalse(turn.save(command))
            assertFalse(turn.acceptsReply("Your place is not saved."))
            assertEquals(verified, turn.acceptsReply("Your place is saved."))
            assertFalse(turn.withdraw("Cancel"))
            assertFalse(turn.undo())
            turn.stop()
            turn.cancelPending()
            assertFalse(turn.acceptsReply("Bookmark saved."))
            assertEquals(when (scenario) {
                "mismatch" -> listOf("prepare")
                "stop", "negated", "withdrawn" -> listOf("prepare", "cancel")
                "denied", "interrupt", "wrong place" -> listOf("prepare", "commit", "cancel")
                "ok", "lost", "fetch" -> listOf("prepare", "commit", "receipt")
                else -> listOf("prepare", "commit", "receipt", "cancel")
            }, requests, scenario)
            http.close()
        }
    }
}
