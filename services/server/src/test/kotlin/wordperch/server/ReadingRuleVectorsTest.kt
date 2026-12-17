package wordperch.server

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.ProgressLocator
import wordperch.server.content.COMIC_TEXT_VERSION
import wordperch.server.install.Store
import wordperch.server.library.KavitaProgress
import wordperch.server.library.ReadPlace
import wordperch.server.library.ReaderFailure
import wordperch.server.library.anchorOffset
import wordperch.server.library.furthestPlace
import wordperch.server.library.installSource
import wordperch.server.library.kavitaPlace
import wordperch.server.library.kavitaPlaceFrom
import wordperch.server.library.kavitaTime
import wordperch.server.library.latestPlace
import wordperch.server.library.ourPlace
import wordperch.server.library.sectionHrefs
import wordperch.server.reading.ChapterCompleteInput
import wordperch.server.reading.Checkpoint
import wordperch.server.reading.CheckpointRequest
import wordperch.server.reading.CheckpointWrite
import wordperch.server.reading.CompletedChapter
import wordperch.server.reading.EvidenceWriter
import wordperch.server.reading.ReadingBatch
import wordperch.server.reading.ReadingReach
import wordperch.server.reading.ReadingStatsStore
import wordperch.server.reading.ReadingWriterInput
import wordperch.server.reading.SharedAccess
import wordperch.server.reading.SharedCommand
import wordperch.server.reading.changeShared
import wordperch.server.reading.checkpoint
import wordperch.server.reading.checkpointPreconditions
import wordperch.server.reading.completeChapter
import wordperch.server.reading.completedChapters
import wordperch.server.reading.confirmedReach
import wordperch.server.reading.countReadToPlace
import wordperch.server.reading.deviceLabel
import wordperch.server.reading.openedCheckpoint
import wordperch.server.reading.placeAhead
import wordperch.server.reading.readThrough
import wordperch.server.reading.readingDwell
import wordperch.server.reading.saveCheckpoint
import wordperch.server.reading.view
import java.nio.file.Files
import java.nio.file.Path
import java.sql.Connection
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The reading rules' golden vectors (#265), `tests/fixtures/reading-rules/`: what the Kotlin server answers for the
 * reach and its spoiler fence, the evidence writer and its dwell, checkpoint saves and preconditions, Kavita's place,
 * chapter completion and shared reading's commands. Each case seeds a scratch database, asks the real Kotlin code and
 * rolls back. The Rust server's `wordperch-domain` reads the same files and must answer alike.
 *
 * This test fails when a committed file is not what Kotlin answers now. To write them again, run it with
 * `-Pwordperch.test.writeReadingRules=true`, then run `tools/dev/cargo nextest run -p wordperch-domain`.
 */
class ReadingRuleVectorsTest {
    @get:Rule val folder = TemporaryFolder()

