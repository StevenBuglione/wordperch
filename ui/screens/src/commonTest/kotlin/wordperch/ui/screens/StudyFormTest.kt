package wordperch.ui.screens

import androidx.compose.ui.geometry.Rect
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.DisplayNote
import wordperch.ui.screens.library.coverFrame
import wordperch.ui.screens.notebook.NoteKind
import wordperch.ui.screens.notebook.category
import wordperch.ui.screens.notebook.headline
import wordperch.ui.screens.notebook.recallPrompt
import wordperch.ui.screens.study.AnswerBlock
import wordperch.ui.screens.study.StudyDraft
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.answerLayout
import wordperch.ui.screens.study.defaultForms
import wordperch.ui.screens.study.studyDraft
import wordperch.ui.screens.study.studyForms
import kotlin.test.*

class StudyFormTest {
    @Test fun editingAPassageKeepsItsMarkerOutsideTheTextAndAllowsExplicitConversion() {
        for (tag in listOf("explanation", "recap")) {
            val text = "A thought.\n\nAnother line."
            val body = "$text\n\n#$tag"
            val saved = studyDraft(body)
            assertEquals(text, saved.front)
            assertEquals(body, saved.body)
            assertEquals("$text #sea\n\n#$tag", saved.copy(front = "$text #sea").body)
            assertEquals(body, saved.copy(front = body).body)
            assertEquals("", saved.copy(front = "").body)
            assertEquals(text, saved.copy(saved = null).body)
            assertEquals("Q\n\nA\n\n#flashcard", saved.copy(mode = StudyForm.Card, front = "Q", back = "A").body)
            assertNull(studyDraft("Ordinary #$tag").saved)
        }
    }

    @Test fun cardsKeepBothSidesAndReviewDoesNotRevealTheAnswer() {
        val card = StudyDraft(StudyForm.Card, "Who wrote it?", "Iris\n\nShe signed the letter. #harbor")
        assertEquals(card, studyDraft(card.body))
        val note = DisplayNote("n", "Chapter 3", "The Beacon", "Chapter 3", card.body, 0L, "note", "A letter.")
        assertEquals(card.front, note.headline)
        assertEquals(card.front to "Iris\n\nShe signed the letter.", recallPrompt(note))
        val reflection = StudyDraft(StudyForm.Reflection, "An idea.\n\nAnother thought.", "Two reasons.\n\nFirst ...")
        assertEquals(reflection, studyDraft(reflection.body))
        assertEquals(NoteKind.QUESTION, note.category)
        assertFalse(card.copy(back = " ").complete)
        assertEquals(StudyForm.Note, studyDraft("Learning about #flashcard").mode)
    }

    @Test fun formsPreserveFieldBindingsAndRejectUnrecognizedControls() {
        val forms = mapOf("card" to listOf("Question", "Answer"), "note" to listOf("Thought"),
            "reflection" to listOf("Idea", "Reason"))
        assertEquals(StudyForm.Card, studyForms(forms).keys.first())
        assertEquals(defaultForms, studyForms(forms + ("note" to listOf("Delete"))))
        assertEquals(defaultForms, studyForms(forms + ("card" to listOf("Answer", "Question"))))
    }

    @Test fun sourceConstraintsSurviveUntrustedOrIncompletePrograms() {
        val m = AskMoment(1, "A", "B", "one", 10, 11)
        val a = AskAnswer("Why?", title = "A", moments = listOf(m, m.copy(chapter = 2)))
        val valid = listOf("Summary", "Compare", "Practice")
        assertEquals(valid, answerLayout(a.copy(components = valid)).map { it.name })
        assertEquals(AnswerBlock.Sources, answerLayout(a.copy(components = valid, moments = listOf(m)))[1])
        val plain = listOf(AnswerBlock.Summary, AnswerBlock.Sources)
        assertEquals(plain, answerLayout(a.copy(components = valid + "Mutation")))
        assertEquals(plain, answerLayout(a.copy(components = listOf("Summary", "Recall", "Trail"))))
    }

    @Test fun aCoverMovesContinuouslyToAndFromItsActualTile() {
        val from = Rect(220f, 360f, 300f, 480f)
        val to = Rect(100f, 30f, 250f, 254f)
        assertEquals(from, coverFrame(from, to, 0f))
        assertEquals(to, coverFrame(from, to, 1f))
        var previous = from.center.x
        for (step in 1..60) {
            val frame = coverFrame(from, to, step / 60f)
            assertTrue(frame.center.x <= previous && frame.top >= 0f)
            previous = frame.center.x
        }
        assertEquals(from, coverFrame(to, from, 1f))
    }
}
