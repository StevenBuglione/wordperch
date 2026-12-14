package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.notebook.*
import kotlin.test.*

/** Synthetic notes only: no reader's words appear in these checks. */
class NoteProposalTest {
    private val storm = DisplayNote("a", "Chapter 2", "The Keeper", "Chapter 2", "Why does the lamp go dark?", 20, "note",
        "The lamp went dark when the storm came.", "1", "c2.xhtml#40", revision = 3)
    private val lamp = DisplayNote("b", "Chapter 10", "The Keeper", "Chapter 10", "The keeper relights the lamp. #light", 22, "note",
        "She climbed the stairs and lit the lamp again.", "1", "c10.xhtml#5", revision = 1)
    private val saved = DisplayNote("s", "Chapter 10", "The Keeper", "Chapter 10", "The lamp is a promise.\n\n#explanation", 23, "note",
        "She climbed the stairs and lit the lamp again.", "1", "c10.xhtml#5", revision = 2)
    private val outside = lamp.copy(id = "z")
    private val selection = NoteSelection(listOf(storm, lamp, saved))
    private val origin = ProposalOrigin("Fixture model", external = true)

    private fun draft(vararg parts: ProposalPart, layout: String = "root = Stack([${parts.joinToString(", ") { it.kind + "()" }}])") =
        ProposalDraft(layout, parts.toList(), origin)

    private val link = ProposalPart("Link", "a", "b", "#Lamp", sources = listOf("a", "b"))
    private val title = ProposalPart("Title", "a", text = "The dark lamp")
    private val tag = ProposalPart("Tag", "a", text = "storm")
    private val summary = ProposalPart("Summary", "a", text = "The lamp fails in the storm and is lit again later.", sources = listOf("a", "b"))
    private val card = ProposalPart("Flashcard", "a", text = "When does the lamp go dark?", answer = "when the storm came", sources = listOf("a"))

    /** Reasons and descriptions are interface text, read in English here. */
    @BeforeTest fun strings() = runTest { Words.load(UiLocale("en")) }

    @Test fun theSelectedRangeAndDisclosureAreExplicit() = runTest {
        assertEquals("3 notes  ·  The Keeper  ·  Chapters 2 and 10", selection.describe())
        assertEquals("1 note  ·  The Keeper  ·  Chapter 2", NoteSelection(listOf(storm)).describe())
        assertTrue("sends the 3 selected notes and their passages to Fixture model" in disclosure(origin, selection, made = false))
        assertTrue("Nothing is sent to a model" in disclosure(LocalProposer.origin, selection, made = false))
        assertTrue("Nothing was sent" in disclosure(LocalProposer.origin, selection, made = true))
        assertFalse(selectable(storm.copy(revision = null)))
        assertFalse(selectable(storm.copy(kind = "study")))
    }

    @Test fun everyComponentPreviewsAnAdditionAndKeepsTheOriginalWords() {
        val checked = checkProposal(draft(link, title, tag, summary, card), selection)
        assertTrue(checked.rejected.isEmpty(), checked.rejected.toString())
        assertEquals(ProposalBlock.entries.toList(), checked.changes.map { it.block })
        val (l, t, g, s, f) = checked.changes
        // The link adds #lamp to both notes; neither loses a word.
        assertEquals(listOf("Why does the lamp go dark? #lamp", "The keeper relights the lamp. #light #lamp"), l.edits.map { it.after })
        assertEquals("The dark lamp\n\nWhy does the lamp go dark?", t.edits.single().after)
        assertEquals("Why does the lamp go dark? #storm", g.edits.single().after)
        for (e in l.edits + t.edits + g.edits) assertTrue(e.note.body in e.after)
        // Summaries and cards are new notes on the selected passage; they edit nothing.
        assertTrue(s.edits.isEmpty() && s.anchor == storm && s.body!!.endsWith("#summary"))
        assertEquals("When does the lamp go dark?\n\nwhen the storm came\n\n#flashcard", f.body)
        assertEquals(listOf(storm, lamp), s.sources)
    }

