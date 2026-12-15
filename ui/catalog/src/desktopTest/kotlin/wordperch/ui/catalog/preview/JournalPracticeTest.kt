package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*

@OptIn(ExperimentalTestApi::class)
class JournalPracticeTest {
    @Test fun selectedWordsAndLooseNotesNeverMasqueradeAsPassages() {
        val n = Journal()
        val p = JournalPage("My note", "What did I forget?", 0, 6, "").apply { loose = true }
        n.add(p)
        n.prepareCard("")
        val draft = assertNotNull(n.practice.draft)
        assertEquals("What did I forget?", draft.question.text.toString())
        assertFalse(draft.ready)
        assertNull(p.practiceSource)
        draft.answer.setTextAndPlaceCursorAtEnd("My own answer")
        val card = n.practice.keep(draft)
        assertSame(p, card.page)
        assertEquals("My own answer", card.answer.text.toString())
        assertEquals("What did I forget?", p.text.text.toString())
        n.prepareCard("My selected words")
        val next = assertNotNull(n.practice.draft)
        assertEquals("", next.question.text.toString())
        assertEquals("My selected words", next.answer.text.toString())
        assertNull(p.practiceSource)
        p.parts.add(NoteBlock("Passage").apply { citation = n.science })
        assertSame(n.science, p.practiceSource)
        assertEquals("Inbox", p.location)
    }

    @Test fun aTypedQuestionAndAnswerInALaterParagraphRemainEditable() {
        val n = Journal()
        val block = blockOf("Paragraph", "Which clue matters?\nThe last bell.")
        n.first.parts.add(block)
        n.first.draft.active = block
        n.prepareCard("")
        val draft = assertNotNull(n.practice.draft)
        assertEquals("Which clue matters?", draft.question.text.toString())
        assertEquals("The last bell.", draft.answer.text.toString())
        val card = n.practice.keep(draft)
        val revision = PracticeDraft(card, "Which clue appeared last?", "A bell.")
        assertEquals("Which clue matters?", card.question.text.toString())
        n.practice.keep(revision)
        assertEquals("A bell.", card.answer.text.toString())
        assertEquals("Which clue appeared last?", card.question.text.toString())
        assertEquals("Which clue matters?\nThe last bell.", block.text.text.toString())
        assertEquals(NOTE, n.first.text.text.toString())
    }

    @Test fun updatingTheOriginalParagraphRequiresConsentAndAnUnchangedSource() {
        val page = JournalPage("Draft", "What changed?\nA crossing closed.", 0, 6, "")
        val card = RecallPrompt(page)
        PracticeDraft(card, "What changed?", "A crossing closed.").apply()
        val edit = PracticeDraft(card, "What closed?", "The crossing.")
        assertTrue(edit.canUpdateNote)
        edit.updateNote = true
        edit.apply()
        assertEquals("What closed?\nThe crossing.", page.text.text.toString())
        val conflict = PracticeDraft(card, "What closed?", "The gate.")
        conflict.updateNote = true
        page.text.setTextAndPlaceCursorAtEnd("A later thought.")
        assertFalse(conflict.canUpdateNote)
        conflict.apply()
        assertEquals("A later thought.", page.text.text.toString())
        assertEquals("The gate.", card.answer.text.toString())
    }

