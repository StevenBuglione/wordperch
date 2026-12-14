package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.client.BlockDescriptor
import wordperch.client.ReadingAck
import wordperch.client.ReadingReach
import wordperch.client.ReadingWriter
import wordperch.ui.screens.reader.ReadingReports
import wordperch.ui.screens.reader.ReadingTracker
import wordperch.ui.screens.reader.reachedTo
import wordperch.ui.screens.reader.searchable
import wordperch.ui.screens.reader.seenInList
import kotlin.test.Test
import kotlin.test.assertEquals

class ReadingTrackerTest {
    /** A server that keeps what it was told, and refuses as told. */
    private class Server : ReadingReports {
        val calls = ArrayList<String>()
        val refuse = ArrayDeque<String>()
        var epochs = 0
        override suspend fun start(href: String, offset: Int): ReadingWriter {
            calls += "start $href $offset"
            refuse.removeFirstOrNull()?.let { throw ApiException(409, it) }
            return ReadingWriter("e${++epochs}", 0, offset)
        }
        override suspend fun send(epoch: String, sequence: Int, end: Int, operationId: String): ReadingAck {
            calls += "send $epoch $sequence $end $operationId"
            refuse.removeFirstOrNull()?.let { throw ApiException(409, it) }
            return ReadingAck(sequence, end, 0)
        }
        override suspend fun stop(epoch: String) { calls += "stop $epoch" }
    }

    private var ids = 0
    private fun tracker(server: Server) = ReadingTracker(server) { "op${++ids}" }

    @Test
    fun readingOnReportsEachStretchOnceAndAMoveToAnotherChapterLetsTheOldWriterGo() = runTest {
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 900)
        t.step(); t.step()
        t.seen("c1", 500, 1_400)
        t.step(); t.step()
        t.seen("c2", 0, 300)
        t.step(); t.step()
        assertEquals(listOf("start c1 0", "send e1 1 900 op1", "send e1 2 1400 op2", "stop e1", "start c2 0", "send e2 1 300 op3"), server.calls)
    }

    @Test
    fun aChaptersFinalBatchGoesInBeforeTheNextChapterStarts() = runTest {
        // #181: scrolling on into Chapter 2 used to stop Chapter 1's writer with its last stretch unsent,
        // so the chapter's end was never confirmed and it never counted as read through.
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 900)
        t.step(); t.step()
        t.seen("c1", 500, 1_400)
        t.seen("c2", 0, 300)
        t.step(); t.step(); t.step()
        assertEquals(listOf("start c1 0", "send e1 1 900 op1", "send e1 2 1400 op2", "stop e1", "start c2 0", "send e2 1 300 op3"), server.calls)
    }

    @Test
    fun aFinalBatchTheServerTakesLaterStillGoesInAndAFlushSaysWhenAChapterIsIn() = runTest {
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 900)
        t.step(); t.step()
        t.seen("c1", 0, 1_400)
        t.seen("c2", 0, 300)
        server.refuse += "reading_batch_too_early"
        assertEquals(false, t.flush("c1"), "the end of Chapter 1 came too soon for the server")
        // Back in Chapter 1 before it was let go: it carries on with the same writer, and the next chapter waits.
        t.seen("c1", 1_000, 1_600)
        assertEquals(false, t.flush("c1"))
        assertEquals(true, t.flush("c1"))
        t.close()
        assertEquals(listOf("start c1 0", "send e1 1 900 op1", "send e1 2 1400 op2", "send e1 2 1400 op2", "send e1 3 1600 op3", "stop e1"),
            server.calls)
    }

    @Test
    fun tooEarlySendsTheSameBatchAgainAndAMovedPlaceStartsAgainFromWhatWasAccepted() = runTest {
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 900)
        t.step()
        server.refuse += "reading_batch_too_early"
        t.step(); t.step()
        t.seen("c1", 0, 1_800)
        server.refuse += "reading_revision_changed"
        t.step(); t.step(); t.step()
        assertEquals(listOf("start c1 0", "send e1 1 900 op1", "send e1 1 900 op1", "send e1 2 1800 op2", "start c1 900", "send e2 1 1800 op3"),
            server.calls)
    }

    @Test
    fun aLongStretchGoesInBatchesTheServerAcceptsAndNothingIsSentOffline() = runTest {
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 4_500)
        t.step(); t.step(); t.step(); t.step()
        assertEquals(listOf("start c1 0", "send e1 1 2000 op1", "send e1 2 4000 op2", "send e1 3 4500 op3"), server.calls)
        val quiet = Server()
        val offline = ReadingTracker(object : ReadingReports by quiet {
            override suspend fun start(href: String, offset: Int): ReadingWriter = throw IllegalStateException("offline")
        })
        offline.seen("c1", 0, 900)
        offline.step(); offline.step()
        assertEquals(emptyList(), quiet.calls)
    }

    @Test
    fun savingThePlaceSendsWhatWasReadFirstThenCarriesOnFromIt() = runTest {
        val server = Server()
        val t = tracker(server)
        t.seen("c1", 0, 900)
        t.step()
        t.seen("c1", 400, 1_300)
        t.beforeSave()
        t.afterSave()
        t.seen("c1", 900, 1_900)
        t.step()
        assertEquals(listOf("start c1 0", "send e1 1 1300 op1", "stop e1", "start c1 1300", "send e2 1 1900 op2"), server.calls)
    }

    private val blocks = listOf(
        BlockDescriptor("b0", "c1", 0, 0, 100, ""), BlockDescriptor("b1", "c1", 0, 100, 250, ""),
        BlockDescriptor("b2", "c2", 1, 0, 80, ""), BlockDescriptor("b3", "c2", 1, 80, 200, ""),
    )

    @Test
    fun whatAListHasOnScreenStopsAtTheLastWholeBlockOfTheTopSection() {
        // b1 at the top, b2 (the next chapter) whole below it, b3 cut off.
        assertEquals(Triple("c1", 100, 250), seenInList(blocks, listOf(Triple(1, -20, 300), Triple(2, 280, 200), Triple(3, 480, 900)), 1_000))
        // b2 at the top, cut off at the bottom: only the block scrolled past in its section would count, and there is none.
        assertEquals(null, seenInList(blocks, listOf(Triple(2, 0, 2_000)), 1_000))
        // b3 at the top, b2 just scrolled past.
        assertEquals(Triple("c2", 80, 200), seenInList(blocks, listOf(Triple(3, -10, 400)), 1_000))
    }

    @Test
    fun searchReadsOnlyWhatWasReadAndTheReadersPlaceWhenOffline() {
        assertEquals(listOf(100, 150, 30, 0), searchable(blocks, ReadingReach("c2", 30), place = 3))
        assertEquals(listOf(0, 0, 0, 0), searchable(blocks, ReadingReach(), place = 3))
        assertEquals(listOf(100, 150, 80, 120), searchable(blocks, ReadingReach("c2", 200, done = true), place = 0))
        assertEquals(listOf(100, 0, 0, 0), searchable(blocks, null, place = 1))
        // A quote can be shared only when it ends within what was read.
        assertEquals(true, reachedTo(blocks, ReadingReach("c2", 30), 3, "c2", 30))
        assertEquals(false, reachedTo(blocks, ReadingReach("c2", 30), 3, "c2", 31))
        assertEquals(true, reachedTo(blocks, ReadingReach("c2", 30), 3, "c1", 250))
    }
}
