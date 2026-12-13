package wordperch.server

import java.io.ByteArrayOutputStream
import java.sql.SQLException
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.verifier
import wordperch.server.library.*
import kotlinx.serialization.json.Json
import wordperch.server.metadata.*
import wordperch.server.providers.*
import wordperch.server.study.*
import kotlin.test.*

/** Exercise the production worker through loopback Kavita and model transports, including the dispatch boundary. */
class BackgroundIntelligenceTest {
    @get:Rule val directory = TemporaryFolder()
    private fun scenario(test: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { withTimeout(15_000) { it.test() } }
    }

    private fun IntelligenceFixture.schedule(enabled: Boolean) = store.transaction {
        changeProviderGrant(it, source.id, "one", provider.profile, LocalProviderGrantUpdate(true, enabled), studyJobTime())
    }

    private suspend fun IntelligenceFixture.claim(scheduled: Boolean = false): StudyWork {
        reply = """{"question":"Who received the key?","quote":"Mara left the old iron key with Jory by the river."}"""
        val now = studyJobTime()
        val request = QueueStudyPrompt("a.xhtml", true, UUID.randomUUID().toString(), if (scheduled) now - 1 else null)
        if (scheduled) {
            schedule(true)
            store.transaction { queueStudyJob(it, "one", verifier(reader), "edition", request, provider.profile, now - 10) }
        } else library.enqueueStudy(reader, "edition", request, provider)
        return store.transaction { checkNotNull(claimStudyJob(it, now)) }
    }

