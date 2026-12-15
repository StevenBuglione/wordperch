package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.*
import androidx.compose.ui.test.*
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.text.TextRange
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class NotebookPatternsTest {
    @Test fun blankPageToCornellCardWithoutPlayback() = runDesktopComposeUiTest(1440,900) {
        val c=sampleAt(BOOKS)
        c.newNote(loose=true)
        val n=c.journey.journal
        setContent { Review(c,Viewport.WEB,false,true) }
        fun field(name:String)=onNodeWithContentDescription(name)
        field("Start from a template").performClick()
        field("Cornell notes").performClick()
        field("Paragraph opening").performTextReplacement("Where was the map?")
        field("Paragraph 3").performTextReplacement("Under the bridge.")
        field("Practise this question").performClick()
        runOnIdle {
            val draft=assertNotNull(n.practice.draft)
            assertEquals("Where was the map?",draft.question.text.toString())
            assertEquals("Under the bridge.",draft.answer.text.toString())
            assertNull(draft.evidence)
            assertEquals(Margin.PRACTISE,n.desk.margin)
        }
    }

    @Test fun templatesKeepTheOriginalAndNeverIndexAnUnansweredHint() {
        for (pattern in ReadingPattern.entries) {
            val p=JournalPage("", "My claim",0,1,"")
            p.addPattern(pattern)
            assertEquals("My claim",p.order.first().label)
            assertEquals(1+pattern.prompts.size*2,p.order.size)
            assertFalse(p.searchable().any { it==pattern.prompts.first().second })
            assertTrue(p.draft.active.cue.isNotBlank())
        }
    }

    @Test fun singleSelectionFormatsBothParagraphsAndCanBeUndone() = runDesktopComposeUiTest(1440,900) {
        val c=sampleAt(BOOKS)
        c.newNote(loose=true)
        val p=c.journey.journal.current
        setContent { Review(c,Viewport.WEB,false,true) }
        fun field(name:String)=onNodeWithContentDescription(name)
        field("Paragraph opening").performTextReplacement("First line")
        field("Paragraph opening").performKeyInput { pressKey(Key.Enter) }
        field("Paragraph 1").performTextReplacement("Second line")
        field("Format").performClick()
        field("Select across paragraphs").performClick()
        field("Continuous writing").performTextInputSelection(TextRange(6,17))
        field("Bold").performClick()
        field("Done").performClick()
        runOnIdle {
            assertEquals(listOf("First line","Second line"),p.order.map { it.label })
            p.order.forEach { b ->
                b.text.edit { assertTrue(getSpanStyles(TextRange(0,length)).isNotEmpty()) }
            }
        }
        field("Undo text edit").performClick()
        runOnIdle {
            p.order.forEach { b ->
                b.text.edit { assertTrue(getSpanStyles(TextRange(0,length)).isEmpty()) }
            }
        }
    }

    @Test fun editCannotReachBeyondAnEmbedOrUndoNewWriting() {
        val p=JournalPage("", "First",0,1,"")
        val body=blockOf("Paragraph","Second")
        val source=NoteBlock("Passage").apply { citation=Journal().first }
        p.parts.addAll(listOf(body,source,blockOf("Paragraph","End")))
        val edit=ContinuousWriting(p)
        assertEquals("First\nSecond",edit.field.text.toString())
        edit.field.edit { replace(2,9,"y") }
        edit.apply()
        assertEquals("Fiyond",p.text.text.toString())
        assertSame(source,p.order[1])
        p.text.setTextAndPlaceCursorAtEnd("Changed again")
        edit.undo()
        assertEquals("Changed again",p.text.text.toString())
        assertTrue(p.draft.notice.contains("newer"))
    }

    @Test fun buildAndTraverseTableByKeyboard() = runDesktopComposeUiTest(1440,900) {
        val c=sampleAt(BOOKS)
        c.newNote(loose=true)
        val p=c.journey.journal.current
        setContent { Review(c,Viewport.WEB,false,true) }
        fun field(name:String)=onNodeWithContentDescription(name)
        field("Insert").performClick()
        field("Table").performScrollTo().performClick()
        field("Claim").performClick().performTextReplacement("Year")
        field("Claim").performKeyInput { pressKey(Key.Tab) }
        field("Evidence").assertIsFocused().performTextReplacement("Event")
        field("Table tools").performClick()
        field("Add column").performClick()
        field("Column 3").assertIsFocused().performTextReplacement("Source")
        field("Cell 1, 3").performClick().performKeyInput { pressKey(Key.Tab) }
        field("Cell 2, 1").assertIsFocused().performKeyInput { withKeyDown(Key.ShiftLeft) { pressKey(Key.Tab) } }
        field("Cell 1, 3").assertIsFocused()
        field("Move column earlier").performClick()
        field("Remove column").performClick()
        field("Undo table change").performClick()
        runOnIdle {
            val t=assertNotNull(p.parts.last().table)
            assertEquals(listOf("Year","Source","Event"),t.cells.first().map { it.text.toString() })
            assertEquals(3,t.cells.size)
        }
    }

    @Test fun mapIsDirectedAndCyclicWithExtraBooksRenameAndRecovery() {
        val n=Journal()
        val map=n.first.embed(listOf(n.second,n.science),"Idea map")
        assertTrue(map.tree)
        val last=n.pages.last()
        assertTrue(map.connect(n.science,last,"challenges"))
        assertTrue(map.connect(last,n.second,"echoes"))
        assertFalse(map.connect(last,n.second,"echoes"))
        assertFalse(map.connect(last,last,"loop"))
        assertFalse(map.tree)
        n.second.heading.setTextAndPlaceCursorAtEnd("Revised title")
        assertEquals("Revised title",map.edges.last().to.name)
        map.disconnect(map.edges.last())
        assertFalse("echoes" in map.words())
        map.restoreEdge()
        assertTrue("echoes" in map.words())
        n.library.drop(6).take(12).forEach { map.connect(n.science,it,"related") }
        assertEquals(15,map.sources.size)
        assertEquals(15,map.annotations.size)
    }

    @Test fun sourceChoiceBelongsToOneCardAndChangesItsReviewState() {
        val n=Journal()
        val p=n.first
        p.embed(listOf(n.second,n.science),"Comparison")
        val a=RecallPrompt(p)
        val b=RecallPrompt(p)
        assertEquals(listOf(p,n.second,n.science),p.evidence())
        val old=PracticeAttempt(a,false)
        val draft=PracticeDraft(a)
        draft.evidence=n.science
        assertSame(p,a.evidence)
        n.practice.keep(draft)
        assertSame(n.science,a.evidence)
        assertSame(p,b.evidence)
        assertFalse(old.unchanged())
    }

    @Test fun newConnectionsBelongToTheActivePageAndUndoKeepsManualLinks() {
        val n=Journal()
        val p=JournalPage("Stone", "A lighthouse",0,1,"",tag="")
        n.add(p)
        val plan=n.connections()
        val target=assertNotNull(plan.match).page
        assertTrue(target.name.contains("lighthouse",ignoreCase=true))
        val prior=n.first.links.toList()
        plan.toggle()
        assertTrue(target in p.links)
        p.insert(NoteBlock("Link to note",target))
        plan.toggle()
        assertTrue(target in p.links)
        assertEquals(prior,n.first.links.toList())
        assertTrue(p.extraTags.isEmpty())
        val extracted=assertNotNull(n.extract("My idea","A lighthouse"))
        assertTrue(p in extracted.links && extracted in p.links)
    }

    @Test fun followUpsStayOnTheRequestedBlockAndCancelDoesNotWrite() {
        val n=Journal()
        val p=n.first
        val e=p.edit
        val s=e.session
        s.propose(n,"Make a section: A link in time")
        assertFalse(e.link)
        p.draft.jump(p.parts.last())
        s.propose(n,"Also add a question: What changed?")
        assertSame(p.draft.first,e.target)
        assertTrue(s.heading && e.question)
        assertEquals("What changed?",s.questionText)
        s.propose(n,"Cancel")
        assertFalse(e.pending)
        assertEquals(3,p.order.size)
        s.propose(n,"Tag: Memory")
        e.apply(p,n.second)
        assertTrue("Memory" in p.topics)
        e.undo(p)
        assertFalse("Memory" in p.topics)
    }

    @Test fun spreadsheetPastePreservesRowsAndOnlyUndoesUntouchedImports() {
        val grid=NoteTable()
        grid.cells[1][0].setTextAndPlaceCursorAtEnd("Original")
        grid.paste.setTextAndPlaceCursorAtEnd("A\tB\tC\nD\tE\n")
        grid.appendRows()
        assertEquals(3,grid.columns)
        assertEquals(4,grid.cells.size)
        assertEquals("E",grid.cells.last()[1].text.toString())
        grid.undo()
        assertEquals(2,grid.columns)
        assertEquals("Original",grid.cells.last()[0].text.toString())
        grid.paste.setTextAndPlaceCursorAtEnd("A\tB")
        grid.appendRows()
        grid.cells.last()[1].setTextAndPlaceCursorAtEnd("Later")
        grid.undo()
        assertEquals("Later",grid.cells.last()[1].text.toString())
    }

    @Test fun portableCopyKeepsTheOriginalEvidenceAndMapLabels() {
        val n=Journal()
        val p=JournalPage("A \"map\"", "My own words",0,2,"",tag="Travel")
        p.parts.add(blockOf("Table","One|two"))
        p.parts.add(NoteBlock("Passage").apply { citation=n.second })
        val map=p.embed(listOf(n.first,n.second),"Idea map")
        map.connect(n.second,n.first,"depends on")
        val copy=p.markdown()
        assertTrue(copy.startsWith("---\ntitle: \"A \\\"map\\\"\""))
        for (word in listOf("> "+n.second.source,"My own words","One\\|two","[[A promise kept]]","depends on","Travel"))
            assertTrue(word in copy,word)
    }

    @Test fun phoneBuildsANewPageFromTwoNotesWithoutAlteringEither() = runDesktopComposeUiTest(402,874) {
        val c=sampleAt(BOOKS)
        val n=c.journey.journal
        val bookText=n.second.text.text.toString()
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun tap(label:String)=onNodeWithContentDescription(label).performClick()
        tap("Select notes")
        tap("A promise kept")
        tap("A map that tells time")
        tap("Organize · 2")
        onNodeWithContentDescription("Build a synthesis page").performScrollTo().performClick()
        runOnIdle {
            assertEquals(listOf(n.first,n.second),n.current.links)
            assertEquals(listOf(n.first,n.second),n.current.evidence())
            assertEquals(bookText,n.second.text.text.toString())
            assertEquals("Reading synthesis",n.current.name)
            assertTrue(n.shelves.selection.isEmpty())
        }
    }

    @Test fun addAReverseConnectionAndCheckTextViewOnTablet() = runDesktopComposeUiTest(1194,834) {
        val c=sampleAt(BOOKS)
        val n=c.journey.journal
        c.newNote(loose=true)
        val map=n.current.embed(listOf(n.first,n.second),"Idea map")
        setContent { Review(c,Viewport.TABLET,false,true) }
        fun field(label:String)=onNodeWithContentDescription(label)
        fun tap(label:String)=field(label).performScrollTo().performClick()
        tap("Explore A map that tells time")
        tap("Edit connections")
        field("Relationship").performScrollTo().performTextReplacement("echoes")
        tap("Connect to A promise kept")
        tap("Add connection")
        tap("Explore A promise kept")
        tap("Text view")
        runOnIdle {
            assertTrue(map.plain)
            assertEquals(2,map.edges.size)
            assertEquals(n.second,map.edges.last().from)
            assertEquals(n.first,map.edges.last().to)
            assertEquals("echoes",map.edges.last().label.text.toString())
        }
    }
}