    @Test fun aRejectedComponentIsLeftOutWithoutHidingTheRest() = runTest {
        val parts = arrayOf(
            ProposalPart("Diagram", "a"),                                       // not in the catalog
            ProposalPart("Tag", "z", text = "lamp"),                           // not selected
            ProposalPart("Tag", "s", text = "lamp"),                           // a saved explanation
            ProposalPart("Tag", "a", text = "two words"),                      // not a tag
            ProposalPart("Tag", "a", text = "flashcard"),                      // a study marker
            ProposalPart("Flashcard", "a", text = "Who built it?", answer = "the harbour master", sources = listOf("a")), // not in the notes
            ProposalPart("Summary", "a", text = "A summary with no sources at all."),
            ProposalPart("Link", "a", "a", "lamp"),
            tag,
        )
        val checked = checkProposal(draft(*parts.take(5).toTypedArray()), selection)
        assertEquals(5, checked.rejected.size)
        assertTrue(checked.changes.isEmpty())
        val rest = checkProposal(draft(*parts.drop(5).toTypedArray(), tag), selection)
        assertEquals(listOf(ProposalBlock.Tag), rest.changes.map { it.block })
        assertEquals(listOf("Flashcard", "Summary", "Link", "Tag"), rest.rejected.map { it.kind })
        assertTrue("repeats" in rest.rejected.last().reason)
        // A rejected component's text is never shown, even in the plain-text view.
        val text = proposalText(selection, checkProposal(draft(*parts.take(6).toTypedArray()), selection))
        assertFalse("harbour master" in text)
        assertTrue("Not shown:" in text)
        assertFalse(selection[outside.id] != null)
    }

    @Test fun anUnreadableLayoutShowsNothing() {
        for (layout in listOf("", "root = Stack([Tag()])\nextra = Url(\"x\")", "root = Grid([Tag()])", "root = Stack([Tag(), Title()])")) {
            val checked = checkProposal(draft(tag, layout = layout), selection)
            assertTrue(checked.changes.isEmpty(), layout)
            assertTrue(checked.rejected.isNotEmpty(), layout)
        }
        assertTrue(checkProposal(ProposalDraft("", emptyList(), origin), selection).rejected.isEmpty())
        assertNull(proposalLayout("root = Stack([${List(7) { "Tag()" }.joinToString(", ")}])"))
    }

    @Test fun thePlainTextAlternativeHoldsEveryChange() = runTest {
        val checked = checkProposal(draft(link, card), selection)
        val text = proposalText(selection, checked)
        assertTrue(text.startsWith("Suggested changes for 3 notes"))
        assertTrue("1. Link “Why does the lamp go dark?” and “The keeper relights the lamp." in text, text)
        assertTrue("with #lamp." in text, text)
        assertTrue("2. Make a flashcard. Question: When does the lamp go dark? Answer: when the storm came" in text)
        assertTrue("Fixture model read the 3 selected notes" in text)
    }

    /** An in-memory server: notes with revisions, and switches for a dropped connection. */
    private class FakeServer(vararg notes: DisplayNote) : ProposalApi {
        val notes = notes.associate { it.id to ReaderNote(it.id, it.bookId!!, "c.xhtml", 40, 80, it.quote.orEmpty(), it.body, 2, 1, 1, revision = it.revision!!) }.toMutableMap()
        val history = HashMap<String, MutableMap<Int, String>>().also { h -> this.notes.values.forEach { h[it.id] = mutableMapOf(it.revision to it.body) } }
        val calls = ArrayList<String>()
        var offline = false
        /** Take the change, then lose the reply. */
        var dropReply = false
        override suspend fun current(bookId: String, id: String): ReaderNote? { calls += "current $id"; if (offline) throw Exception("offline"); return notes[id] }
        private fun save(id: String, body: String): ReaderNote {
            val now = notes.getValue(id).let { it.copy(body = body, revision = it.revision + 1) }
            notes[id] = now
            history.getValue(id)[now.revision] = body
            return now
        }
        override suspend fun change(id: String, body: String, expected: Int): ReaderNote {
            calls += "change $id"
            if (offline) throw Exception("offline")
            if (notes.getValue(id).revision != expected) throw ApiException(409, "note_changed")
            val saved = save(id, body)
            if (dropReply) { dropReply = false; throw Exception("reply lost") }
            return saved
        }
        override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote {
            calls += "add ${input.id}"
            if (offline) throw Exception("offline")
            val id = checkNotNull(input.id)
            return notes.getOrPut(id) { ReaderNote(id, bookId, input.href, input.start, input.end, input.quote, input.body, input.chapter, 5, 5) }
                .also { history.getOrPut(id) { mutableMapOf(it.revision to it.body) } }
        }
        override suspend fun restore(id: String, revision: Int, expected: Int): ReaderNote {
            calls += "restore $id"
            if (notes.getValue(id).revision != expected) throw ApiException(409, "note_changed")
            return save(id, history.getValue(id).getValue(revision))
        }
        override suspend fun delete(id: String) { calls += "delete $id"; notes.remove(id) }
    }