    @Test fun cancellationDuringPinCheckDoesNotDispatch() = scenario {
        val work = claim()
        onPin = { store.transaction { cancelStudyJob(it, "one", work.edition, work.id, studyJobTime()) } }
        assertEquals("study_job_fenced", assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }.reason)
        assertTrue(calls.isEmpty())
        assertTrue(library.modelUsage(reader).isEmpty())
        assertEquals("cancelled", library.studyJobState(reader, work.edition, work.id, false).state)
    }

    @Test fun sameSecondRegrantDoesNotReviveInFlightScheduledRequest() = scenario {
        val work = claim(scheduled = true)
        onChat = { schedule(false); schedule(true) }
        assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }
        val job = library.studyJobState(reader, work.edition, work.id, false)
        assertEquals("cancelled", job.state)
        assertNull(job.result)
        assertEquals("cancelled", library.modelUsage(reader).single().state)
        assertTrue(library.modelUsage(other).isEmpty())
        assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }
        assertEquals(1, calls.size)
    }

    @Test fun alteredClaimAndExpiredLeaseFailBeforeDispatch() = scenario {
        val work = claim()
        for (bad in listOf(work.copy(reader = "two"), work.copy(session = verifier(other)), work.copy(fence = "stale"),
            work.copy(href = "other.xhtml"), work.copy(scheduledAt = studyJobTime()))) {
            assertFailsWith<ReaderFailure> { library.runStudyWork(bad, provider) }
        }
        store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE study_prompt_job SET lease_until=0") } }
        assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }
        assertTrue(calls.isEmpty())
        assertTrue(library.modelUsage(reader).isEmpty())
    }

    @Test fun oneAuthorizedQuestionAndOneReceiptSurviveReplay() = scenario {
        val work = claim(scheduled = true)
        library.runStudyWork(work, provider)
        val job = library.studyJobState(reader, work.edition, work.id, false)
        assertEquals("succeeded", job.state)
        assertEquals("Who received the key?", job.result?.question)
        assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }
        assertEquals(1, calls.size)
        val receipt = library.modelUsage(reader).single()
        assertEquals(work.id, receipt.id)
        assertEquals("completed", receipt.state)
        assertEquals("study_prompt", receipt.task)
        assertFalse(receipt.toString().contains("Mara"))
    }

    @Test fun receiptWriteFailureRollsBackTheQuestionAndPreventsRedispatch() = scenario {
        val work = claim()
        store.transaction { db -> db.createStatement().use {
            it.execute("""CREATE TRIGGER fail_receipt BEFORE UPDATE OF state ON ai_operation WHEN NEW.state='completed'
                BEGIN SELECT RAISE(ABORT, 'simulated write failure'); END""")
        } }
        assertFailsWith<SQLException> { library.runStudyWork(work, provider) }
        val job = library.studyJobState(reader, work.edition, work.id, false)
        assertNull(job.result)
        assertEquals("failed", library.modelUsage(reader).single().state)
        assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }
        assertEquals(1, calls.size)
    }

    @Test fun changedEditionDiscardsTheReply() = scenario {
        val work = claim()
        onChat = { store.transaction { db -> db.createStatement().use {
            it.execute("INSERT INTO reading_edition VALUES('new','book','replacement','text-v1')")
        } } }
        assertEquals("source_changed_reselect", assertFailsWith<ReaderFailure> { library.runStudyWork(work, provider) }.reason)
        assertNull(library.studyJobState(reader, work.edition, work.id, false).result)
        assertEquals("failed", library.modelUsage(reader).single().state)
        assertEquals(1, calls.size)
    }

    @Test fun maintenanceWithoutAnAdapterRetainsUncertainOutcomesAndNeverRetries() = scenario {
        val work = claim()
        val now = studyJobTime()
        store.transaction { db ->
            Intelligence.record(db, "one", "book", "study_prompt", "fixture", now, work.id)
            Intelligence.record(db, "two", "book", "ask", "fixture", now + 1, "active")
            expireStudyJobs(db, now + 900)
            Intelligence.expireReceipts(db, now + 900)
            assertEquals("provider_outcome_unknown", studyJob(db, "one", work.edition, work.id, now + 900).reason)
            assertNull(claimStudyJob(db, now + 900))
            assertFalse(Intelligence.settle(db, "one", work.id, "completed", now + 901))
            assertEquals("unknown", Intelligence.usage(db, "one", now + 901).single().state)
            assertEquals("started", Intelligence.usage(db, "two", now + 901).single().state)
            Intelligence.expireReceipts(db, now + 31 * 86400)
            assertTrue(Intelligence.usage(db, "one", now).isEmpty())
        }
        assertTrue(calls.isEmpty())
    }

    private fun IntelligenceFixture.chapterBook() {
        epub = ByteArrayOutputStream().also { bytes ->
            ZipOutputStream(bytes).use { zip ->
                fun entry(name: String, content: String) {
                    zip.putNextEntry(ZipEntry(name))
                    zip.write(content.encodeToByteArray())
                    zip.closeEntry()
                }
                entry("mimetype", "application/epub+zip")
                entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>""")
                entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><manifest>
                    <item id="a" href="a.xhtml" media-type="application/xhtml+xml"/>
                    <item id="b" href="b.xhtml" media-type="application/xhtml+xml"/>
                    </manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>""")
                for (name in listOf("a", "b")) entry("$name.xhtml", "<html><body><p>$text</p></body></html>")
            }
        }.toByteArray()
        reply = """{"summary":"Mara trusted Jory with her key.","quote":"Mara left the old iron key with Jory by the river."}"""
    }

    private suspend fun IntelligenceFixture.chapters(shared: Boolean = false): ClaimedMetadataJob {
        chapterBook()
        if (shared) store.transaction { setCuratorGrant(it, source.id, "one", true, studyJobTime()) }
        library.createMetadataBatchForReader(reader, CreateMetadataBatchRequest(
            UUID.randomUUID().toString(), listOf(MetadataSelectionItem("book")),
            visibility = if (shared) "shared" else "private", consent = true,
        ), ProviderRegistry(models))
        return store.transaction { checkNotNull(claimMetadataJob(it, studyJobTime())) }
    }

    private fun IntelligenceFixture.revisions() = store.transaction { db ->
        db.createStatement().use { stmt ->
            stmt.executeQuery("SELECT count(*) FROM enrichment_field_revision").use { check(it.next()); it.getInt(1) }
        }
    }

    private fun once(at: Long) = CreateMetadataScheduleRequest(
        listOf(MetadataSelectionItem("book")), "once", "00:00", runAtUtc = at, zoneId = "UTC", consent = true,
    )

    @Test fun interactiveAndCuratorRightsDoNotConferSchedulingOrPrivateNotes() = scenario {
        store.transaction { setCuratorGrant(it, source.id, "one", true, studyJobTime()) }
        val due = studyJobTime() + 120
        val prompt = QueueStudyPrompt("a.xhtml", true, UUID.randomUUID().toString(), due)
        assertEquals("study_schedule_grant_required", assertFailsWith<ReaderFailure> {
            library.enqueueStudy(reader, "edition", prompt, provider)
        }.reason)
        assertEquals("study_schedule_grant_required", assertFailsWith<ReaderFailure> {
            library.createMetadataScheduleForReader(reader, once(due).copy(visibility = "shared"), ProviderRegistry(models))
        }.reason)
        val otherNote = library.notebook(other, false, null, null).notes.single().id
        assertEquals("note_not_found", assertFailsWith<ReaderFailure> { library.noteRevisions(reader, otherNote) }.reason)
        assertNotEquals(otherNote, library.notebook(reader, false, null, null).notes.single().id)
        assertTrue(library.listMetadataSchedulesForReader(reader).isEmpty())
        assertNull(store.transaction { claimStudyJob(it, due) })
        assertTrue(library.modelUsage(reader).isEmpty())
        assertTrue(calls.isEmpty())
    }

    @Test fun scheduledRevocationDuringInferenceSurvivesRestartAndDuplicateDelivery() = scenario {
        chapterBook()
        schedule(true)
        val due = studyJobTime() + 120
        val registry = ProviderRegistry(models)
        val plan = library.createMetadataScheduleForReader(reader, once(due), registry)
        val work = store.transaction { db ->
            dispatchDueMetadataSchedules(db, due).single()
            checkNotNull(claimMetadataJob(db, due))
        }
        onChat = { schedule(false) }
        library.runMetadataJobWork(work, registry)
        assertEquals("cancelled", store.transaction { getMetadataJob(it, "one", work.id) }.state)
        val receipt = library.modelUsage(reader).single()
        assertEquals("cancelled", receipt.state)
        assertEquals(0, revisions())
        restartLibrary()
        assertTrue(library.readMetadataScheduleForReader(reader, plan.id).paused)
        assertEquals("study_schedule_grant_required", assertFailsWith<ReaderFailure> {
            library.retryMetadataJobForReader(reader, work.id)
        }.reason)
        schedule(true)
        assertEquals("study_schedule_grant_required", assertFailsWith<ReaderFailure> {
            library.retryMetadataJobForReader(reader, work.id)
        }.reason)
        library.runMetadataJobWork(work, registry)
        assertTrue(store.transaction { dispatchDueMetadataSchedules(it, due + 60) }.isEmpty())
        assertNull(store.transaction { claimMetadataJob(it, due + 60) })
        assertEquals(listOf(receipt), library.modelUsage(reader))
        assertTrue(library.modelUsage(other).isEmpty())
        assertEquals(1, calls.size)
        assertFalse(calls.single().contains("secret-notebook"))
        assertEquals(0, revisions())
    }

    @Test fun multiChapterJobCommitsEachAnswerAndTheFinalStateOnce() = scenario {
        val work = chapters()
        library.runMetadataJobWork(work, ProviderRegistry(models))
        val job = store.transaction { getMetadataJob(it, "one", work.id) }
        assertEquals("succeeded", job.state, job.reason)
        assertEquals(2, job.completedStages)
        assertEquals(2, job.totalStages)
        restartLibrary()
        library.runMetadataJobWork(work, ProviderRegistry(models))
        assertEquals(2, calls.size)
        assertEquals(2, revisions())
        assertEquals(listOf("completed", "completed"), library.modelUsage(reader).map { it.state })
    }

    @Test fun sharedRevocationDuringSecondChapterKeepsOnlyTheCommittedChapter() = scenario {
        val work = chapters(shared = true)
        onChat = {
            if (calls.size == 2) store.transaction { db ->
                setCuratorGrant(db, source.id, "one", false, studyJobTime())
                setCuratorGrant(db, source.id, "one", true, studyJobTime())
            }
        }
        library.runMetadataJobWork(work, ProviderRegistry(models))
        val job = store.transaction { getMetadataJob(it, "one", work.id) }
        assertEquals("cancelled", job.state, job.reason)
        assertEquals(1, job.completedStages)
        assertEquals(2, job.totalStages)
        assertEquals(1, revisions())
        assertEquals(listOf("cancelled", "completed"), library.modelUsage(reader).map { it.state })
        assertEquals(2, calls.size)
    }

    @Test fun forgottenBookCannotRepublishAndLeavesOtherReadersAndOtherBooksAlone() = scenario {
        val prompt = claim()
        library.runStudyWork(prompt, provider)
        val work = chapters()
        val now = studyJobTime()
        store.transaction { db ->
            val note = saveStudyNote(db, "one", "edition", prompt.id, now)
            db.createStatement().use {
                it.execute("INSERT INTO legacy_note_receipt VALUES('test',X'00','${note.id}','[]')")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('keep','${source.id}',2)")
            }
            for (user in listOf("one", "two")) {
                createMetadataSchedule(db, user, CreateMetadataScheduleRequest(
                    items = listOf(MetadataSelectionItem("book"), MetadataSelectionItem("keep")),
                    rule = "daily", localTime = "09:00", zoneId = "UTC", consent = true,
                ), provider.profile, now)
            }
        }
        onChat = { store.transaction { ReaderAccountStore.forgetBook(it, "one", "book") } }
        library.runMetadataJobWork(work, ProviderRegistry(models))
        assertEquals(2, calls.size)
        assertEquals(0, revisions())
        assertTrue(library.modelUsage(reader).isEmpty())
        assertTrue(library.listMetadataBatchesForReader(reader).batches.isEmpty())
        store.transaction { db ->
            assertNull(latestStudyJob(db, "one", "edition", prompt.href, now))
            assertTrue(listStudyNotes(db, "one", "edition").isEmpty())
            assertEquals(listOf("keep"), listMetadataSchedules(db, "one").single().items.map { it.seriesId })
            assertEquals(listOf("book", "keep"), listMetadataSchedules(db, "two").single().items.map { it.seriesId })
            assertEquals(1, ReaderNoteStore.forBook(db, "two", "book").size)
        }
    }

    @Test fun deletingProfilePreservesPublishedSharedWorkAndRemovesPrivateWork() = scenario {
        val shared = chapters(shared = true)
        library.runMetadataJobWork(shared, ProviderRegistry(models))
        val personal = chapters()
        library.runMetadataJobWork(personal, ProviderRegistry(models))
        assertEquals(4, revisions())
        library.deleteProfile(reader)
        assertEquals(2, revisions())
        store.transaction { db ->
            assertFalse(isCurator(db, "one"))
            assertFalse(canUseProvider(db, "one", provider.profile))
            assertTrue(Intelligence.usage(db, "one", studyJobTime()).isEmpty())
            assertFailsWith<ReaderFailure> { getMetadataJob(db, "one", shared.id) }
            db.createStatement().use { sql ->
                sql.executeQuery("SELECT DISTINCT audience FROM enrichment_field_revision").use {
                    assertTrue(it.next())
                    assertEquals("shared", it.getString(1))
                    assertFalse(it.next())
                }
            }
        }
    }

    @Test fun replayOfMixedBookSuggestionsCannotRetrieveAForgottenNote() = scenario {
        store.transaction { db ->
            val note = ReaderNoteStore.forBook(db, "one", "book").single()
            val keep = note.copy(id = "other-note", bookId = "other-book", quote = "other")
            val result = SuggestionsAccepted(listOf("sample"), listOf(note, keep))
            val operation = UUID.randomUUID().toString()
            db.prepareStatement("INSERT INTO note_operation VALUES('one',?,?,1)").use {
                it.setString(1, operation)
                it.setString(2, Json.encodeToString(result))
                it.executeUpdate()
            }
            ReaderAccountStore.forgetBook(db, "one", "book")
            val replay = NoteSuggestionStore.accept(db, "one", listOf("sample"), operation, 2)
            assertEquals(listOf(keep), replay.changed)
            assertEquals(result.accepted, replay.accepted)
        }
    }
}