    private val directory = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/reading-rules")
    private val write = System.getProperty("wordperch.test.writeReadingRules") == "true"
    private val store by lazy {
        val root = folder.root.toPath()
        Store(root.resolve("state"), root.resolve("assets")).also { store ->
            store.transaction { db ->
                val source = installSource(db, 1, "https://fixture.test", null)
                db.createStatement().use {
                    it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                    it.addBook("book", "${source.id}", 1)
                    it.execute("INSERT INTO reading_edition VALUES('other','book','other','text-v1')")
                    it.execute("INSERT INTO reading_resource VALUES('other','c1.xhtml','Elsewhere.','h')")
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,'ada',?)").use {
                    it.setBytes(1, PHONE); it.setLong(2, Long.MAX_VALUE / 2); it.executeUpdate()
                }
            }
        }
    }

    @Test fun reach() = check("reach.json", ReachVectors().build())
    @Test fun evidence() = check("evidence.json", EvidenceVectors().build())
    @Test fun checkpoints() = check("checkpoint.json", CheckpointVectors().build())
    @Test fun kavitaPlaces() = check("kavita-place.json", KavitaVectors().build())
    @Test fun chapters() = check("chapters.json", ChapterVectors().build())
    @Test fun shared() = check("shared.json", SharedVectors().build())

    @OptIn(ExperimentalSerializationApi::class)
    private fun check(name: String, vectors: JsonObject) {
        val text = Json { prettyPrint = true; prettyPrintIndent = "  " }.encodeToString(JsonObject.serializer(), vectors) + "\n"
        val file = directory.resolve(name)
        if (write) {
            Files.createDirectories(directory)
            Files.writeString(file, text)
        }
        assertTrue(Files.exists(file) && Files.readString(file) == text,
            "tests/fixtures/reading-rules/$name is not what Kotlin answers now: run this test with -Pwordperch.test.writeReadingRules=true")
    }

    private class Rollback(val value: Any?) : RuntimeException(null, null, false, false)

    /** Runs [action] on a scratch transaction that is always rolled back. */
    @Suppress("UNCHECKED_CAST")
    private fun <T> scratch(action: (Connection) -> T): T = try {
        store.transaction { db -> throw Rollback(action(db)) }
    } catch (done: Rollback) {
        done.value as T
    }

    private fun Connection.exec(sql: String, vararg values: Any?) = prepareStatement(sql).use { statement ->
        values.forEachIndexed { i, value ->
            when (value) {
                null -> statement.setObject(i + 1, null)
                is ByteArray -> statement.setBytes(i + 1, value)
                is Long -> statement.setLong(i + 1, value)
                is Int -> statement.setInt(i + 1, value)
                else -> statement.setString(i + 1, value.toString())
            }
        }
        statement.executeUpdate()
    }

    /** One section of a scratch edition: its text and where its reading blocks end (null: it has none). */
    private data class Section(val href: String, val text: String, val end: Int? = text.length)
    private data class Range(val href: String, val start: Int, val end: Int)

    private fun Connection.edition(sections: List<Section>, ranges: List<Range> = emptyList(), version: String = "text-v1") {
        exec("INSERT INTO reading_edition VALUES('edition','book','hash',?)", version)
        sections.forEachIndexed { n, s ->
            exec("INSERT INTO reading_resource VALUES('edition',?,?,'h')", s.href, s.text)
            if (s.end != null) exec("INSERT INTO reading_block VALUES('edition',?,?,?,0,?,'h')", "b$n", s.href, n, s.end)
        }
        for (r in ranges) exec("INSERT INTO confirmed_reading_range VALUES('ada','edition',?,?,?)", r.href, r.start, r.end)
    }

    private fun Connection.place(href: String, offset: Int, revision: Int = 1, savedAt: Long = 0, savedBy: String? = null) =
        exec("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by) VALUES('ada','edition',?,?,?,?,?)",
            href, offset, revision, savedAt, savedBy)

    private fun Connection.ranges(): JsonArray = prepareStatement(
        "SELECT href,start_utf16,end_utf16 FROM confirmed_reading_range WHERE principal_id='ada' AND edition_id='edition' ORDER BY href,start_utf16",
    ).use { st ->
        st.executeQuery().use { rows ->
            buildJsonArray { while (rows.next()) add(range(Range(rows.getString(1), rows.getInt(2), rows.getInt(3)))) }
        }
    }

    private fun section(s: Section) = buildJsonObject { put("href", s.href); put("text", s.text); put("end", s.end) }
    private fun range(r: Range) = buildJsonObject { put("href", r.href); put("start", r.start); put("end", r.end) }
    private fun place(p: ReadPlace?): JsonElement = p?.let {
        buildJsonObject { put("href", it.href); put("offset", it.offset); put("at", it.at); put("whole", it.whole) }
    } ?: JsonNull
    private fun reachJson(r: ReadingReach) = buildJsonObject { put("href", r.href); put("offset", r.offset); put("done", r.done) }
    private fun checkpointJson(c: Checkpoint?): JsonElement = c?.let {
        buildJsonObject {
            put("href", it.href); put("offset", it.offset); put("revision", it.revision); put("savedBy", it.savedBy); put("savedAt", it.savedAt)
        }
    } ?: JsonNull
    /** Puts what [action] answers at [key], or the failure it is refused with. */
    private fun JsonObjectBuilder.outcome(key: String = "expect", action: () -> JsonElement) {
        try {
            put(key, action())
        } catch (refused: ReaderFailure) {
            put(key, buildJsonObject { put("failure", refused.reason) })
        }
    }

    /** A writer row in `reading_evidence_writer`, for the batches it acknowledges. */
    private data class Row(
        val next: Int = 3, val sequence: Int = 0, val lastEnd: Int = 3, val lastBatch: String? = null, val recorded: Long = NOW - 60_000,
        val expires: Long = NOW + 10_000, val revision: Int = 0, val boot: String = "boot", val epoch: String = EPOCH,
    )

    /** A `reading_checkpoint_receipt` row: a save made before with the same operation. */
    private data class Receipt(val edition: String, val href: String, val offset: Int, val expected: Int, val revision: Int)

    private fun words(n: Int, word: String) = List(n) { word }.joinToString(" ")

    /** Confirmed reach, its spoiler fence and front matter, the catch-up offer and "read to my place". */
    private inner class ReachVectors {
        private val front = Section("front.xhtml", "For my mother, who read to me.")
        private val c1 = Section("c1.xhtml", words(200, "harbor"))
        private val c2 = Section("c2.xhtml", words(200, "ferry"))
        private val c3 = Section("c3.xhtml", words(200, "compass"))
        private val book = listOf(front, c1, c2, c3)

        private fun case(why: String, sections: List<Section>, ranges: List<Range>, at: Pair<String, Int>? = null) = buildJsonObject {
            put("why", why)
            putJsonArray("sections") { sections.forEach { add(section(it)) } }
            putJsonArray("ranges") { ranges.forEach { add(range(it)) } }
            put("checkpoint", at?.let { buildJsonObject { put("href", it.first); put("offset", it.second) } } ?: JsonNull)
            put("expect", scratch { db ->
                db.edition(sections, ranges)
                at?.let { db.place(it.first, it.second) }
                val confirmed = confirmedReach(db, "ada", "edition")
                buildJsonObject {
                    put("index", confirmed.index); put("offset", confirmed.offset); put("done", confirmed.done)
                    put("place", place(confirmed.place())); put("view", reachJson(confirmed.view()))
                    putJsonObject("prefix") { (sections.map { it.href } + "missing.xhtml").forEach { put(it, confirmed.prefix(it)) } }
                    put("placeAhead", placeAhead(db, "ada", "edition"))
                    putJsonObject("readToPlace") {
                        try {
                            put("view", reachJson(countReadToPlace(db, "ada", "edition")))
                            put("ranges", db.ranges())
                        } catch (refused: ReaderFailure) {
                            put("failure", refused.reason)
                        }
                    }
                }
            })
        }

        fun build() = buildJsonObject {
            put("rule", "confirmedReach, ConfirmedReach.prefix/place/view, placeAhead and countReadToPlace (reading/ReadingEvidence.kt)")
            val emoji = Section("e.xhtml", "A📖 red bird. 👩\u200D🚀 lands.")
            val blank = Section("blank.xhtml", "", 0)
            val noBlocks = Section("art.xhtml", "", null)
            val exactly = Section("dedication.xhtml", words(300, "to"))
            val over = Section("dedication.xhtml", words(301, "to"))
            putJsonArray("cases") {
                add(case("nothing read, nothing in scope", book, emptyList()))
                add(case("Start reading skips a short dedication", book, listOf(Range("c1.xhtml", 0, 1_000))))
                add(case("a seek past a gap grants nothing", book, listOf(Range("c1.xhtml", 0, 1_000), Range("c3.xhtml", 0, 600))))
                add(case("reading on closes the gap", book,
                    listOf(Range("c1.xhtml", 0, c1.text.length), Range("c2.xhtml", 0, c2.text.length), Range("c3.xhtml", 0, 600))))
                add(case("a long prologue before the first read section is not front matter",
                    listOf(Section("p.xhtml", words(400, "prologue")), Section("c1.xhtml", "Edda woke early.")), listOf(Range("c1.xhtml", 0, 16))))
                add(case("300 words is front matter", listOf(exactly, c1), listOf(Range("c1.xhtml", 0, 50))))
                add(case("301 words is not", listOf(over, c1), listOf(Range("c1.xhtml", 0, 50))))
                add(case("two short sections before the first read one are both passed", listOf(front, front.copy(href = "copyright.xhtml"), c1),
                    listOf(Range("c1.xhtml", 0, 70))))
                add(case("a short section after the first read one must be read", listOf(c1, front, c2),
                    listOf(Range("c1.xhtml", 0, c1.text.length), Range("c2.xhtml", 0, 70))))
                add(case("the first read section touched only past its start", book, listOf(Range("c1.xhtml", 10, 50))))
                add(case("front matter the reader touched is not passed", book, listOf(Range("front.xhtml", 5, 10), Range("c1.xhtml", 0, 70))))
                add(case("everything read", listOf(front, c1), listOf(Range("front.xhtml", 0, front.text.length), Range("c1.xhtml", 0, c1.text.length))))
                add(case("a range past the blocks' end passes the section", listOf(c1.copy(end = 100), c2), listOf(Range("c1.xhtml", 0, 200))))
                add(case("an empty section is passed; one without blocks isn't a section", listOf(c1, blank, noBlocks, c2),
                    listOf(Range("c1.xhtml", 0, c1.text.length), Range("c2.xhtml", 0, 9))))
                add(case("an edition with no sections", emptyList(), emptyList()))
                add(case("a place in a later section is ahead", book, listOf(Range("c1.xhtml", 0, 1_000)), "c2.xhtml" to 400))
                add(case("a place 201 units on is ahead", book, listOf(Range("c1.xhtml", 0, 1_000)), "c1.xhtml" to 1_201))
                add(case("a place 200 units on is not", book, listOf(Range("c1.xhtml", 0, 1_000)), "c1.xhtml" to 1_200))
                add(case("a place behind the reach", book, listOf(Range("c1.xhtml", 0, 1_000), Range("c2.xhtml", 0, 50)), "c1.xhtml" to 30))
                add(case("nothing read and a place in the first section", listOf(c1, c2), emptyList(), "c1.xhtml" to 201))
                add(case("read to a place merges with what was read", book, listOf(Range("c1.xhtml", 10, 50), Range("c2.xhtml", 100, 900)),
                    "c2.xhtml" to 700))
                add(case("a place inside a surrogate pair stops before it", listOf(c1, emoji), listOf(Range("c1.xhtml", 0, 20)), "e.xhtml" to 2))
                add(case("a place past its section's end stops at the end", listOf(c1, emoji), emptyList(), "e.xhtml" to 9_999))
                add(case("a blank start before the place is not counted", listOf(Section("s.xhtml", "   \n\nThen."), c1), emptyList(), "s.xhtml" to 3))
                add(case("a place in no section of the edition counts the whole book", listOf(c1, c2), emptyList(), "gone.xhtml" to 5))
                add(case("a book read through with a place", listOf(c1), listOf(Range("c1.xhtml", 0, c1.text.length)), "c1.xhtml" to 9))
            }
        }
    }

    /** Dwell, the evidence writer's lease and each batch it acknowledges, and the reading time a batch adds. */
    private inner class EvidenceVectors {
        private val text = "A📖 red bird lands nearby on the old pier."

        private fun dwell(text: String, start: Int, end: Int, word: Int, per32: Int) = buildJsonObject {
            put("text", text); put("start", start); put("end", end); put("millisPerWord", word); put("millisPer32Units", per32)
            outcome { JsonPrimitive(readingDwell(text, start, end, word, per32)) }
        }

        /** [previous] is a writer row before this one: its boot, when it expires and whether its session is current. */
        private fun start(why: String, text: String, offset: Int, base: Int, revision: Int?, previous: Triple<String, Long, Boolean>?) = buildJsonObject {
            put("why", why); put("text", text); put("offset", offset); put("baseRevision", base); put("checkpointRevision", revision)
            put("previous", previous?.let { (boot, expires, current) ->
                buildJsonObject { put("serverEpoch", boot); put("expires", expires); put("sessionCurrent", current) }
            } ?: JsonNull)
            put("now", NOW)
            put("expect", scratch { db ->
                db.edition(listOf(Section("c.xhtml", text)))
                revision?.let { db.place("c.xhtml", 0, it) }
                previous?.let { (boot, expires, current) ->
                    db.exec("INSERT INTO reading_evidence_writer VALUES('ada','edition','c.xhtml','old',?,?,0,0,0,0,NULL,0,?)",
                        boot, if (current) PHONE else GONE, expires)
                }
                try {
                    val lease = EvidenceWriter("boot").start(db, "ada", PHONE, "edition", ReadingWriterInput("c.xhtml", offset, base), NOW)
                    buildJsonObject { put("offset", lease.offset); put("expiresAt", lease.expiresAt) }
                } catch (refused: ReaderFailure) {
                    buildJsonObject { put("failure", refused.reason) }
                }
            })
        }

        private fun acknowledge(
            why: String, row: Row?, batch: ReadingBatch, revision: Int? = null, session: ByteArray = PHONE, edition: String = "edition",
            existing: List<Range> = emptyList(),
        ) = buildJsonObject {
            put("why", why); put("text", text)
            put("writer", row?.let {
                buildJsonObject {
                    put("edition", "edition"); put("href", "c.xhtml"); put("epoch", it.epoch); put("serverEpoch", it.boot); put("session", "phone")
                    put("revision", it.revision); put("next", it.next); put("sequence", it.sequence); put("lastEnd", it.lastEnd)
                    put("lastBatch", it.lastBatch); put("recorded", it.recorded); put("expires", it.expires)
                }
            } ?: JsonNull)
            put("checkpointRevision", revision)
            putJsonArray("ranges") { existing.forEach { add(range(it)) } }
            put("boot", "boot"); put("session", if (session.contentEquals(PHONE)) "phone" else "other"); put("edition", edition)
            putJsonObject("batch") { put("epoch", batch.epoch); put("sequence", batch.sequence); put("end", batch.end); put("operationId", batch.operationId) }
            put("now", NOW)
            put("expect", scratch { db ->
                db.edition(listOf(Section("c.xhtml", text)), existing)
                revision?.let { db.place("c.xhtml", 0, it) }
                row?.let {
                    db.exec("INSERT INTO reading_evidence_writer VALUES('ada','edition','c.xhtml',?,?,?,?,?,?,?,?,?,?)", it.epoch, it.boot, PHONE,
                        it.revision, it.next, it.sequence, it.lastEnd, it.lastBatch, it.recorded, it.expires)
                }
                try {
                    val ack = EvidenceWriter("boot").acknowledge(db, "ada", session, edition, batch, NOW)
                    buildJsonObject {
                        putJsonObject("ack") { put("sequence", ack.sequence); put("end", ack.end); put("expiresAt", ack.expiresAt) }
                        put("ranges", db.ranges())
                        put("time", db.prepareStatement("SELECT hour,millis,words FROM reader_reading_time WHERE principal_id='ada'").use { st ->
                            st.executeQuery().use { r ->
                                if (r.next()) buildJsonObject { put("hour", r.getLong(1)); put("millis", r.getLong(2)); put("words", r.getLong(3)) }
                                else JsonNull
                            }
                        })
                    }
                } catch (refused: ReaderFailure) {
                    buildJsonObject { put("failure", refused.reason) }
                }
            })
        }

        private fun time(text: String, start: Int, end: Int, elapsed: Long) = buildJsonObject {
            put("text", text); put("start", start); put("end", end); put("elapsedMillis", elapsed); put("now", NOW)
            put("expect", scratch { db ->
                db.edition(listOf(Section("c.xhtml", text)))
                ReadingStatsStore.record(db, "ada", "edition", text, start, end, elapsed, NOW)
                db.prepareStatement("SELECT hour,millis,words FROM reader_reading_time WHERE principal_id='ada'").use { st ->
                    st.executeQuery().use { r ->
                        if (r.next()) buildJsonObject { put("hour", r.getLong(1)); put("millis", r.getLong(2)); put("words", r.getLong(3)) }
                        else JsonNull
                    }
                }
            })
        }

        fun build() = buildJsonObject {
            put("rule", "readingDwell, EvidenceWriter.start/acknowledge (reading/ReadingEvidence.kt) and ReadingStatsStore.record")
            putJsonArray("readingTime") {
                val long = words(200, "a")
                add(time(long, 0, long.length, 600_000))
                add(time(long, 0, long.length, 100_000))
                add(time(long, 0, 3, -5))
                add(time(long, 4, 4, 1_000))
                add(time(long, -1, 3, 1_000))
                add(time(long, 0, long.length + 1, 1_000))
                add(time(long, 1, 2, 1_000))
                add(time(text, 0, 2, 1_000))
            }
            putJsonArray("dwell") {
                add(dwell(text, 0, 4, 50, 50))
                add(dwell(text, 0, 2, 50, 50))
                add(dwell(text, 3, 7, 50, 50))
                add(dwell(text, 4, 4, 50, 50))
                add(dwell(text, 5, 4, 50, 50))
                add(dwell(text, 4, 5, 50, 50))
                add(dwell(text, 3, 4, 50, 50))
                add(dwell(text, 0, text.length, 240, 25))
                add(dwell(text, 0, text.length + 1, 50, 50))
                add(dwell(text, -1, 3, 50, 50))
                add(dwell(words(1_024, "a"), 0, 2_047, 50, 50))
                add(dwell(words(1_025, "a"), 0, 2_048, 60_000 / 1_000, 25))
                add(dwell(words(1_025, "a"), 0, 2_049, 50, 50))
                add(dwell("x" + " ".repeat(200), 0, 201, 50, 50))
                add(dwell("a\u00A0b\u2003c\td\u000Be\u000Cf\rg\nh", 0, 15, 100, 1))
                add(dwell("\u3000\u3000", 0, 2, 50, 50))
            }
            putJsonArray("start") {
                val spaced = "   \n Then it began."
                add(start("a fresh lease at the start", text, 0, 0, null, null))
                add(start("a lease mid-text keeps its offset", text, 8, 0, null, null))
                add(start("a lease after only blank text starts at 0", spaced, 3, 0, null, null))
                add(start("inside a surrogate pair", text, 2, 0, null, null))
                add(start("at the very end", text, text.length, 0, null, null))
                add(start("past the end", text, text.length + 1, 0, null, null))
                add(start("negative", text, -1, 0, null, null))
                add(start("the place changed since", text, 0, 0, 2, null))
                add(start("the place as the device knows it", text, 0, 2, 2, null))
                add(start("another lease is current", text, 0, 0, null, Triple("boot", NOW + 1, true)))
                add(start("another lease ran out", text, 0, 0, null, Triple("boot", NOW, true)))
                add(start("another lease from another boot", text, 0, 0, null, Triple("old-boot", NOW + 1, true)))
                add(start("another lease whose session ended", text, 0, 0, null, Triple("boot", NOW + 1, false)))
                add(start("a bad offset is refused before a busy writer", text, 2, 0, null, Triple("boot", NOW + 1, true)))
                add(start("a changed place is refused before a busy writer", text, 0, 1, null, Triple("boot", NOW + 1, true)))
            }
            putJsonArray("acknowledge") {
                val first = ReadingBatch(EPOCH, 1, 7, "op-1")
                add(acknowledge("the first batch", Row(), first))
                add(acknowledge("no writer", null, first))
                add(acknowledge("a writer from another boot", Row(boot = "old-boot"), first))
                add(acknowledge("a lease that ran out", Row(expires = NOW), first))
                add(acknowledge("another epoch", Row(epoch = "other-epoch"), first))
                add(acknowledge("another edition", Row(), first, edition = "other"))
                add(acknowledge("another session", Row(), first, session = GONE))
                add(acknowledge("a retried batch", Row(sequence = 1, lastEnd = 7, lastBatch = "op-1"), first))
                add(acknowledge("a retried sequence with another end", Row(sequence = 1, lastEnd = 7, lastBatch = "op-1"), first.copy(end = 9)))
                add(acknowledge("a retried sequence with another operation", Row(sequence = 1, lastEnd = 7, lastBatch = "op-1"), first.copy(operationId = "op-2")))
                add(acknowledge("a skipped sequence", Row(), first.copy(sequence = 2)))
                add(acknowledge("an operation used again", Row(sequence = 1, lastBatch = "op-1"), first.copy(sequence = 2)))
                add(acknowledge("the place changed", Row(), first, revision = 1))
                add(acknowledge("the place as the writer knows it", Row(revision = 1), first, revision = 1))
                add(acknowledge("too early", Row(recorded = NOW - 49), first))
                add(acknowledge("just in time", Row(recorded = NOW - 50), first))
                add(acknowledge("an end inside a surrogate pair", Row(next = 0, lastEnd = 0), first.copy(end = 2)))
                add(acknowledge("an end before the next offset", Row(next = 7, lastEnd = 7), first.copy(end = 5)))
                add(acknowledge("an end past the text", Row(), first.copy(end = text.length + 1)))
                add(acknowledge("blank text", Row(next = 3, lastEnd = 3), first.copy(end = 4)))
                add(acknowledge("a batch joins what was read", Row(next = 20), first.copy(end = 30), existing = listOf(Range("c.xhtml", 0, 20), Range("c.xhtml", 28, 33))))
                add(acknowledge("a long pause is capped", Row(next = 0, lastEnd = 0, recorded = NOW - 600_000), first.copy(end = text.length)))
                add(acknowledge("a pause is capped at the slowest speed", Row(next = 0, lastEnd = 0, recorded = NOW - 3_000), first.copy(end = 8)))
            }
        }
    }

    /** Device labels, a progress save's preconditions and what a save does. */
    private inner class CheckpointVectors {
        private val key = "op-0000000000000001"
        private val reader = "0f8fad5b-d9cb-469f-a165-70867728950e"

        private fun preconditions(match: String?, none: String?, operation: String? = key, principal: String? = reader) = buildJsonObject {
            put("ifMatch", match); put("ifNoneMatch", none); put("idempotencyKey", operation); put("reader", principal)
            put("expect", checkpointPreconditions(match, none, operation, principal))
        }

        private fun save(
            why: String, request: CheckpointRequest, expected: Int, current: Int? = null, receipt: Receipt? = null,
            text: String? = "A📖 red bird.",
        ) = buildJsonObject {
            put("why", why)
            put("receipt", receipt?.let {
                buildJsonObject { put("edition", it.edition); put("href", it.href); put("offset", it.offset); put("expectedRevision", it.expected); put("revision", it.revision) }
            } ?: JsonNull)
            val sections = listOfNotNull(text?.let { Section("c.xhtml", it) }, Section("other.xhtml", "Other."))
            putJsonArray("sections") { sections.forEach { add(section(it)) } }
            val place = current?.let { Checkpoint("other.xhtml", 3, it, "Old phone", 5) }
            put("current", checkpointJson(place)); put("expected", expected)
            putJsonObject("request") { put("href", request.href); put("offset", request.offset); put("device", request.device) }
            outcome {
                scratch { db ->
                    db.edition(sections)
                    place?.let { db.place(it.href, it.offset, it.revision, it.savedAt ?: 0, it.savedBy) }
                    receipt?.let {
                        db.exec("INSERT INTO reading_checkpoint_receipt VALUES('ada',?,?,?,?,?,?)", key, it.edition, it.href, it.offset, it.expected, it.revision)
                    }
                    val receipts = { db.prepareStatement("SELECT COUNT(*) FROM reading_checkpoint_receipt").use { st -> st.executeQuery().use { it.next(); it.getInt(1) } } }
                    val before = receipts()
                    when (val written = saveCheckpoint(db, "ada", "edition", key, expected, request)) {
                        is CheckpointWrite.Saved -> buildJsonObject {
                            put("saved", checkpointJson(written.checkpoint)); put("written", receipts() > before)
                        }
                        is CheckpointWrite.Stale -> buildJsonObject { put("stale", checkpointJson(written.current)) }
                        CheckpointWrite.Conflict -> buildJsonObject { put("conflict", true) }
                    }
                }
            }
        }

        fun build() = buildJsonObject {
            put("rule", "deviceLabel, checkpointPreconditions and saveCheckpoint (reading/Checkpoint.kt, reading/ReadingRoutes.kt)")
            putJsonArray("deviceLabel") {
                listOf(null, "", "   ", " Pixel 9 ", "Living room TV", "a".repeat(60), "a".repeat(61), "📖".repeat(30), "📖".repeat(31),
                    "Two\nlines", "Tab\there", "Del\u007F", "C1\u0085", "\u00A0Phone\u3000", "\u001FUnit sep", "\u200BZero width",
                ).forEach { name -> add(buildJsonObject { put("name", name); put("expect", deviceLabel(name)) }) }
            }
            putJsonArray("preconditions") {
                add(preconditions(null, "*"))
                add(preconditions("\"1\"", null))
                add(preconditions("\"2147483647\"", null))
                add(preconditions("\"2147483648\"", null))
                add(preconditions("\"9999999999\"", null))
                add(preconditions("\"12345678901\"", null))
                add(preconditions("\"0\"", null))
                add(preconditions("\"01\"", null))
                add(preconditions("1", null))
                add(preconditions("W/\"1\"", null))
                add(preconditions("\"1\"", "*"))
                add(preconditions(null, null))
                add(preconditions(null, "\"1\""))
                add(preconditions("*", null))
                add(preconditions(null, "*", null))
                add(preconditions(null, "*", "short-key-15chr"))
                add(preconditions(null, "*", "a".repeat(16)))
                add(preconditions(null, "*", "a".repeat(100)))
                add(preconditions(null, "*", "a".repeat(101)))
                add(preconditions(null, "*", "op.0000000000000001"))
                add(preconditions(null, "*", key, null))
                add(preconditions(null, "*", key, reader.uppercase()))
                add(preconditions(null, "*", key, reader.replace("-", "")))
                add(preconditions(null, "*", key, "$reader "))
            }
            putJsonArray("save") {
                add(save("a first save", CheckpointRequest("c.xhtml", 4, " Pixel 9 "), 0))
                add(save("a save on the current revision", CheckpointRequest("c.xhtml", 0, null), 3, current = 3))
                add(save("a stale save", CheckpointRequest("c.xhtml", 4, null), 2, current = 3))
                add(save("a first save when there is a place", CheckpointRequest("c.xhtml", 4, null), 0, current = 1))
                add(save("a save expecting a place there isn't", CheckpointRequest("c.xhtml", 4, null), 1))
                add(save("the same operation again", CheckpointRequest("c.xhtml", 4, "Pixel"), 0, current = 1, receipt = Receipt("edition", "c.xhtml", 4, 0, 1)))
                add(save("the same operation for another place", CheckpointRequest("c.xhtml", 5, null), 0, receipt = Receipt("edition", "c.xhtml", 4, 0, 1)))
                add(save("the same operation for another edition", CheckpointRequest("c.xhtml", 4, null), 0, receipt = Receipt("other", "c.xhtml", 4, 0, 1)))
                add(save("the same operation for another href", CheckpointRequest("c.xhtml", 4, null), 0, receipt = Receipt("edition", "x.xhtml", 4, 0, 1)))
                add(save("the same operation on another revision", CheckpointRequest("c.xhtml", 4, null), 1, receipt = Receipt("edition", "c.xhtml", 4, 0, 1)))
                add(save("a section the edition hasn't", CheckpointRequest("missing.xhtml", 0, null), 0))
                add(save("a stale save to a missing section", CheckpointRequest("missing.xhtml", 0, null), 1))
                add(save("inside a surrogate pair", CheckpointRequest("c.xhtml", 2, null), 0))
                add(save("at the very end", CheckpointRequest("c.xhtml", 13, null), 0))
                add(save("past the end", CheckpointRequest("c.xhtml", 14, null), 0))
                add(save("negative", CheckpointRequest("c.xhtml", -1, null), 0))
                add(save("an empty section", CheckpointRequest("c.xhtml", 0, null), 0, text = ""))
                add(save("the last revision there is", CheckpointRequest("c.xhtml", 4, null), Int.MAX_VALUE, current = Int.MAX_VALUE))
                add(save("a device name that can't be shown", CheckpointRequest("c.xhtml", 4, "Two\nlines"), 0))
            }
        }
    }

    /** Kavita's dates and places, and the place a device opens at. */
    private inner class KavitaVectors {
        private val hrefs = listOf("c1.xhtml", "c2.xhtml", "c3.xhtml", "c4.xhtml")
        private val paragraphs = "Heading\n\n  First paragraph.\n\n\n\nSecond after blank.\n\n \n\nThird.\n\nFourth."

        private fun progress(p: KavitaProgress?): JsonElement = p?.let {
            buildJsonObject { put("pagesRead", it.pagesRead); put("pages", it.pages); put("lastReadAt", it.lastReadAt) }
        } ?: JsonNull

        private fun pair(hrefs: List<String>, ours: ReadPlace?, theirs: ReadPlace?) = buildJsonObject {
            putJsonArray("hrefs") { hrefs.forEach { add(it) } }
            put("ours", place(ours)); put("theirs", place(theirs))
            put("latest", place(latestPlace(hrefs, ours, theirs))); put("furthest", place(furthestPlace(hrefs, ours, theirs)))
        }

        private fun opening(why: String, ours: Checkpoint?, stored: KavitaProgress?, live: ProgressLocator?) = buildJsonObject {
            val texts = hrefs.associateWith { if (it == "c3.xhtml") paragraphs else "Text of $it." }
            put("why", why)
            putJsonArray("sections") { hrefs.forEach { add(section(Section(it, texts.getValue(it)))) } }
            put("ours", checkpointJson(ours)); put("stored", progress(stored))
            put("live", live?.let { buildJsonObject { put("section", it.section); put("anchor", it.anchor); put("updatedAt", it.updatedAt) } } ?: JsonNull)
            put("expect", scratch { db ->
                db.edition(hrefs.map { Section(it, texts.getValue(it)) })
                ours?.let { db.place(it.href, it.offset, it.revision, it.savedAt ?: 0, it.savedBy) }
                val order = sectionHrefs(db, "edition")
                val theirs = kavitaPlaceFrom(order, stored, live) { texts[it] }
                val opened = openedCheckpoint(checkpoint(db, "ada", "edition"), latestPlace(order, ourPlace(db, "ada", "edition"), theirs))
                buildJsonObject { put("kavita", place(theirs)); put("checkpoint", checkpointJson(opened)) }
            })
        }

        fun build() = buildJsonObject {
            put("rule", "kavitaTime, kavitaPlace, latestPlace, furthestPlace, anchorOffset, kavitaPlaceFrom and openedCheckpoint (library/KavitaPlace.kt)")
            putJsonArray("kavitaTime") {
                listOf(null, "", " ", "1970-01-02T00:00:00Z", "1970-01-02T00:00:00.1234567", "1970-01-02T01:00:00+01:00", "1970-01-02T00:00",
                    "1970-01-02T00:00Z", "2024-02-29T12:30:15.5Z", "2023-02-29T00:00:00", "yesterday", "2024-06-01 10:00:00", "2024-06-01T10:00:00-05:30",
                    "1969-12-31T23:59:59Z", "2024-06-01T24:00:00", "2024-06-01T10:00:00.Z", "2024-06-01T10:00:00ZZ",
                    "2024-06-01t10:00:00z", "2024-06-01T10:00:00z", "2024-06-01T10:00:00+01", "2024-06-01T10:00:00+0100", "2024-06-01T10:00:00+01:00:30",
                    "2024-06-01T23:59:60Z", "2024-06-01T24:00:00Z", "2024-06-01T24:00:00.5Z", "2024-06-01T10:59:60Z", "2024-06-01T23:59:60",
                    "2024-06-01T10:00:00+19:00", "2024-06-01T10:00:00+18:00", "2024-06-01T10:00:00+01:60", "2024-06-01T10:00:00.1234567890Z", "2024-6-1T10:00:00Z", "2024-06-01T10:00:00.", "2024-06-01t10:00",
                ).forEach { value -> add(buildJsonObject { put("value", value); put("expect", kavitaTime(value)) }) }
            }
            putJsonArray("kavitaPlace") {
                listOf(null, KavitaProgress(0, 4, null), KavitaProgress(1, 0, null), KavitaProgress(-1, 4, null), KavitaProgress(1, 4, "2024-06-01T10:00:00Z"),
                    KavitaProgress(3, 4, null), KavitaProgress(4, 4, "2024-06-01T10:00:00"), KavitaProgress(9, 4, null), KavitaProgress(5, 8, null),
                    KavitaProgress(7, 8, null), KavitaProgress(1, 3, null), KavitaProgress(2, 3, null), KavitaProgress(Int.MAX_VALUE - 1, Int.MAX_VALUE, null),
                ).forEach { p -> add(buildJsonObject { put("hrefs", JsonArray(hrefs.map { JsonPrimitive(it) })); put("progress", progress(p)); put("expect", place(kavitaPlace(hrefs, p))) }) }
                add(buildJsonObject { put("hrefs", JsonArray(emptyList())); put("progress", progress(KavitaProgress(1, 4, null))); put("expect", place(kavitaPlace(emptyList(), KavitaProgress(1, 4, null)))) })
            }
            putJsonArray("places") {
                val a = ReadPlace("c2.xhtml", 40, 100)
                add(pair(hrefs, null, null))
                add(pair(hrefs, a, null))
                add(pair(hrefs, null, a))
                add(pair(hrefs, a, ReadPlace("c2.xhtml", 0, 900)))
                add(pair(hrefs, a, ReadPlace("c2.xhtml", 0, 900, whole = true)))
                add(pair(hrefs, a, ReadPlace("c3.xhtml", 0, 900)))
                add(pair(hrefs, a, ReadPlace("c3.xhtml", 0, 100)))
                add(pair(hrefs, a, ReadPlace("c1.xhtml", 0, 50)))
                add(pair(hrefs, a, ReadPlace("c1.xhtml", 0, 101)))
                add(pair(hrefs, a, ReadPlace("c4.xhtml", 0, 1, whole = true)))
                add(pair(hrefs, ReadPlace("gone.xhtml", 9, 500), ReadPlace("c1.xhtml", 0, 1)))
                add(pair(hrefs, ReadPlace("c1.xhtml", 9, 500), ReadPlace("gone.xhtml", 0, 501)))
                add(pair(hrefs, ReadPlace("c2.xhtml", 40, 5), ReadPlace("c2.xhtml", 41, 4)))
            }
            putJsonArray("anchorOffset") {
                listOf(null, "", "//BODY/P[1]", "//BODY/P[2]", "//BODY/P[3]", "//BODY/P[4] ", "//BODY/P[5]", "//BODY/P[99]", "//BODY/DIV[2]/P[0]",
                    "P[3][4]", "P[x]", "P[3]x", "P[]", "[3", "P[99999999999]", "P[\u0663]", "  P[3]\n", "P[3] \u0085", "P[3]\u2028x",
                ).forEach { id -> add(buildJsonObject { put("text", paragraphs); put("scrollId", id); put("expect", anchorOffset(paragraphs, id)) }) }
                for (text in listOf("", "   ", "\n\n\n\nOnly.", "One\nline\n\nTwo")) {
                    add(buildJsonObject { put("text", text); put("scrollId", "P[3]"); put("expect", anchorOffset(text, "P[3]")) })
                }
            }
            putJsonArray("opening") {
                val ours = Checkpoint("c2.xhtml", 7, 3, "Pixel", 1_000)
                fun live(section: Int?, anchor: String? = null, at: String? = null) = ProgressLocator("book", section = section, anchor = anchor, updatedAt = at)
                add(opening("nothing anywhere", null, null, null))
                add(opening("only ours", ours, null, null))
                add(opening("only Kavita's", null, KavitaProgress(2, 4, "1970-01-01T00:20:00Z"), null))
                add(opening("Kavita's is newer", ours, KavitaProgress(2, 4, "1970-01-01T00:20:00Z"), null))
                add(opening("ours is newer", ours, KavitaProgress(2, 4, "1970-01-01T00:10:00Z"), null))
                add(opening("the same section: ours knows the paragraph", ours, KavitaProgress(1, 4, "1970-01-01T00:20:00Z"), null))
                add(opening("the live page wins over the synced one", null, KavitaProgress(1, 4, "1970-01-01T00:20:00Z"), live(3, at = "1970-01-01T00:30:00Z")))
                add(opening("a live page without a date keeps the synced date", ours, KavitaProgress(1, 4, "1970-01-01T00:20:00Z"), live(2)))
                add(opening("a live page with nothing synced", null, null, live(2, "//BODY/P[4]")))
                add(opening("a live page 0 is no page", null, KavitaProgress(1, 4, null), live(0, "//BODY/P[4]")))
                add(opening("a live anchor on its page", null, KavitaProgress(1, 4, null), live(2, "//BODY/P[4]")))
                add(opening("a live anchor with the synced page", null, KavitaProgress(2, 4, null), live(null, "//BODY/P[4]")))
                add(opening("a blank anchor", null, null, live(2, "  ")))
                add(opening("a finished book", ours, KavitaProgress(4, 4, "1970-01-01T00:20:00Z"), live(4, "//BODY/P[4]")))
                add(opening("live with a section count unknown", null, KavitaProgress(1, 8, null), live(4, "//BODY/P[3]")))
                add(opening("Kavita's place where ours is, with ours older", ours.copy(href = "c3.xhtml", offset = 0), KavitaProgress(2, 4, "1970-01-01T00:20:00Z"), null))
            }
        }
    }

    /** Which chapters a reader completed, and completing one. */
    private inner class ChapterVectors {
        private val c1 = Section("c1.xhtml", words(60, "harbor"))
        private val c2 = Section("c2.xhtml", words(60, "ferry") + "\n\n")
        private val c3 = Section("c3.xhtml", words(60, "compass"))
        private val book = listOf(c1, c2, c3)

        private fun case(
            why: String, sections: List<Section>, ranges: List<Range>, recorded: List<CompletedChapter> = emptyList(),
            complete: ChapterCompleteInput? = null, comic: Boolean = false, at: String? = null,
        ) = buildJsonObject {
            put("why", why); put("comic", comic); put("checkpoint", at)
            putJsonArray("sections") { sections.forEach { add(section(it)) } }
            putJsonArray("ranges") { ranges.forEach { add(range(it)) } }
            putJsonArray("recorded") { recorded.forEach { add(chapter(it)) } }
            put("complete", complete?.let { buildJsonObject { put("href", it.href); put("mode", it.mode); put("now", 500) } } ?: JsonNull)
            put("expect", scratch { db ->
                db.edition(sections, ranges, if (comic) COMIC_TEXT_VERSION else "text-v1")
                at?.let { db.place(it, 0) }
                for (r in recorded) db.exec("INSERT INTO reader_chapter_completion VALUES('ada','edition',?,?,?)", r.href, r.at, r.mode)
                buildJsonObject {
                    putJsonObject("readThrough") { (sections.map { it.href } + "missing.xhtml").forEach { put(it, readThrough(db, "ada", "edition", it)) } }
                    putJsonArray("completed") { completedChapters(db, "ada", "edition").chapters.forEach { add(chapter(it)) } }
                    if (complete != null) outcome("completion") {
                        buildJsonObject { putJsonArray("chapters") { completeChapter(db, "ada", "edition", complete, 500).chapters.forEach { add(chapter(it)) } } }
                    }
                }
            })
        }

        private fun chapter(c: CompletedChapter) = buildJsonObject { put("href", c.href); put("at", c.at); put("mode", c.mode) }

        fun build() = buildJsonObject {
            put("rule", "readThrough, completedChapters and completeChapter (reading/ChapterCompletion.kt)")
            val whole = { s: Section -> Range(s.href, 0, s.text.length) }
            putJsonArray("cases") {
                add(case("nothing read", book, emptyList(), complete = ChapterCompleteInput("c1.xhtml", "page")))
                add(case("read but for its last stretch", book, listOf(Range("c1.xhtml", 0, c1.text.length - 40)), complete = ChapterCompleteInput("c1.xhtml", "page")))
                add(case("read through, completed by Page", book, listOf(whole(c1)), complete = ChapterCompleteInput("c1.xhtml", "page")))
                add(case("completing again keeps the first", book, listOf(whole(c1)), listOf(CompletedChapter("c1.xhtml", 100, "page")),
                    ChapterCompleteInput("c1.xhtml", "focus")))
                add(case("completing a chapter counted by coverage records how", book, listOf(whole(c1)), listOf(CompletedChapter("c1.xhtml", 0, "coverage")),
                    ChapterCompleteInput("c1.xhtml", "tv")))
                add(case("a seek to the last page grants nothing", book, listOf(Range("c3.xhtml", c3.text.length - 200, c3.text.length)),
                    complete = ChapterCompleteInput("c3.xhtml", "listen")))
                add(case("trailing blank lines need no reading", book, listOf(Range("c2.xhtml", 0, c2.text.trimEnd().length)),
                    complete = ChapterCompleteInput("c2.xhtml", "listen")))
                add(case("a mode that isn't one", book, listOf(whole(c1)), complete = ChapterCompleteInput("c1.xhtml", "coverage")))
                add(case("an empty href", book, emptyList(), complete = ChapterCompleteInput("", "page")))
                add(case("an href too long", book, emptyList(), complete = ChapterCompleteInput("h".repeat(1_025), "page")))
                add(case("a section the edition hasn't", book, emptyList(), complete = ChapterCompleteInput("missing.xhtml", "page")))
                add(case("a mode is checked before the section", book, emptyList(), complete = ChapterCompleteInput("missing.xhtml", "scroll")))
                add(case("recorded chapters in reading order, unknown ones dropped", book, emptyList(),
                    listOf(CompletedChapter("c3.xhtml", 30, "tv"), CompletedChapter("c1.xhtml", 10, "page"))))
                add(case("a section with no text is never read through",
                    listOf(c1, Section("blank.xhtml", "", 0), Section("art.xhtml", "", null)), listOf(whole(c1))))
                add(case("a range past the blocks' end", listOf(c1.copy(end = 50)), listOf(Range("c1.xhtml", 0, 60))))
                add(case("blocks ending before the text: the rest must be blank", listOf(c1.copy(end = c1.text.length + 5)), listOf(whole(c1))))
                add(case("blank text between the prefix and the blocks' end", listOf(Section("s.xhtml", "Words here.\u00A0\u3000\t", 15)),
                    listOf(Range("s.xhtml", 0, 11)), complete = ChapterCompleteInput("s.xhtml", "focus")))
                add(case("a comic issue completes at its last page with the place there",
                    listOf(Section("p1.xhtml", "", 0), Section("p2.xhtml", "", 0)), emptyList(),
                    complete = ChapterCompleteInput("p2.xhtml", "page"), comic = true, at = "p2.xhtml"))
                add(case("not before the place reaches it", listOf(Section("p1.xhtml", "", 0), Section("p2.xhtml", "", 0)), emptyList(),
                    complete = ChapterCompleteInput("p2.xhtml", "page"), comic = true, at = "p1.xhtml"))
                add(case("nor at another page", listOf(Section("p1.xhtml", "", 0), Section("p2.xhtml", "", 0)), emptyList(),
                    complete = ChapterCompleteInput("p1.xhtml", "page"), comic = true, at = "p1.xhtml"))
                add(case("a comic without a place", listOf(Section("p1.xhtml", "", 0)), emptyList(),
                    complete = ChapterCompleteInput("p1.xhtml", "page"), comic = true))
            }
        }
    }

    /** A `shared_reading` row for TV `tv`, owned by the reader's phone session. */
    private data class SessionRow(
        val href: String = "c1.xhtml", val offset: Int = 8, val wpm: Int = 300, val playing: Boolean = false,
        val started: Long = NOW - 60_000, val writer: String = "web", val epoch: String = EPOCH, val revision: Int = 3,
        val pending: String? = null, val pendingUntil: Long? = null, val lease: Long = NOW + 10_000, val boot: String = "boot",
        val checkpointRevision: Int = 0, val resume: Int = 8, val evidenceOffset: Int? = null, val evidenceAt: Long? = null,
    )

    /** A command as it arrives, and as a receipt keeps it. */
    private fun command(action: String, offset: Int? = null, wpm: Int? = null, observed: Int? = null, revision: Int = 3,
                        epoch: String = EPOCH, operation: String = OPERATION) =
        SharedCommand(epoch, revision, operation, action, offset, wpm, observed)

    /** Shared reading's command decisions (`changeShared`), after the reset any read makes (`sharedSnapshot`). */
    private inner class SharedVectors {
        private val c1 = Section("c1.xhtml", "A📖 red bird lands nearby on the old pier. " + words(40, "gull") + "   ")
        private val c2 = Section("c2.xhtml", words(30, "tide"))
        private val art = Section("art.xhtml", "", null)
        private val book = listOf(c1, c2)

        private fun sessionJson(r: SessionRow) = buildJsonObject {
            put("href", r.href); put("offset", r.offset); put("wpm", r.wpm); put("playing", r.playing); put("startedAt", r.started)
            put("writer", r.writer); put("epoch", r.epoch); put("revision", r.revision); put("pending", r.pending)
            put("pendingUntil", r.pendingUntil); put("leaseUntil", r.lease); put("boot", r.boot)
            put("checkpointRevision", r.checkpointRevision); put("resumeOffset", r.resume)
            put("evidenceOffset", r.evidenceOffset); put("evidenceAt", r.evidenceAt)
        }

        private fun commandJson(c: SharedCommand) = buildJsonObject {
            put("epoch", c.epoch); put("revision", c.revision); put("operationId", c.operationId); put("action", c.action)
            put("offset", c.offset); put("wpm", c.wpm); put("observedEnd", c.observedEnd)
        }

        /** The row after the command, with whether its epoch changed (a new epoch is random). */
        private fun Connection.after(epoch: String): JsonObject = prepareStatement("""
            SELECT href,offset,wpm,playing,started_ms,writer,epoch,revision,pending,pending_ms,lease_ms,boot,checkpoint_revision,
                resume_offset,evidence_offset,evidence_ms FROM shared_reading WHERE display_id='tv'
        """).use { st ->
            st.executeQuery().use { r ->
                r.next()
                fun long(i: Int): Long? = r.getLong(i).takeUnless { r.wasNull() }
                fun int(i: Int): Int? = r.getInt(i).takeUnless { r.wasNull() }
                buildJsonObject {
                    put("href", r.getString(1)); put("offset", r.getInt(2)); put("wpm", r.getInt(3)); put("playing", r.getBoolean(4))
                    put("startedAt", r.getLong(5)); put("writer", r.getString(6)); put("epochChanged", r.getString(7) != epoch)
                    put("revision", r.getInt(8)); put("pending", r.getString(9)); put("pendingUntil", long(10))
                    put("leaseUntil", r.getLong(11)); put("boot", r.getString(12)); put("checkpointRevision", r.getInt(13))
                    put("resumeOffset", r.getInt(14)); put("evidenceOffset", int(15)); put("evidenceAt", long(16))
                }
            }
        }

        private fun Connection.readingTime(): JsonElement =
            prepareStatement("SELECT hour,millis,words FROM reader_reading_time WHERE principal_id='ada'").use { st ->
                st.executeQuery().use { r ->
                    if (r.next()) buildJsonObject { put("hour", r.getLong(1)); put("millis", r.getLong(2)); put("words", r.getLong(3)) }
                    else JsonNull
                }
            }

        private fun Connection.seed(row: SessionRow, sections: List<Section>, existing: List<Range>, busy: String?) {
            edition(sections, existing)
            exec("INSERT INTO display_device VALUES('tv','ada','TV',?,?)", TV, Long.MAX_VALUE / 2)
            exec("""
                INSERT INTO shared_reading(display_id,edition_id,owner_session,title,href,offset,wpm,playing,started_ms,writer,epoch,
                    revision,lease_ms,boot,pending,pending_ms,checkpoint_revision,resume_offset,session_id,evidence_offset,evidence_ms)
                VALUES('tv','edition',?,'The Lantern',?,?,?,?,?,?,?,?,?,?,?,?,?,?,'session',?,?)
            """, PHONE, row.href, row.offset, row.wpm, if (row.playing) 1 else 0, row.started, row.writer, row.epoch, row.revision,
                row.lease, row.boot, row.pending, row.pendingUntil, row.checkpointRevision, row.resume, row.evidenceOffset, row.evidenceAt)
            when (busy) {
                "solo" -> exec("INSERT INTO reading_evidence_writer VALUES('ada','edition','c1.xhtml','solo','boot',?,0,0,0,0,NULL,0,?)",
                    PHONE, NOW + 10_000)
                "shared" -> {
                    exec("INSERT INTO reader_session VALUES(?,'ada',?)", SECOND_PHONE, Long.MAX_VALUE / 2)
                    exec("INSERT INTO display_device VALUES('tv2','ada','Den TV',?,?)", "tv2".encodeToByteArray(), Long.MAX_VALUE / 2)
                    exec("""
                        INSERT INTO shared_reading(display_id,edition_id,owner_session,title,href,offset,wpm,playing,started_ms,writer,epoch,
                            revision,lease_ms,boot,pending,pending_ms,checkpoint_revision,resume_offset,session_id)
                        VALUES('tv2','edition',?,'The Lantern','c1.xhtml',0,300,1,?,'web','other',1,?,'boot',NULL,NULL,0,0,'other')
                    """, SECOND_PHONE, NOW, NOW + 10_000)
                }
            }
        }

        @Suppress("LongParameterList")
        private fun case(
            why: String, row: SessionRow, command: SharedCommand, actor: String = "web", sections: List<Section> = book,
            receipt: Triple<String, String, Int>? = null, place: Pair<String, Pair<Int, Int>>? = null,
            placeReceipt: Receipt? = null, busy: String? = null, existing: List<Range> = emptyList(), now: Long = NOW,
        ) = buildJsonObject {
            put("why", why)
            putJsonArray("sections") { sections.forEach { add(section(it)) } }
            put("session", sessionJson(row))
            put("receipt", receipt?.let { (who, request, revision) ->
                buildJsonObject { put("actor", who); put("request", request); put("revision", revision) }
            } ?: JsonNull)
            put("checkpoint", place?.let { (href, at) ->
                buildJsonObject { put("href", href); put("offset", at.first); put("revision", at.second) }
            } ?: JsonNull)
            put("checkpointReceipt", placeReceipt?.let {
                buildJsonObject {
                    put("edition", it.edition); put("href", it.href); put("offset", it.offset); put("expected", it.expected); put("revision", it.revision)
                }
            } ?: JsonNull)
            put("writerBusy", busy != null)
            putJsonArray("ranges") { existing.forEach { add(range(it)) } }
            put("actor", actor); put("command", commandJson(command)); put("boot", "boot"); put("now", now)
            put("expect", scratch { db ->
                db.seed(row, sections, existing, busy)
                place?.let { (href, at) -> db.place(href, at.first, at.second) }
                receipt?.let { (who, request, revision) ->
                    db.exec("INSERT INTO shared_reading_receipt VALUES('tv',?,?,?,?)", command.operationId, who, request, revision)
                }
                placeReceipt?.let {
                    db.exec("INSERT INTO reading_checkpoint_receipt VALUES('ada',?,?,?,?,?,?)", command.operationId, it.edition, it.href,
                        it.offset, it.expected, it.revision)
                }
                try {
                    val reply = changeShared(db, "ada", SharedAccess("tv", "edition", PHONE), actor, command, now, "boot")
                    buildJsonObject {
                        put("acceptedRevision", reply.acceptedRevision)
                        put("row", db.after(row.epoch))
                        // `saved_at` is SQLite's own clock, so only the place and its revision are kept.
                        put("checkpoint", checkpoint(db, "ada", "edition")?.let {
                            buildJsonObject { put("href", it.href); put("offset", it.offset); put("revision", it.revision) }
                        } ?: JsonNull)
                        put("ranges", db.ranges())
                        put("time", db.readingTime())
                        put("receipt", db.prepareStatement(
                            "SELECT actor,request,revision FROM shared_reading_receipt WHERE display_id='tv' AND operation=?",
                        ).use { st ->
                            st.setString(1, command.operationId)
                            st.executeQuery().use { r ->
                                if (r.next()) buildJsonObject { put("actor", r.getString(1)); put("request", r.getString(2)); put("revision", r.getInt(3)) }
                                else JsonNull
                            }
                        })
                    }
                } catch (refused: ReaderFailure) {
                    buildJsonObject { put("failure", refused.reason) }
                }
            })
        }

        private fun payload(c: SharedCommand) = buildJsonObject {
            put("command", commandJson(c)); put("payload", Json.encodeToString(SharedCommand.serializer(), c))
        }

        fun build() = buildJsonObject {
            put("rule", "changeShared after sharedSnapshot (reading/SharedReading.kt), and the receipt's request")
            putJsonArray("payloads") {
                add(payload(command("play")))
                add(payload(command("heartbeat", offset = 0, observed = 12)))
                add(payload(command("speed", offset = 7, wpm = 2400, observed = 9)))
            }
            val playing = SessionRow(playing = true, evidenceOffset = 8, evidenceAt = NOW - 20_000)
            val pause = command("pause", offset = 20)
            putJsonArray("cases") {
                add(case("the same command again is answered as before", SessionRow(revision = 4), pause,
                    receipt = Triple("web", pause.let { Json.encodeToString(SharedCommand.serializer(), it) }, 4)))
                add(case("an operation the other side used", SessionRow(revision = 4), pause,
                    receipt = Triple("tv", Json.encodeToString(SharedCommand.serializer(), pause), 4)))
                add(case("an operation used for another command", SessionRow(revision = 4), pause,
                    receipt = Triple("web", Json.encodeToString(SharedCommand.serializer(), command("pause", offset = 21)), 4)))
                add(case("another epoch", SessionRow(), command("pause", offset = 20, epoch = OTHER_EPOCH)))
                add(case("another revision", SessionRow(), command("pause", offset = 20, revision = 2)))
                add(case("the writer pauses where it is", playing, pause))
                add(case("the side that doesn't write", playing, pause, actor = "tv"))
                add(case("a writer whose lease ran out", SessionRow(lease = NOW), pause))
                add(case("an open offer holds the session", SessionRow(pending = "tv", pendingUntil = NOW + 5_000), pause))
                add(case("a lapsed offer holds nothing", SessionRow(pending = "tv", pendingUntil = NOW), pause))
                add(case("a heartbeat goes on while an offer is open", SessionRow(pending = "tv", pendingUntil = NOW + 5_000),
                    command("heartbeat", offset = 30)))
                add(case("the writer takes its offer back", SessionRow(pending = "tv", pendingUntil = NOW + 5_000),
                    command("cancel_offer", offset = 12)))
                add(case("the side offered accepts", SessionRow(pending = "tv", pendingUntil = NOW + 5_000), command("accept"), actor = "tv"))
                add(case("the writer can't accept its own offer", SessionRow(pending = "tv", pendingUntil = NOW + 5_000), command("accept")))
                add(case("an offer that lapsed can't be accepted", SessionRow(pending = "tv", pendingUntil = NOW), command("accept"), actor = "tv"))
                add(case("the browser reclaims a session the TV left", SessionRow(writer = "tv", lease = NOW - 1), command("reclaim")))
                add(case("the TV can't reclaim", SessionRow(writer = "web", lease = NOW - 1), command("reclaim"), actor = "tv"))
                add(case("nothing to reclaim while the lease holds", SessionRow(writer = "tv"), command("reclaim")))
                add(case("play from the resume offset", SessionRow(resume = 12), command("play")))
                add(case("play while playing", playing, command("play")))
                add(case("play while the reader's own device writes", SessionRow(), command("play"), busy = "solo"))
                add(case("play while another TV's session plays", SessionRow(), command("play"), busy = "shared"))
                add(case("the TV plays once it writes", SessionRow(writer = "tv"), command("play"), actor = "tv"))
                add(case("next turns to the next section's start", SessionRow(checkpointRevision = 1), command("next"), place = "c1.xhtml" to (5 to 1)))
                add(case("no section after the last", SessionRow(href = "c2.xhtml", offset = 0, resume = 0), command("next")))
                add(case("next passes a section without text", SessionRow(), command("next"), sections = listOf(c1, art, c2)))
                add(case("a place inside a surrogate pair", SessionRow(), command("pause", offset = 2)))
                add(case("a place at the section's end", SessionRow(), command("pause", offset = c1.text.length)))
                add(case("a negative place", SessionRow(), command("pause", offset = -1)))
                add(case("a place saved elsewhere meanwhile", SessionRow(), pause, place = "c1.xhtml" to (5 to 2)))
                add(case("the place this operation saved before", SessionRow(checkpointRevision = 1), pause,
                    place = "c1.xhtml" to (20 to 2), placeReceipt = Receipt("edition", "c1.xhtml", 20, 1, 2)))
                add(case("an operation another save used", SessionRow(checkpointRevision = 1), pause,
                    place = "c1.xhtml" to (20 to 2), placeReceipt = Receipt("edition", "c1.xhtml", 30, 1, 2)))
                add(case("a heartbeat counts what was watched long enough", playing, command("heartbeat", offset = 40, observed = 24)))
                add(case("a heartbeat too soon counts nothing", playing.copy(evidenceAt = NOW - 100),
                    command("heartbeat", offset = 40, observed = 24)))
                add(case("watched past the new place", playing, command("pause", offset = 20, observed = 24)))
                add(case("finish may count to the section's end", playing, command("finish", offset = 20, observed = c1.text.length)))
                add(case("an end before the last observation", playing, command("heartbeat", offset = 40, observed = 8)))
                add(case("an observed stretch of blank text", playing.copy(evidenceOffset = c1.text.length - 3),
                    command("finish", offset = 20, observed = c1.text.length)))
                add(case("nothing observed yet", SessionRow(playing = true), command("heartbeat", offset = 40, observed = 24)))
                add(case("observations while paused count nothing",
                    SessionRow(evidenceOffset = 8, evidenceAt = NOW - 20_000), command("pause", offset = 30, observed = 24)))
                add(case("a place moved elsewhere stops the count", playing.copy(checkpointRevision = 1),
                    command("speed", offset = 30, wpm = 600, observed = 24), place = "c1.xhtml" to (5 to 2)))
                add(case("a new speed counts at the old one and starts again", playing,
                    command("speed", offset = 30, wpm = 600, observed = 24), existing = listOf(Range("c1.xhtml", 0, 10))))
                add(case("a new speed while paused", SessionRow(), command("speed", offset = 12, wpm = 120)))
                add(case("a heartbeat while paused keeps the resume offset", SessionRow(resume = 12), command("heartbeat", offset = 30)))
                add(case("the browser offers the TV the session", playing, command("offer", offset = 30)))
                add(case("the TV offers the browser the session", SessionRow(writer = "tv"), command("offer", offset = 30), actor = "tv"))
                add(case("another boot resets the session first", SessionRow(boot = "old-boot", playing = true), pause))
                add(case("a playing session whose lease ran out resets first", SessionRow(playing = true, lease = NOW), pause))
                add(case("a reset session still answers a receipt", SessionRow(boot = "old-boot", revision = 4), pause,
                    receipt = Triple("web", Json.encodeToString(SharedCommand.serializer(), pause), 4)))
                add(case("a paused session from this boot is kept", SessionRow(lease = NOW - 5_000), command("reclaim")))
            }
        }
    }

    private companion object {
        val PHONE = "phone".encodeToByteArray()
        val GONE = "gone".encodeToByteArray()
        const val NOW = 1_700_000_000_000L
        const val EPOCH = "6d8f6d5e-6c1a-4c55-9b0e-4ff4b9a7a001"
        const val OTHER_EPOCH = "6d8f6d5e-6c1a-4c55-9b0e-4ff4b9a7a002"
        const val OPERATION = "7e0c1f2a-3b4c-4d5e-8f60-718293a4b5c6"
        val TV = "tv".encodeToByteArray()
        val SECOND_PHONE = "second-phone".encodeToByteArray()
    }
}