    private val ids = HashMap<String, String>()
    private val newId: (String) -> String = { key -> ids.getOrPut(key) { "new-$key" } }

    @Test fun acceptAppliesOnlyThatChangeAgainstTheRevisionShownAndUndoRestoresIt() = runTest {
        val server = FakeServer(storm, lamp)
        val checked = checkProposal(draft(link, tag, card), selection)
        // Validating and previewing touches nothing.
        assertTrue(server.calls.isEmpty())
        val linked = applyChange(ChangeRun(checked.changes[0]), server, newId)
        assertEquals(ChangeStatus.Applied, linked.status)
        assertEquals(listOf(AppliedEdit("1", "a", 3, 4), AppliedEdit("1", "b", 1, 2)), linked.done)
        assertEquals("Why does the lamp go dark? #lamp", server.notes.getValue("a").body)
        // The tag change wasn't chosen, so nothing else moved.
        assertEquals(listOf("change a", "change b"), server.calls)
        val card = applyChange(ChangeRun(checked.changes[2]), server, newId)
        assertEquals("new-p2", card.created!!.id)
        assertEquals("c.xhtml", card.created!!.href)
        val undone = undoChange(linked, server)
        assertEquals(ChangeStatus.Undone, undone.status)
        assertEquals(storm.body, server.notes.getValue("a").body)
        assertEquals(lamp.body, server.notes.getValue("b").body)
        assertEquals(ChangeStatus.Undone, undoChange(card, server).status)
        assertNull(server.notes["new-p2"])
    }

    @Test fun rejectingMakesNoCall() = runTest {
        val server = FakeServer(storm, lamp)
        val proposal = LocalProposer.propose(selection)
        checkProposal(proposal, selection)
        proposalText(selection, checkProposal(proposal, selection))
        assertTrue(server.calls.isEmpty())
        assertEquals(storm.body, server.notes.getValue("a").body)
    }

    @Test fun aConcurrentEditStopsForAChoiceAndNeverLosesTheNewerWords() = runTest {
        val server = FakeServer(storm, lamp)
        val change = checkProposal(draft(title), selection).changes.single()
        server.notes["a"] = server.notes.getValue("a").copy(body = "Why does the lamp go dark? I think the oil ran out.", revision = 4)
        server.history.getValue("a")[4] = server.notes.getValue("a").body
        val stopped = applyChange(ChangeRun(change), server, newId)
        assertEquals(ChangeStatus.Conflict, stopped.status)
        assertEquals(4, stopped.conflict!!.revision)
        assertEquals("Why does the lamp go dark? I think the oil ran out.", server.notes.getValue("a").body)
        // Keep it as it is: no write.
        val kept = resolveConflict(stopped, false, server, newId)
        assertEquals(ChangeStatus.Kept, kept.status)
        assertEquals(4, server.notes.getValue("a").revision)
        // Add to the newer version: the title goes before the newer words.
        val rebased = resolveConflict(stopped, true, server, newId)
        assertEquals(ChangeStatus.Applied, rebased.status)
        assertEquals("The dark lamp\n\nWhy does the lamp go dark? I think the oil ran out.", server.notes.getValue("a").body)
        // Undo returns to the reader's newer words, not the ones first selected.
        undoChange(rebased, server)
        assertEquals("Why does the lamp go dark? I think the oil ran out.", server.notes.getValue("a").body)
    }

