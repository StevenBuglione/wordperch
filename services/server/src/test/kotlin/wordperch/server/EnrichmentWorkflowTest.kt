package wordperch.server

import wordperch.server.content.sha256
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.installSource
import wordperch.server.metadata.*
import wordperch.server.reading.saveRange
import wordperch.server.study.LocalProviderGrantUpdate
import wordperch.server.study.canUseProvider
import wordperch.server.study.changeProviderGrant
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.reader.ReadRange
import java.io.ByteArrayOutputStream
import java.sql.Connection
import java.time.Instant
import java.time.ZonedDateTime
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class EnrichmentWorkflowTest {
    @get:Rule val folder = TemporaryFolder()

    private fun seedStore(name: String = "a"): Triple<Store, String, List<String>> {
        val root = folder.root.toPath().resolve(name)
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val sourceId = store.transaction { db ->
            val src = installSource(db, 1, "https://fixtures.example/$name", null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('bob','${src.id}',2,'Bob',X'00',1)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('series-a','${src.id}',101)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('series-b','${src.id}',102)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('series-c','${src.id}',103)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('series-d','${src.id}',104)")
            }
            changeProviderGrant(db, src.id, "alice", "local@pin", LocalProviderGrantUpdate(true), 1)
            src.id
        }
        val editionId = "edition-$name"
        val ch1 = "Harbor bells rang at dawn across the pier."
        val ch2 = "The ferry crossed the narrow gray channel."
        val ch3 = "Captain Mira revealed the hidden compass key. Harbor bells rang at dawn across the pier."
        store.transaction { db ->
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO reading_edition VALUES('$editionId','series-b','${"b".repeat(64)}','wp-epub-text-1')")
                sql.execute("INSERT INTO reading_resource VALUES('$editionId','ch1.xhtml','$ch1','${sha256(ch1.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_resource VALUES('$editionId','ch2.xhtml','$ch2','${sha256(ch2.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_resource VALUES('$editionId','ch3.xhtml','$ch3','${sha256(ch3.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_block VALUES('$editionId','b1','ch1.xhtml',0,0,${ch1.length},'${sha256(ch1.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_block VALUES('$editionId','b2','ch2.xhtml',1,0,${ch2.length},'${sha256(ch2.encodeToByteArray())}')")
                sql.execute("INSERT INTO reading_block VALUES('$editionId','b3','ch3.xhtml',2,0,${ch3.length},'${sha256(ch3.encodeToByteArray())}')")
            }
        }
        return Triple(store, sourceId, listOf(editionId, ch1, ch2, ch3))
    }

    @Test
    fun aReaderListsTheirBatchesAndTheAdminSeesEveryJobAndRetriesOne() {
        val (store, _, _) = seedStore("admin")
        val alice = store.transaction { db ->
            createMetadataBatch(db, "alice", CreateMetadataBatchRequest(UUID.randomUUID().toString(),
                listOf(MetadataSelectionItem("series-a"), MetadataSelectionItem("series-c")), consent = true), "local@pin", 1_000)
        }
        val bob = store.transaction { db ->
            createMetadataBatch(db, "bob", CreateMetadataBatchRequest(UUID.randomUUID().toString(), listOf(MetadataSelectionItem("series-d")),
                consent = true), "local@pin", 2_000)
        }
        store.dataSource.connection.use { db ->
            assertEquals(listOf(alice.id), listMetadataBatches(db, "alice").batches.map { it.id }, "a reader sees only their own batches")
            assertEquals(listOf(bob.id), listMetadataBatches(db, "bob").batches.map { it.id })
            val all = adminMetadataJobs(db)
            assertEquals(3, all.jobs.size)
            assertEquals(3, all.queued)
            assertEquals(setOf("Alice", "Bob"), all.jobs.map { it.reader }.toSet())
            assertEquals("A book no longer on the server", all.jobs.first { it.seriesId == "series-d" }.title)
        }
        // One book fails; the admin retries it without touching the others.
        val failing = alice.jobs.first { it.seriesId == "series-c" }
        store.transaction { db -> db.createStatement().use { it.execute("UPDATE metadata_job SET state='failed', reason='model_out_of_memory' WHERE id='${failing.id}'") } }
        store.transaction { db ->
            val owner = metadataJobOwner(db, failing.id)
            assertEquals("alice", owner)
            assertEquals("queued", retryMetadataJob(db, owner, failing.id, 3_000).state)
        }
        store.dataSource.connection.use { db ->
            val jobs = adminMetadataJobs(db).jobs.associateBy { it.id }
            assertEquals(2, jobs.getValue(failing.id).attempt)
            assertTrue(jobs.values.filter { it.id != failing.id }.all { it.attempt == 1 && it.state == "queued" })
            assertEquals("metadata_job_not_found", assertFailsWith<ReaderFailure> { metadataJobOwner(db, UUID.randomUUID().toString()) }.reason)
        }
    }

    @Test
    fun enr02AndEnr03BatchSelectionIdempotencySourcePinningAndFencing() {
        val (store, _, meta) = seedStore("batch")
        val editionB = meta[0]
        val op1 = UUID.randomUUID().toString()
        val request = CreateMetadataBatchRequest(
            operationId = op1,
            items = listOf(
                MetadataSelectionItem("series-a"), // never-opened
                MetadataSelectionItem("series-b", editionB), // already prepared
            ),
            consent = true,
        )

        val first = store.transaction { db -> createMetadataBatch(db, "alice", request, "local@pin", 1_000) }
        assertEquals(2, first.jobs.size)
        assertEquals(2, first.pending)
        assertTrue(first.jobs.none { it.seriesId == "series-c" })

        // Identical retry returns exact same batch.
        val replay = store.transaction { db -> createMetadataBatch(db, "alice", request, "local@pin", 1_001) }
        assertEquals(first.id, replay.id)

        // Same operationId with different selection returns 409 operation_reused.
        assertEquals("operation_reused", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                createMetadataBatch(db, "alice", request.copy(items = listOf(MetadataSelectionItem("series-c"))), "local@pin", 1_002)
            }
        }.reason)

        // Claim unprepared A, bind its first sha, then verify changed bytes block on retry.
        val claimedA = checkNotNull(store.transaction { db -> claimMetadataJob(db, 1_010) })
        assertEquals("series-a", claimedA.seriesId)
        val shaA1 = "a".repeat(64)
        store.transaction { db ->
            db.createStatement().use {
                it.execute("INSERT INTO reading_edition VALUES('edition-a1','series-a','$shaA1','wp-epub-text-1')")
            }
            assertTrue(bindMetadataJobEdition(db, claimedA, "edition-a1", shaA1, 1_011))
            assertTrue(finishMetadataJob(db, claimedA, "failed", 0, 1, "transient_error", 1_012))
        }
        val retriedA = store.transaction { db -> retryMetadataJob(db, "alice", claimedA.id, 1_020) }
        assertEquals(2, retriedA.attempt)
        assertEquals("queued", retriedA.state)
        assertEquals(shaA1, retriedA.pinnedSourceSha256)

        // Claim retried A, try binding different source bytes -> blocked with source_changed_reselect.
        val claimedA2 = checkNotNull(store.transaction { db -> claimMetadataJob(db, 1_021) })
        assertEquals(claimedA.id, claimedA2.id)
        val boundChanged = store.transaction { db -> bindMetadataJobEdition(db, claimedA2, "edition-a2", "d".repeat(64), 1_022) }
        assertFalse(boundChanged)
        val afterChanged = store.transaction { db -> getMetadataJob(db, "alice", claimedA.id) }
        assertEquals("blocked", afterChanged.state)
        assertEquals("source_changed_reselect", afterChanged.reason)

        // Claim B and cancel while running; late completion from cancelled worker must be rejected by fence.
        val claimedB = checkNotNull(store.transaction { db -> claimMetadataJob(db, 1_030) })
        assertEquals("series-b", claimedB.seriesId)
        store.transaction { db -> cancelMetadataJob(db, "alice", claimedB.id, 1_035) }
        assertFalse(store.transaction { db -> finishMetadataJob(db, claimedB, "succeeded", 1, 1, null, 1_036) })
        assertEquals("cancelled", store.transaction { db -> getMetadataJob(db, "alice", claimedB.id).state })

        // Lease expiry marks running work blocked/provider_outcome_unknown and requires explicit retry.
        val batch2 = store.transaction { db ->
            createMetadataBatch(db, "alice", CreateMetadataBatchRequest(
                operationId = UUID.randomUUID().toString(),
                items = listOf(MetadataSelectionItem("series-b", editionB)),
                consent = true,
            ), "local@pin", 2_000)
        }
        val running = checkNotNull(store.transaction { db -> claimMetadataJob(db, 2_001) })
        assertEquals(batch2.jobs.single().id, running.id)
        assertNull(store.transaction { db -> claimMetadataJob(db, 2_200) })
        val expired = store.transaction { db -> getMetadataJob(db, "alice", running.id) }
        assertEquals("blocked", expired.state)
        assertEquals("provider_outcome_unknown", expired.reason)
        assertFalse(store.transaction { db -> finishMetadataJob(db, running, "succeeded", 1, 1, null, 2_201) })
    }

    @Test
    fun enr04SpoilerBoundaryEnforcesContiguousCoverageAndReaderIsolation() {
        val (store, sourceId, meta) = seedStore("spoiler")
        val edition = meta[0]
        val ch1 = meta[1]
        val ch2 = meta[2]
        val ch3 = meta[3]

        // Publish a shared ch3 card that cites an early ch1 quote, plus a private card for Alice.
        store.transaction { db ->
            setCuratorGrant(db, sourceId, "alice", true, 100)
            publishEnrichmentRevision(
                db = db, edition = edition, audience = "shared", ownerPrincipal = "alice",
                fieldKey = "chapter/ch3/reveal", origin = "generated",
                valueText = "Captain Mira holds the secret compass key.",
                quote = ch1, quoteHref = "ch1.xhtml", quoteStart = 0, quoteEnd = ch1.length,
                maxInputSpineIndex = 2, maxInputHref = "ch3.xhtml", maxInputEndUtf16 = ch3.length,
                language = "en", recipe = "chapter_summary", providerProfile = "local@pin",
                protected = false, editorPrincipal = "alice", now = 100,
            )
            publishEnrichmentRevision(
                db = db, edition = edition, audience = "private", ownerPrincipal = "alice",
                fieldKey = "chapter/ch1/summary", origin = "generated",
                valueText = "Dawn arrives at the harbor.",
                quote = ch1, quoteHref = "ch1.xhtml", quoteStart = 0, quoteEnd = ch1.length,
                maxInputSpineIndex = 0, maxInputHref = "ch1.xhtml", maxInputEndUtf16 = ch1.length,
                language = "en", recipe = "chapter_summary", providerProfile = "local@pin",
                protected = false, editorPrincipal = "alice", now = 100,
            )
        }

        // Bob has read ch1 and skipped ch2 to read ch3: ch3 reveal MUST remain hidden!
        store.transaction { db ->
            saveRange(db, "bob", edition, "ch1.xhtml", ch1, ReadRange(0, ch1.length))
            saveRange(db, "bob", edition, "ch3.xhtml", ch3, ReadRange(0, ch3.length))
        }
        val bobSkipped = store.transaction { db -> readEnrichments(db, "bob", edition) }
        assertTrue(bobSkipped.fields.isEmpty(), "Skipped ch2 must block ch3 reveal and Alice's private card")

        // Once Bob reads ch2 contiguously, the shared ch3 reveal becomes visible (still no Alice private card).
        store.transaction { db ->
            saveRange(db, "bob", edition, "ch2.xhtml", ch2, ReadRange(0, ch2.length))
        }
        val bobContiguous = store.transaction { db -> readEnrichments(db, "bob", edition) }
        assertEquals(listOf("chapter/ch3/reveal"), bobContiguous.fields.map { it.fieldKey })

        // Non-curator Bob cannot edit shared fields.
        assertEquals("curator_grant_required", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                editEnrichmentField(db, "bob", edition, "chapter/ch3/reveal",
                    EnrichmentEditRequest("shared", 1, UUID.randomUUID().toString(), valueText = "Unauthorized edit"), 200)
            }
        }.reason)
    }

    @Test
    fun enr06DstSpringGapFallOverlapCoalescingAndScheduleEtag() {
        val (store, source, meta) = seedStore("sched")
        val editionB = meta[0]

        // Spring-forward gap in America/New_York: 2026-03-08 02:30 does not exist -> skips to 2026-03-09 02:30 EDT.
        val beforeGap = ZonedDateTime.parse("2026-03-07T03:00:00-05:00[America/New_York]").toEpochSecond()
        val afterGap = nextRecurringInstantUtc("daily", "02:30", null, "America/New_York", beforeGap)
        assertEquals(
            ZonedDateTime.parse("2026-03-09T02:30:00-04:00[America/New_York]").toEpochSecond(),
            afterGap,
        )

        // Fall-back overlap in America/New_York: 2026-11-01 01:30 occurs twice -> fires once at earlier offset (-04:00),
        // and the following instant advances to 2026-11-02 01:30 EST (-05:00).
        val beforeOverlap = ZonedDateTime.parse("2026-10-31T02:00:00-04:00[America/New_York]").toEpochSecond()
        val overlapFire = nextRecurringInstantUtc("daily", "01:30", null, "America/New_York", beforeOverlap)
        assertEquals(
            ZonedDateTime.parse("2026-11-01T01:30:00-04:00[America/New_York]").toEpochSecond(),
            overlapFire,
        )
        val afterOverlap = nextRecurringInstantUtc("daily", "01:30", null, "America/New_York", overlapFire)
        assertEquals(
            ZonedDateTime.parse("2026-11-02T01:30:00-05:00[America/New_York]").toEpochSecond(),
            afterOverlap,
        )

        // Create a daily schedule for {series-a, series-b}; downtime across 3 days coalesces into 1 batch with 2 skipped.
        val t0 = ZonedDateTime.parse("2026-05-01T08:00:00Z").toEpochSecond()
        val schedule = store.transaction { db ->
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true, true), t0)
            createMetadataSchedule(db, "alice", CreateMetadataScheduleRequest(
                items = listOf(MetadataSelectionItem("series-a"), MetadataSelectionItem("series-b", editionB)),
                rule = "daily", localTime = "09:00", zoneId = "UTC", consent = true,
            ), "local@pin", t0)
        }
        assertEquals(ZonedDateTime.parse("2026-05-01T09:00:00Z").toEpochSecond(), schedule.nextRunUtc)

        // Simulate downtime until May 3 10:00Z (May 1, May 2, May 3 09:00Z all due -> 1 batch, 2 skipped).
        val afterDowntime = ZonedDateTime.parse("2026-05-03T10:00:00Z").toEpochSecond()
        val batches = store.transaction { db -> dispatchDueMetadataSchedules(db, afterDowntime) }
        assertEquals(1, batches.size)
        assertEquals(setOf("series-a", "series-b"), batches.single().jobs.map { it.seriesId }.toSet())
        // Re-running dispatch at the same instant produces zero duplicate batches.
        assertTrue(store.transaction { db -> dispatchDueMetadataSchedules(db, afterDowntime) }.isEmpty())

        val updatedView = store.transaction { db -> getMetadataSchedule(db, "alice", schedule.id) }
        assertEquals(2, updatedView.skippedMissedCount)
        assertEquals(ZonedDateTime.parse("2026-05-04T09:00:00Z").toEpochSecond(), updatedView.nextRunUtc)

        // Stale ETag update fails with 409 schedule_changed.
        assertEquals("schedule_changed", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                updateMetadataSchedule(db, "alice", schedule.id, UpdateMetadataScheduleRequest("wrong-etag", paused = true), afterDowntime)
            }
        }.reason)

        // Deleting schedule prevents future runs while reporting still-active accepted jobs.
        val deleted = store.transaction { db -> deleteMetadataSchedule(db, "alice", schedule.id) }
        assertTrue(deleted.deleted)
        assertEquals(2, deleted.activeJobs.size)
    }

    @Test
    fun enr07ProtectedEditsConcurrencyAndPortableZipExportImport() {
        val (store1, _, meta1) = seedStore("inst1")
        val edition1 = meta1[0]
        val ch1 = meta1[1]

        store1.transaction { db ->
            saveRange(db, "alice", edition1, "ch1.xhtml", ch1, ReadRange(0, ch1.length))
            publishEnrichmentRevision(
                db = db, edition = edition1, audience = "private", ownerPrincipal = "alice",
                fieldKey = "chapter/ch1/summary", origin = "generated",
                valueText = "Initial AI summary.", quote = ch1, quoteHref = "ch1.xhtml",
                quoteStart = 0, quoteEnd = ch1.length,
                maxInputSpineIndex = 0, maxInputHref = "ch1.xhtml", maxInputEndUtf16 = ch1.length,
                language = "en", recipe = "chapter_summary", providerProfile = "local@pin",
                protected = false, editorPrincipal = "alice", now = 100,
            )
        }

        // Human correction protects the field by default.
        val editOp = UUID.randomUUID().toString()
        val edited = store1.transaction { db ->
            editEnrichmentField(db, "alice", edition1, "chapter/ch1/summary",
                EnrichmentEditRequest("private", 1, editOp, valueText = "Human-verified harbor opening."), 110)
        }
        assertEquals(2, edited.revision)
        assertTrue(edited.protected)
        assertEquals("human", edited.origin)

        // Competing edit against stale revision 1 fails with enrichment_conflict.
        assertEquals("enrichment_conflict", assertFailsWith<ReaderFailure> {
            store1.transaction { db ->
                editEnrichmentField(db, "alice", edition1, "chapter/ch1/summary",
                    EnrichmentEditRequest("private", 1, UUID.randomUUID().toString(), valueText = "Competing edit"), 111)
            }
        }.reason)

        // Regenerating AI creates a candidate (rev 3) without overwriting protected active rev 2.
        val candidate = store1.transaction { db ->
            publishEnrichmentRevision(
                db = db, edition = edition1, audience = "private", ownerPrincipal = "alice",
                fieldKey = "chapter/ch1/summary", origin = "generated",
                valueText = "Regenerated AI text.", quote = ch1, quoteHref = "ch1.xhtml",
                quoteStart = 0, quoteEnd = ch1.length,
                maxInputSpineIndex = 0, maxInputHref = "ch1.xhtml", maxInputEndUtf16 = ch1.length,
                language = "en", recipe = "chapter_summary", providerProfile = "local@pin",
                protected = false, editorPrincipal = "alice", now = 120,
            )
        }
        assertEquals("candidate", candidate.reviewState)
        val projection = store1.transaction { db -> readEnrichments(db, "alice", edition1) }
        val active = projection.fields.single()
        assertEquals("Human-verified harbor opening.", active.valueText)
        assertEquals(3, active.pendingCandidateRevision)

        // Export portable .wordperch.zip (filtered mode). Verify no secrets/principal IDs leaked.
        val bundle = store1.transaction { db ->
            exportEnrichmentBundle(db, "alice", MetadataExportRequest(edition1, mode = "filtered", audience = "private"))
        }
        assertFalse(bundle.decodeToString().contains("alice"))

        // Import into a completely independent second installation with matching sourceSha256!
        val (store2, _, meta2) = seedStore("inst2")
        val edition2 = meta2[0]
        store2.transaction { db -> saveRange(db, "alice", edition2, "ch1.xhtml", ch1, ReadRange(0, ch1.length)) }

        val dryRun = store2.transaction { db ->
            importEnrichmentBundle(db, "alice", bundle, "private", dryRun = true, operationId = null, now = 200)
        }
        assertEquals(1, dryRun.create)
        assertEquals(0, dryRun.unbound)
        assertTrue(store2.transaction { db -> readEnrichments(db, "alice", edition2).fields }.isEmpty())

        val importOp = UUID.randomUUID().toString()
        val firstImport = store2.transaction { db ->
            importEnrichmentBundle(db, "alice", bundle, "private", dryRun = false, operationId = importOp, now = 201)
        }
        assertEquals(1, firstImport.create)
        val importedField = store2.transaction { db -> readEnrichments(db, "alice", edition2).fields.single() }
        assertEquals("Human-verified harbor opening.", importedField.valueText)
        assertTrue(importedField.protected)

        // Second import with a fresh operationId skips identical content (zero duplicate revisions).
        val secondImport = store2.transaction { db ->
            importEnrichmentBundle(db, "alice", bundle, "private", dryRun = false, operationId = UUID.randomUUID().toString(), now = 202)
        }
        assertEquals(0, secondImport.create)
        assertEquals(1, secondImport.skipped)

        // Importing into a store with NO matching sourceSha256 routes to unbound review queue.
        val (store3, _, _) = seedStore("inst3")
        store3.transaction { db ->
            db.createStatement().use { it.execute("UPDATE reading_edition SET source_sha256='${"f".repeat(64)}'") }
        }
        val unbound = store3.transaction { db ->
            importEnrichmentBundle(db, "alice", bundle, "private", dryRun = false, operationId = UUID.randomUUID().toString(), now = 300)
        }
        assertEquals(1, unbound.unbound)
        assertNotNull(unbound.unboundId)

        // Unsafe path traversal ZIP is rejected without touching state.
        val evilZip = ByteArrayOutputStream().apply {
            ZipOutputStream(this).use { zip ->
                zip.putNextEntry(ZipEntry("../evil.txt"))
                zip.write("bad".encodeToByteArray())
                zip.closeEntry()
            }
        }.toByteArray()
        assertEquals("invalid_enrichment_import", assertFailsWith<ReaderFailure> {
            store2.transaction { db -> importEnrichmentBundle(db, "alice", evilZip, "private", dryRun = true, operationId = null, now = 301) }
        }.reason)
    }

    @Test fun retryChecksTheOriginalReadersProviderAndCuratorGrantsBeforeChangingTheAttempt() {
        val (store, source) = seedStore()
        store.transaction { db ->
            setCuratorGrant(db, source, "alice", true, 100)
            val job = createMetadataBatch(db, "alice", CreateMetadataBatchRequest(
                operationId = "shared", items = listOf(MetadataSelectionItem("series-a")),
                visibility = "shared", consent = true,
            ), "local@pin", 100).jobs.single()
            setCuratorGrant(db, source, "alice", false, 101)
            val owner = metadataJobOwner(db, job.id)
            assertEquals("curator_grant_required", assertFailsWith<ReaderFailure> {
                retryMetadataJob(db, owner, job.id, 102)
            }.reason)
            setCuratorGrant(db, source, "alice", true, 103)
            changeProviderGrant(db, source, owner, "local@pin", LocalProviderGrantUpdate(false), 104)
            assertEquals("provider_grant_required", assertFailsWith<ReaderFailure> {
                retryMetadataJob(db, owner, job.id, 105)
            }.reason)
            assertEquals(1, getMetadataJob(db, owner, job.id).attempt)
            assertNull(claimMetadataJob(db, 106))
            changeProviderGrant(db, source, owner, "local@pin", LocalProviderGrantUpdate(true), 107)
            assertEquals(2, retryMetadataJob(db, owner, job.id, 108).attempt)
        }
    }

    @Test fun staleScheduleWithOnlyInteractiveAccessPausesBeforeEnqueue() {
        val (store, source) = seedStore()
        store.transaction { db ->
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true, true), 100)
            val plan = createMetadataSchedule(db, "alice", CreateMetadataScheduleRequest(
                items = listOf(MetadataSelectionItem("series-a")),
                rule = "once", runAtUtc = 110, localTime = "00:00", zoneId = "UTC", consent = true,
            ), "local@pin", 100)
            // Simulate a previously stored schedule with no matching scheduling permission.
            db.createStatement().use { it.execute("UPDATE local_provider_grant SET can_schedule=0") }
            assertTrue(dispatchDueMetadataSchedules(db, 111).isEmpty())
            val paused = getMetadataSchedule(db, "alice", plan.id)
            assertTrue(paused.paused)
            assertEquals(110L, paused.nextRunUtc)
            assertNull(claimMetadataJob(db, 111))
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true, true), 112)
            assertTrue(dispatchDueMetadataSchedules(db, 113).isEmpty())
        }
    }

    @Test fun scheduledAccessIsFencedAtDispatchAndAfterRevocation() {
        val (store, source) = seedStore()
        val now = ZonedDateTime.parse("2026-05-01T08:00:00Z").toEpochSecond()
        fun rights(schedule: Boolean) = store.transaction { db ->
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true, schedule), now)
        }
        rights(true)
        val schedule = store.transaction { db ->
            createMetadataSchedule(db, "alice", CreateMetadataScheduleRequest(
                items = listOf(MetadataSelectionItem("series-a"), MetadataSelectionItem("series-b")),
                rule = "daily", localTime = "09:00", zoneId = "UTC", consent = true,
            ), "local@pin", now)
        }
        val batch = store.transaction { dispatchDueMetadataSchedules(it, now + 3601) }.single()
        val active = store.transaction { claimMetadataJob(it, now + 3602) }!!
        store.transaction { requireMetadataJobAccess(it, active, now + 3602) }
        rights(false)
        assertTrue(store.transaction { canUseProvider(it, "alice", active.providerProfile) })
        assertTrue(store.transaction { getMetadataSchedule(it, "alice", schedule.id).paused })
        assertTrue(store.transaction { getMetadataBatch(it, "alice", batch.id).jobs.all { job -> job.state == "cancelled" } })
        rights(true)
        assertFailsWith<ReaderFailure> { store.transaction { requireMetadataJobAccess(it, active, now + 3602) } }
        assertNull(store.transaction { claimMetadataJob(it, now + 3603) })
    }

    @Test fun anExpiredOrChangedClaimCannotBindPublishOrExtendItsOwnLease() {
        val (store, source) = seedStore()
        store.transaction { db ->
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true), 100)
            createMetadataBatch(db, "alice", CreateMetadataBatchRequest(
                operationId = "expired", items = listOf(MetadataSelectionItem("series-b")), consent = true,
            ), "local@pin", 100)
            val claim = checkNotNull(claimMetadataJob(db, 100))
            requireMetadataJobAccess(db, claim, 189)
            assertFailsWith<ReaderFailure> { requireMetadataJobAccess(db, claim.copy(language = "de"), 189) }
            assertFailsWith<ReaderFailure> { requireMetadataJobAccess(db, claim, 190) }
            assertFalse(bindMetadataJobEdition(db, claim, "edition-a", "b".repeat(64), 190))
            assertFailsWith<ReaderFailure> { commitMetadataStage(db, claim, 1, 2, 190) }
            assertNull(getMetadataJob(db, "alice", claim.id).editionId)
            expireMetadataJobs(db, 190)
            assertEquals("provider_outcome_unknown", getMetadataJob(db, "alice", claim.id).reason)
        }
    }

    @Test fun sharedRevocationAndPauseCannotResurrectInFlightClaimsOrCancelPrivateWork() {
        val (store, source) = seedStore()
        store.transaction { db ->
            val now = ZonedDateTime.parse("2026-05-01T08:00:00Z").toEpochSecond()
            changeProviderGrant(db, source, "alice", "local@pin", LocalProviderGrantUpdate(true, true), now)
            setCuratorGrant(db, source, "alice", true, now)
            fun scheduled(visibility: String) = createMetadataSchedule(db, "alice", CreateMetadataScheduleRequest(
                items = listOf(MetadataSelectionItem("series-a")), visibility = visibility,
                rule = "daily", localTime = "09:00", zoneId = "UTC", consent = true,
            ), "local@pin", now)
            val shared = scheduled("shared")
            val personal = scheduled("private")
            val due = now + 3601
            assertEquals(2, dispatchDueMetadataSchedules(db, due).size)
            val claims = List(2) { checkNotNull(claimMetadataJob(db, due)) }
            val sharedJob = claims.single { it.visibility == "shared" }
            val privateJob = claims.single { it.visibility == "private" }
            setCuratorGrant(db, source, "alice", false, due)
            val paused = getMetadataSchedule(db, "alice", shared.id)
            assertTrue(paused.paused)
            assertFailsWith<ReaderFailure> {
                updateMetadataSchedule(db, "alice", shared.id, UpdateMetadataScheduleRequest(paused.etag, false), due)
            }
            setCuratorGrant(db, source, "alice", true, due)
            updateMetadataSchedule(db, "alice", shared.id, UpdateMetadataScheduleRequest(paused.etag, false), due)
            assertFailsWith<ReaderFailure> { requireMetadataJobAccess(db, sharedJob, due) }
            requireMetadataJobAccess(db, privateJob, due)
            val etag = getMetadataSchedule(db, "alice", personal.id).etag
            val stopped = updateMetadataSchedule(db, "alice", personal.id, UpdateMetadataScheduleRequest(etag, true), due)
            updateMetadataSchedule(db, "alice", personal.id, UpdateMetadataScheduleRequest(stopped.etag, false), due)
            assertFailsWith<ReaderFailure> { requireMetadataJobAccess(db, privateJob, due) }
            assertTrue(claims.all { getMetadataJob(db, "alice", it.id).state == "cancelled" })
        }
    }
}
