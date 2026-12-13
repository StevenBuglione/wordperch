package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.sha256
import wordperch.server.display.approveDisplay
import wordperch.server.display.newDisplay
import wordperch.server.display.redeemDisplay
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.installSource
import wordperch.server.reading.*
import wordperch.server.study.StudyNoteChange
import wordperch.server.study.changeStudyNote
import wordperch.server.study.listStudyNotes
import wordperch.server.study.readStudyNote
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.reader.ReadRange
import java.nio.file.Files
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AssistantNotebookTest {
    @get:Rule val folder = TemporaryFolder()

    private fun seed(name: String): Triple<Store, String, List<String>> {
        val root = folder.root.toPath().resolve(name)
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val ch1 = "Harbor bells rang at dawn. Mara watched the lantern."
        val ch2 = "The ferry crossed the narrow channel in silence."
        val ch3 = "Captain Mira unlocked the bronze compass in the vault."
        val ch4 = "The storm broke over the lighthouse at midnight."
        val editionId = "ed-$name"
        store.transaction { db ->
            val src = installSource(db, 1, "https://fixtures.example/$name", null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('bob','${src.id}',2,'Bob',X'00',1)")
                sql.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book-1','${src.id}',101)")
                sql.execute("INSERT INTO reading_edition VALUES('$editionId','book-1','${"c".repeat(64)}','wp-epub-text-1')")
                listOf(ch1, ch2, ch3, ch4).forEachIndexed { i, text ->
                    val href = "chapter-${i + 1}.xhtml"
                    val h = sha256(text.encodeToByteArray())
                    sql.execute("INSERT INTO reading_resource VALUES('$editionId','$href','$text','$h')")
                    sql.execute("INSERT INTO reading_block VALUES('$editionId','b${i + 1}','$href',$i,0,${text.length},'$h')")
                }
            }
        }
        return Triple(store, editionId, listOf(ch1, ch2, ch3, ch4))
    }

    @Test
    fun a1DeterministicCommandsAmbiguousClarificationScreenRevisionAndCancel() {
        val (store, editionId, _) = seed("a1")

        // Deterministic pace command executes directly without an LLM call.
        val pace = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest("Set pace to 350", assistantName = "Jeff"), 1_000)
        }
        assertEquals("Jeff", pace.assistantName)
        assertEquals("set_pace", pace.intent)
        assertEquals(350, pace.receipt?.appliedWpm)

        // Ambiguous open request returns stable ordered options pinned to screenRevision=7.
        val candidates = listOf(
            AssistantCandidateOption("opt-a", 1, "Harbor (1998 Edition)", seriesId = "s1", editionId = "e1"),
            AssistantCandidateOption("opt-b", 2, "Harbor (2024 Revised)", seriesId = "s2", editionId = editionId),
        )
        val clarify = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest(
                query = "Open Harbor at chapter 2, 350 WPM",
                screenRevision = 7,
                availableCandidates = candidates,
            ), 1_010)
        }
        assertEquals("clarify_selection", clarify.intent)
        assertEquals(2, clarify.pendingOptions.size)
        assertEquals("chapter-2.xhtml", clarify.pendingOptions[1].href)
        assertEquals(350, clarify.pendingOptions[1].requestedWpm)

        // Moving screen revision rejects stale ordinal selection.
        assertEquals("screen_revision_changed", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                executeAssistantTurn(db, "alice", AssistantTurnRequest(
                    query = "the second one",
                    pendingTurnId = clarify.turnId,
                    screenRevision = 8,
                ), 1_020)
            }
        }.reason)

        // Another user cannot resolve Alice's pending turn.
        assertEquals("assistant_turn_not_found", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                executeAssistantTurn(db, "bob", AssistantTurnRequest(
                    query = "the second one",
                    pendingTurnId = clarify.turnId,
                    screenRevision = 7,
                ), 1_021)
            }
        }.reason)

        // Choosing "the second one" on matching screen revision succeeds with preserved chapter & pace.
        val resolved = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest(
                query = "the second one",
                pendingTurnId = clarify.turnId,
                screenRevision = 7,
            ), 1_025)
        }
        assertEquals("clarification_resolved", resolved.intent)
        assertEquals(editionId, resolved.receipt?.chosenEditionId)
        assertEquals("chapter-2.xhtml", resolved.receipt?.chosenHref)
        assertEquals(350, resolved.receipt?.appliedWpm)

        // Third trial: cancelling clears pending selection cleanly.
        val clarify2 = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest("Open Harbor", screenRevision = 9, availableCandidates = candidates), 1_030)
        }
        val cancelled = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest("cancel", pendingTurnId = clarify2.turnId, screenRevision = 9), 1_035)
        }
        assertTrue(cancelled.receipt?.cancelled == true)
        assertEquals("clarification_expired", assertFailsWith<ReaderFailure> {
            store.transaction { db ->
                executeAssistantTurn(db, "alice", AssistantTurnRequest("first", pendingTurnId = clarify2.turnId, screenRevision = 9), 1_036)
            }
        }.reason)
    }

    @Test
    fun a2GroundedSpoilerSafeLookupAndEphemeralChapterScope() {
        val (store, editionId, chapters) = seed("a2")
        // Alice has read ch1 and ch2; bookmark is in ch4, but ch3 is NOT confirmed read!
        store.transaction { db ->
            saveRange(db, "alice", editionId, "chapter-1.xhtml", chapters[0], ReadRange(0, chapters[0].length))
            saveRange(db, "alice", editionId, "chapter-2.xhtml", chapters[1], ReadRange(0, chapters[1].length))
            saveCheckpoint(db, "alice", editionId, "cp-1", 0, CheckpointRequest("chapter-4.xhtml", 0))
        }

        // Asking about "compass" (chapter 3) returns ZERO citations under normal confirmed scope.
        val blocked = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest("Who unlocked the compass?", editionId = editionId), 2_000)
        }
        assertTrue(blocked.citations.isEmpty(), "Unread chapter 3 must not leak")

        // Temporary single-turn chapter grant reveals chapter 3 for THIS turn only.
        val temporary = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest(
                "Who unlocked the compass?", editionId = editionId, temporaryChapterHref = "chapter-3.xhtml",
            ), 2_005)
        }
        assertEquals(1, temporary.citations.size)
        assertEquals("chapter-3.xhtml", temporary.citations.single().href)
        assertEquals("chapter-3.xhtml", temporary.usedTemporaryChapter)

        // Follow-up without temporary grant returns zero citations again, and chapter-4 bookmark is intact!
        val followUp = store.transaction { db ->
            executeAssistantTurn(db, "alice", AssistantTurnRequest("Who unlocked the compass?", editionId = editionId), 2_010)
        }
        assertTrue(followUp.citations.isEmpty())
        val cp = store.transaction { db -> checkpoint(db, "alice", editionId) }
        assertEquals("chapter-4.xhtml", cp?.href)
        assertEquals(0, store.transaction { db -> confirmedPrefix(db, "alice", editionId, "chapter-3.xhtml") })
    }

    @Test
    fun a3RetryableDictationIdempotencyStagingDeletionAndRetentionCleanup() {
        val (store, editionId, chapters) = seed("a3")
        val staging = folder.root.toPath().resolve("dictation-staging")
        val op = UUID.randomUUID().toString()
        val audio = ByteArray(4096) { 7 }

        // Empty/decoder-marker transcripts are rejected and release staging.
        assertEquals("empty_dictation_transcript", assertFailsWith<ReaderFailure> {
            ingestDictation(store, staging, "alice", editionId, "chapter-1.xhtml", 0, UUID.randomUUID().toString(),
                audio, { "[BLANK_AUDIO]" }, 3_000)
        }.reason)

        // Successful dictation creates one durable note and deletes the staged audio file after commit.
        val receipt = ingestDictation(store, staging, "alice", editionId, "chapter-1.xhtml", 0, op,
            audio, { "Mara holds the lantern by the harbor bells." }, 3_010)
        assertEquals("committed", receipt.state)
        assertNotNull(receipt.noteId)
        assertFalse(Files.exists(staging.resolve("${receipt.id}.bin")), "Staged audio must be deleted after durable commit")

        // Replay after response loss returns the exact original receipt with zero duplicate notes.
        val replay = ingestDictation(store, staging, "alice", editionId, "chapter-1.xhtml", 0, op,
            audio, { error("Transcriber must not run again on committed replay") }, 3_015)
        assertEquals(receipt, replay)
        assertEquals(1, store.transaction { db -> listStudyNotes(db, "alice", editionId).size })

        // Failed dictation leaves staging until retention expiry, then fake-clock cleanup removes it without touching notes.
        assertEquals("transcription_unavailable", assertFailsWith<ReaderFailure> {
            ingestDictation(store, staging, "alice", editionId, "chapter-1.xhtml", 0, UUID.randomUUID().toString(),
                ByteArray(128) { 9 }, { throw RuntimeException("whisper offline") }, 3_020)
        }.reason)
        val cleaned = store.transaction { db -> cleanupExpiredRetention(db, 3_020 + 7_200) }
        assertEquals(1, cleaned.expiredStagingDeleted)
        assertEquals(1, store.transaction { db -> listStudyNotes(db, "alice", editionId).size })
    }

    @Test
    fun a4MarkdownVaultSyncRenameConflictDuplicateIdUnmountedSafetyAndFts5Search() {
        val (store, editionId, chapters) = seed("a4")
        val vault = folder.root.toPath().resolve("vault")
        Files.createDirectories(vault)

        // Create a note for Alice and cover chapter 1 for spoiler-filtered FTS5 search.
        val note = store.transaction { db ->
            saveRange(db, "alice", editionId, "chapter-1.xhtml", chapters[0], ReadRange(0, chapters[0].length))
            val op = UUID.randomUUID().toString()
            // Insert note via display draft helper or directly via study job -> saved note.
            db.prepareStatement("""
                INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at,original_reflection)
                VALUES(?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, "note-a4")
                it.setString(2, "alice")
                it.setString(3, editionId)
                it.setString(4, "chapter-1.xhtml")
                it.setString(5, "job-a4")
                it.setString(6, """{"question":"Why did Mara watch?","quote":"Harbor bells rang at dawn.","href":"chapter-1.xhtml","start":0,"end":26}""")
                it.setLong(7, 4_000)
                it.setString(8, "Initial reflection on the lantern.")
                it.executeUpdate()
            }
            val n = readStudyNote(db, "alice", editionId, "note-a4")
            indexNoteInFts(db, "alice", editionId, n)
            n
        }

        // FTS5 search returns Alice's note for Alice, ZERO for Bob!
        assertEquals(listOf("note-a4"), store.transaction { db -> searchNotesFts(db, "alice", "lantern").map { it.noteId } })
        assertTrue(store.transaction { db -> searchNotesFts(db, "bob", "lantern").isEmpty() })

        // Export to vault, rename file on disk, edit reflection locally, rescan -> imports cleanly as rev 2!
        val exp = store.transaction { db -> exportNotesToVault(db, "alice", vault, 4_010) }
        assertEquals(1, exp.exported)
        val originalFile = vault.resolve("note-note-a4.md")
        val renamedFile = vault.resolve("Harbor-Lantern.md")
        Files.move(originalFile, renamedFile)
        val editedMarkdown = Files.readString(renamedFile).replace("Initial reflection on the lantern.", "Updated in Obsidian vault.")
        Files.writeString(renamedFile, editedMarkdown)

        val scan1 = store.transaction { db -> rescanVaultDirectory(db, "alice", vault, 4_020) }
        assertEquals(1, scan1.renamed)
        assertEquals(1, scan1.imported)
        assertEquals(0, scan1.conflicts)
        val rev2 = store.transaction { db -> readStudyNote(db, "alice", editionId, "note-a4") }
        assertEquals(2, rev2.revision)
        assertEquals("Updated in Obsidian vault.", rev2.reflection)
        // FTS5 index updated to reflect new vault wording.
        assertEquals(listOf("note-a4"), store.transaction { db -> searchNotesFts(db, "alice", "Obsidian").map { it.noteId } })

        // Duplicate wordperch_id in a second file triggers conflict isolation without overwriting.
        Files.writeString(vault.resolve("Duplicate-Copy.md"), Files.readString(renamedFile).replace("Obsidian", "Duplicate"))
        val scanDup = store.transaction { db -> rescanVaultDirectory(db, "alice", vault, 4_030) }
        assertEquals(1, scanDup.conflicts)
        assertTrue(store.transaction { db -> listVaultConflicts(db, "alice") }.any { it.reason == "duplicate_note_id" })

        // Unmounted/missing vault directory is a safe no-op and deletes ZERO server notes.
        val missingVault = folder.root.toPath().resolve("unmounted-vault")
        val scanUnmounted = store.transaction { db -> rescanVaultDirectory(db, "alice", missingVault, 4_040) }
        assertTrue(scanUnmounted.skippedUnmounted)
        assertEquals(1, store.transaction { db -> listStudyNotes(db, "alice", editionId).size })
    }

    @Test
    fun a5ScopedTvPresentationDraftSaveUndoConflictAndAudioTicketIsolation() {
        val (store, editionId, _) = seed("a5")
        val (tv1, tv2, bobTv) = store.transaction { db ->
            val p1 = newDisplay(db, "Living Room TV", 5_000)
            approveDisplay(db, "alice", p1.id, p1.code, 5_001)
            val d1 = redeemDisplay(db, p1.id, p1.proof, 5_002).device.id
            val p2 = newDisplay(db, "Bedroom TV", 5_003)
            approveDisplay(db, "alice", p2.id, p2.code, 5_004)
            val d2 = redeemDisplay(db, p2.id, p2.proof, 5_005).device.id
            val pb = newDisplay(db, "Bob TV", 5_006)
            approveDisplay(db, "bob", pb.id, pb.code, 5_007)
            val dbob = redeemDisplay(db, pb.id, pb.proof, 5_008).device.id
            Triple(d1, d2, dbob)
        }

        // Present specifically on tv1: tv2 stays empty, Bob cannot read or target tv1.
        val presented = store.transaction { db ->
            presentOnSelectedDisplay(db, "alice", PresentOnDisplayRequest(
                displayId = tv1, editionId = editionId, componentKind = "draft",
                title = "Harbor passage", quote = "Harbor bells rang at dawn.",
                href = "chapter-1.xhtml", start = 0, end = 26, draftText = "TV draft thought",
            ), 5_010)
        }
        assertEquals(1, presented.revision)
        assertNull(store.transaction { db -> readDisplayPresentation(db, "alice", tv2) })
        assertEquals("display_not_found", assertFailsWith<ReaderFailure> {
            store.transaction { db -> readDisplayPresentation(db, "bob", tv1) }
        }.reason)

        // Acknowledge visible revision on tv1.
        val acked = store.transaction { db -> acknowledgeDisplayPresentation(db, tv1, "alice", 1) }
        assertEquals(1, acked.ackRevision)

        // Save TV draft idempotently, then make an independent phone edit -> stale TV undo raises 409 without erasing phone edit!
        val saveOp = UUID.randomUUID().toString()
        val saved = store.transaction { db -> saveDisplayDraftAsNote(db, "alice", tv1, SaveDisplayDraftRequest(saveOp), 5_020) }
        assertEquals(saved, store.transaction { db -> saveDisplayDraftAsNote(db, "alice", tv1, SaveDisplayDraftRequest(saveOp), 5_021) })
        val phoneEdit = store.transaction { db ->
            changeStudyNote(db, "alice", editionId, saved.id,
                StudyNoteChange(1, UUID.randomUUID().toString(), reflection = "Independent phone edit"), 5_030)
        }
        assertEquals(2, phoneEdit.revision)
        assertEquals("study_note_changed", assertFailsWith<ReaderFailure> {
            store.transaction { db -> undoDisplaySavedNote(db, "alice", tv1, UndoDisplayNoteRequest(1, UUID.randomUUID().toString()), 5_035) }
        }.reason)
        assertEquals("Independent phone edit", store.transaction { db -> readStudyNote(db, "alice", editionId, saved.id).reflection })

        // Audio ticket bound to (alice, tv1): Bob and Alice's second device tv2 are both denied!
        val turn = store.transaction { db -> executeAssistantTurn(db, "alice", AssistantTurnRequest("Set pace to 300"), 5_040) }
        val ticket = store.transaction { db -> issueAudioTicket(db, "alice", tv1, turn.turnId, "a".repeat(64), 5_041) }
        assertEquals("audio_ticket_denied", assertFailsWith<ReaderFailure> {
            store.transaction { db -> claimAudioTicket(db, "bob", bobTv, ticket.id, 5_042) }
        }.reason)
        assertEquals("audio_ticket_denied", assertFailsWith<ReaderFailure> {
            store.transaction { db -> claimAudioTicket(db, "alice", tv2, ticket.id, 5_043) }
        }.reason)
        assertEquals(ticket.id, store.transaction { db -> claimAudioTicket(db, "alice", tv1, ticket.id, 5_044).id })
        // Second claim of consumed ticket fails.
        assertEquals("audio_ticket_invalid", assertFailsWith<ReaderFailure> {
            store.transaction { db -> claimAudioTicket(db, "alice", tv1, ticket.id, 5_045) }
        }.reason)

        // Dismissing clears tv1 presentation.
        store.transaction { db -> dismissDisplayPresentation(db, "alice", tv1) }
        assertNull(store.transaction { db -> readDisplayPresentation(db, "alice", tv1) })
    }
}