    @Test fun undoLeavesANoteEditedSinceAlone() = runTest {
        val server = FakeServer(storm, lamp)
        val applied = applyChange(ChangeRun(checkProposal(draft(tag), selection).changes.single()), server, newId)
        server.notes["a"] = server.notes.getValue("a").copy(body = "Edited on the phone.", revision = 9)
        val blocked = undoChange(applied, server)
        assertEquals(ChangeStatus.Applied, blocked.status)
        assertTrue("history" in blocked.message!!)
        assertEquals("Edited on the phone.", server.notes.getValue("a").body)
        val made = applyChange(ChangeRun(checkProposal(draft(card), selection).changes.single()), server, newId)
        server.notes["new-p0"] = made.created!!.copy(body = "My own card", revision = 2)
        assertNotNull(undoChange(made, server).message)
        assertEquals("My own card", server.notes.getValue("new-p0").body)
    }

    @Test fun anOfflineInterruptionKeepsWhatWasTakenAndRetriesOnlyTheRest() = runTest {
        val server = FakeServer(storm, lamp)
        val (linkChange, cardChange) = checkProposal(draft(link, card), selection).changes
        server.offline = true
        val waiting = applyChange(ChangeRun(linkChange), server, newId)
        assertEquals(ChangeStatus.Waiting, waiting.status)
        assertTrue(waiting.done.isEmpty())
        assertEquals(storm.body, server.notes.getValue("a").body)
        // The connection drops between the two notes of a link.
        server.offline = false
        val half = applyChange(waiting, object : ProposalApi by server {
            override suspend fun change(id: String, body: String, expected: Int): ReaderNote =
                if (id == "b") throw Exception("offline") else server.change(id, body, expected)
        }, newId)
        assertEquals(ChangeStatus.Waiting, half.status)
        assertEquals(listOf("a"), half.done.map { it.id })
        server.calls.clear()
        val done = applyChange(half, server, newId)
        assertEquals(ChangeStatus.Applied, done.status)
        assertEquals(listOf("change b"), server.calls)
        // A reply lost after the server took the edit is recognised by the words, not applied twice.
        val title = checkProposal(draft(title), NoteSelection(listOf(storm.copy(body = server.notes.getValue("a").body, revision = 4)))).changes.single()
        server.dropReply = true
        val lost = applyChange(ChangeRun(title), server, newId)
        assertEquals(ChangeStatus.Waiting, lost.status)
        val recovered = applyChange(lost, server, newId)
        assertEquals(ChangeStatus.Applied, recovered.status)
        assertEquals(1, server.notes.getValue("a").body.split("The dark lamp").size - 1)
        // A new note sent twice keeps one, under the id the device chose.
        server.offline = true
        val pending = applyChange(ChangeRun(cardChange), server, newId)
        server.offline = false
        val card = applyChange(pending, server, newId)
        assertEquals(applyChange(ChangeRun(cardChange), server, newId).created!!.id, card.created!!.id)
        assertEquals(1, server.notes.keys.count { it.startsWith("new-") })
    }

    @Test fun wordPerchsOwnProposerUsesOnlyTheSelectionAndPassesItsOwnChecks() = runTest {
        val notebook = listOf(storm, lamp, saved, lamp.copy(id = "x1", body = "Storm again #weather"), lamp.copy(id = "x2", body = "Rain #weather"))
        val sel = NoteSelection(listOf(storm, lamp), notebook)
        val draft = LocalProposer.propose(sel)
        assertFalse(draft.origin.external)
        assertEquals(draft, LocalProposer.propose(sel))
        val checked = checkProposal(draft, sel)
        assertTrue(checked.rejected.isEmpty(), checked.rejected.toString())
        assertEquals(listOf(ProposalBlock.Link, ProposalBlock.Summary, ProposalBlock.Flashcard), checked.changes.map { it.block })
        assertEquals("lamp", checked.changes.first().value)
        // A saved explanation is never offered for a change.
        assertTrue(checkProposal(LocalProposer.propose(NoteSelection(listOf(saved))), NoteSelection(listOf(saved))).changes.isEmpty())
    }
}
