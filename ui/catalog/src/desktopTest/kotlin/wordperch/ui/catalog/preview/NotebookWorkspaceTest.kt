package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.*
import androidx.compose.ui.test.*
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.text.TextRange
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class NotebookWorkspaceTest {
    @Test fun composeAnOriginalPageAndRehearseAnEditWithoutTheTour() = runDesktopComposeUiTest(1440, 900) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.WEB, false, true) }
        fun field(label: String) = onNodeWithContentDescription(label)
        fun tap(label: String) = field(label).performClick()
        tap("New page")
        field("Paragraph opening").performTextReplacement("First. Second.")
        field("Paragraph opening").performTextInputSelection(TextRange(6))
        tap("Insert")
        tap("Checklist")
        runOnIdle {
            assertTrue(n.current.loose)
            assertEquals(listOf("First.", "", " Second."), n.current.order.map { it.text.text.toString() })
        }
        field("Checklist 1").performTextReplacement("Check the date")
        tap("Format")
        tap("Bold")
        tap("Voice editor")
        tap("Start voice editor")
        field("Ask for an edit").performTextReplacement("Make a section and add a question: Dates")
        tap("Send instruction")
        tap("Insert heading above · Dates")
        runOnIdle { assertEquals(1, n.current.edit.count) }
        tap("Insert heading above · Dates")
        tap("Apply selected")
        runOnIdle {
            assertEquals(listOf("First.", "Dates", "Check the date"), n.current.order.take(3).map { it.label })
        }
        field("Paragraph opening").performTextReplacement("My own revision.")
        tap("Undo these changes")
        runOnIdle { assertEquals(listOf("My own revision.", "Check the date", " Second."), n.current.order.map { it.label }) }
    }

    @Test fun moveAndRewriteDuringOneSessionGuardAgainstStaleReplacements() {
        val c = sampleAt(BOOKS)
        c.newNote(loose = true)
        val n = c.journey.journal
        val p = n.current
        p.text.setTextAndPlaceCursorAtEnd("Opening")
        val b = blockOf("Paragraph", "One evening")
        p.insert(b)
        p.edit.session.propose(n, "Move up and add a heading: Exposition")
        p.edit.apply(p, n.second)
        assertEquals(listOf("Exposition", "One evening", "Opening"), p.order.map { it.label })
        p.draft.jump(b)
        val e = p.nextProposal()
        b.text.edit { selection = TextRange(4,11) }
        e.session.propose(n, "Rewrite: morning")
        b.text.setTextAndPlaceCursorAtEnd("One evening later")
        e.apply(p, n.second)
        assertTrue(e.pending)
        assertTrue(e.session.needsReview(p))
        e.session.propose(n, "Rewrite: One day later")
        e.apply(p, n.second)
        assertEquals("One day later", b.label)
        assertEquals(3, e.session.turns.size)
        b.text.setTextAndPlaceCursorAtEnd("My ending")
        e.undo(p)
        p.accepted.single().undo(p)
        assertEquals(listOf("Opening", "My ending"), p.order.map { it.label })
    }

    @Test fun liveSearchAndCollectionMembershipAreIndependent() {
        val n = sampleAt(BOOKS).journey.journal
        val lib = n.shelves
        assertTrue(n.results().size >= 240)
        assertTrue(n.results().distinctBy { it.book }.size >= 24)
        val selected = n.results().takeLast(42)
        lib.selection.addAll(selected)
        lib.groups["Field notes"] = selected
        lib.bulkTag.setTextAndPlaceCursorAtEnd("Reconsider")
        lib.tag()
        n.tag = "Reconsider"
        val view = JournalView(n)
        n.browse()
        n.second.extraTags.add("Reconsider")
        view.restore(n)
        assertEquals(43, n.results().size)
        lib.undoTag()
        assertEquals(listOf(n.second), n.results())
        n.browse("Saved group")
        lib.activeGroup = "Field notes"
        assertEquals(selected, n.results())
    }

    @Test fun multipleEvidenceBlocksCanBeAnnotatedReorderedAndRecovered() {
        val c = sampleAt(BOOKS)
        c.newNote(loose = true)
        val n = c.journey.journal
        val p = n.current
        p.text.setTextAndPlaceCursorAtEnd("My hypothesis")
        val item = p.embed(listOf(n.first,n.second,n.science), "Idea map")
        val map = p.draft.active
        item.annotations.last().setTextAndPlaceCursorAtEnd("counterexample")
        p.embed(listOf(n.second,n.science), "Timeline")
        p.move(map, -1)
        p.removeBlock(map)
        p.restoreBlock()
        assertSame(map, p.order.first())
        assertEquals(2,p.parts.size)
        assertEquals(3,p.links.size)
        item.plain = true
        n.query.setTextAndPlaceCursorAtEnd("counterexample")
        assertEquals(listOf(p), n.results())
        n.desk.passage = n.second
        n.sources = true
        n.select(n.first)
        assertNull(n.desk.passage)
    }

    @Test fun askCanPlaceAStudyGuideInAnExistingDraft() {
        val c = sampleAt(CHATS)
        val n = c.journey.journal
        c.advanceAsk(AskTurn.GUIDE)
        c.askSave()
        c.ask.destination = n.first
        c.ask.fullGuide = true
        c.keepAsk()
        val item = assertNotNull(n.first.parts.first { it.research != null }.research)
        assertNotNull(item.guide)
        assertEquals(NOTE, n.first.text.text.toString())
        assertEquals(c.activeThread,item.thread)
    }

    @Test fun openASearchMatchInANestedFoldWithoutLosingTheOutline() {
        val c = sampleAt(BOOKS)
        c.newNote(loose = true)
        val n = c.journey.journal
        val p = n.current
        val title = blockOf("Heading", "I. Beginnings")
        val child = blockOf("Heading", "A question").apply { depth = 1 }
        val paragraph = blockOf("Paragraph", "Find the ferryman")
        val next = blockOf("Heading", "II. Departure")
        for (block in listOf(title,child,paragraph,next)) p.insert(block)
        p.fold(child)
        p.fold(title)
        assertEquals(listOf(child,paragraph),p.section(title))
        n.query.setTextAndPlaceCursorAtEnd("ferryman")
        c.openNote(n.results().single())
        assertFalse(child.folded || title.folded)
        assertSame(paragraph,p.draft.active)
    }

    @Test fun phoneRequiresReviewAndCanChangeAProposalBeforeAccepting() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Write")
        onNodeWithContentDescription("Paragraph opening").performTextReplacement("A quiet crossing")
        tap("Voice editor")
        tap("Start voice editor")
        tap("Preview changes")
        tap("Review · 2")
        runOnIdle { assertTrue(n.current.parts.isEmpty()) }
        tap("Edit")
        tap("Add a question")
        tap("Review · 1")
        tap("Apply selected")
        runOnIdle {
            assertEquals("Heading",n.current.order.first().kind)
            assertEquals("A quiet crossing",n.current.text.text.toString())
            assertEquals(2,n.current.order.size)
        }
    }

    @Test fun fastBrowserInputBelongsOnTheNewLineEvenBeforeItMounts() {
        val page = JournalPage("", "A line ends here.", 0, 1, "")
        val first = page.draft.first
        val mounted = first.text
        mounted.edit {
            insert(6,"\nIt")
            selection = TextRange(9)
        }
        page.splitLines(first)
        assertSame(mounted, page.draft.active.text)
        assertEquals(listOf("A line", "It ends here."), page.order.map { it.label })
        assertEquals(2, page.draft.active.text.selection.start)
        mounted.edit {
            insert(0,"\n")
            selection = TextRange(1)
        }
        page.splitLines(page.draft.active)
        assertEquals(listOf("A line", "", "It ends here."), page.order.map { it.text.text.toString() })
    }

    @Test fun assembleAndAnnotateResearchFromTheInsertMenuOnATablet() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.TABLET, false, true) }
        fun tap(name: String) = onNodeWithContentDescription(name).performClick()
        tap("New page")
        onNodeWithContentDescription("Paragraph opening").performTextReplacement("My reading of the tide")
        tap("Insert")
        tap("Research")
        tap("Idea map")
        tap("A promise kept")
        tap("A map that tells time")
        tap("Insert idea map")
        onNodeWithContentDescription("Relationship 1").performTextReplacement("echoes")
        tap("Text view")
        tap("Interactive view")
        runOnIdle {
            val map = assertNotNull(n.current.parts.single().research)
            assertEquals(listOf(n.first, n.second), map.sources)
            assertEquals("echoes", map.relations[1].text.toString())
            assertEquals("My reading of the tide",n.current.text.text.toString())
        }
    }

    @Test fun collectTwoRealRowsAndReopenThemFromBooksAndTopics() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(name: String) = onNodeWithContentDescription(name).performClick()
        tap("Select notes")
        tap("A promise kept")
        tap("A map that tells time")
        tap("Organize · 2")
        onNodeWithContentDescription("Collection name").performTextReplacement("Reading group one")
        tap("Create collection")
        tap("All notes")
        tap("Books & topics")
        onNodeWithContentDescription("Reading group one").performScrollTo().performClick()
        runOnIdle {
            assertEquals("Reading group one",n.collection)
            assertEquals(listOf(n.first,n.second),n.results())
        }
    }

    @Test fun keepTheKeyboardOnTheNextParagraphAfterEnter() = runDesktopComposeUiTest(1440,900) {
        val c = sampleAt(BOOKS)
        c.newNote(loose = true)
        val n = c.journey.journal
        setContent { Review(c, Viewport.WEB, false, true) }
        onNodeWithContentDescription("Paragraph opening").performTextInput("First.")
        onNodeWithContentDescription("Paragraph opening").performKeyInput { pressKey(Key.Enter) }
        onNodeWithContentDescription("Paragraph 1").assertIsFocused().performTextInput("Second.")
        runOnIdle { assertEquals(listOf("First.","Second."), n.current.order.map { it.label }) }
    }
}