    @Test fun queueRevisitsMissedCardsAndKeepsPreviousRatingsAfterEditing() {
        val c = sampleAt(Place.BOOKS)
        val n = c.journey.journal
        fun create(front: String, back: String): RecallPrompt {
            n.prepareCard(front)
            val draft = assertNotNull(n.practice.draft)
            draft.answer.setTextAndPlaceCursorAtEnd(back)
            return n.practice.keep(draft)
        }
        val a = create("Why did he stay?", "To wait for Mara.")
        val b = create("Where?", "At the gate.")
        n.openPractice(c)
        assertSame(a, n.desk.card)
        assertEquals("1 of 2", n.practice.progress(a))
        n.ratePractice(again = false)
        assertTrue(n.practice.history.isEmpty())
        n.revealed = true
        n.ratePractice(again = true)
        assertSame(b, n.desk.card)
        assertFalse(n.revealed)
        n.revealed = true
        n.ratePractice(again = false)
        assertSame(a, n.desk.card)
        assertEquals("2 of 2", n.practice.progress(a))
        n.revealed = true
        n.ratePractice(again = false)
        assertTrue(n.desk.finished)
        assertTrue(n.practice.due.isEmpty())
        n.practice.keep(PracticeDraft(a, "Why wait?", "To keep a promise."))
        assertEquals("Why did he stay?", n.practice.history.last().question)
        assertEquals(listOf(a), n.practice.due)
        assertEquals(2, n.practice.cards.size)
        c.back()
        assertEquals(Place.BOOKS, c.journey.current)
        n.openPractice(c)
        assertSame(a, n.desk.card)
        assertEquals("1 of 1", n.practice.progress(a))
        assertFalse(n.desk.finished)
    }

    @Test fun sampleReviewRemainsSeparateFromPersonalCards() {
        val n = Journal()
        n.practice.keep(PracticeDraft(n.first.prompt, "Private", "My answer"))
        n.desk.card = publicPrompt()
        n.desk.sharedSample = true
        n.revealed = true
        n.ratePractice(again = false)
        assertTrue(n.desk.finished)
        assertTrue(n.practice.history.isEmpty())
        assertEquals(listOf(n.first.prompt), n.practice.due)
    }

    @Test fun publicCardHidesPrivateHistoryWhileInspectingThePassage() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(Place.BOOKS)
        val n = c.journey.journal
        val personal = n.practice.keep(PracticeDraft(n.first.prompt, "Private", "My answer"))
        n.practice.rate(personal, false)
        setContent { Review(c, Viewport.TV, false, true) }
        onNodeWithContentDescription("Study a passage").performClick()
        onNodeWithContentDescription("Show answer").assertIsFocused().performClick()
        onNodeWithContentDescription("Review history").assertDoesNotExist()
        onNodeWithContentDescription("Source").performClick()
        onNodeWithText("Private").assertDoesNotExist()
        onNodeWithText(NOTE).assertDoesNotExist()
        onNodeWithContentDescription("Back to card").assertIsFocused().performClick()
        onNodeWithContentDescription("Got it").assertIsFocused().performClick()
        runOnIdle { assertEquals(1, n.practice.history.size) }
    }

    @Test fun hintKeepsTheAnswerHiddenAndDiscussionReturnsToTheSameCard() = runDesktopComposeUiTest(1194, 834) {
        val c = sampleAt(Place.EDITOR)
        val n = c.journey.journal
        n.prepareCard("What changed at the gate?")
        val draft = assertNotNull(n.practice.draft)
        draft.answer.setTextAndPlaceCursorAtEnd("His watch was over.")
        setContent { Review(c, Viewport.TABLET, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Review now")
        tap("Hint")
        onNodeWithText("His watch was over.").assertDoesNotExist()
        tap("Show answer")
        onNodeWithText("His watch was over.").assertIsDisplayed()
        tap("Explain")
        tap("Challenge me")
        tap("See source")
        onNodeWithText(n.first.source).assertIsDisplayed()
        tap("Back to card")
        onNodeWithText("His watch was over.").assertIsDisplayed()
        tap("Edit card")
        onNodeWithContentDescription("Answer").performTextReplacement("He chose to stay.")
        tap("Save changes")
        onNodeWithText("He chose to stay.").assertIsDisplayed()
        tap("Got it")
        tap("Return to note")
        runOnIdle {
            assertEquals(Place.EDITOR, c.journey.current)
            assertSame(n.first, n.current)
            assertEquals("He chose to stay.", n.practice.history.single().answer)
        }
    }
}
