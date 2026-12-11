package wordperch.server

import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.builtParts
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AskPartsTest {
    private val passages = listOf(
        AskPassage(1, "c1.xhtml", 0, 120, "Wren Hale kept the lantern at Saltmere. Every night Wren climbed the stair while the harbour slept."),
        AskPassage(1, "c1.xhtml", 121, 220, "Old Tobias Finch watched her from the quay. Tobias had kept the light before her."),
        AskPassage(2, "c2.xhtml", 0, 100, "A storm came in from Greyhaven. Wren and Tobias carried oil up the stair together."),
        AskPassage(2, "c2.xhtml", 101, 200, "In Saltmere the boats stayed in. The night was long, and the lantern held."),
        AskPassage(3, "c3.xhtml", 0, 110, "Tobias Finch told Wren about the ships lost off Greyhaven. Wren listened, and said nothing."),
        AskPassage(3, "c3.xhtml", 111, 190, "By morning Wren Hale had made up her mind to stay in Saltmere."),
    )
    private val scope = AskScope(3, passages, emptyList())

    @Test fun buildsATableOfPeopleUpToTheReadersPlace() {
        val table = builtParts("Who are the characters so far?", scope).single()
        assertEquals("table", table.kind)
        assertEquals(listOf("Name", "First seen", "Mentions"), table.columns)
        assertEquals(listOf("Wren Hale", "Chapter 1", "6"), table.rows.first())
        assertEquals("Up to Chapter 3", table.caption)
    }

    @Test fun chartsOneNameChapterByChapter() {
        val chart = builtParts("How often does Tobias appear? Show a chart", scope).first { it.kind == "chart" }
        assertEquals(listOf("Ch 1", "Ch 2", "Ch 3"), chart.bars.map { it.label })
        assertTrue(chart.bars.all { it.value > 0 })
    }

    @Test fun quizAnswersAreRightAndGlossaryHasTabs() {
        val parts = builtParts("Make me a glossary and a quiz", scope)
        assertEquals(listOf("People", "Places"), parts.first { it.kind == "glossary" }.tabs.map { it.name })
        val quiz = parts.first { it.kind == "quiz" }.quiz
        assertTrue(quiz.isNotEmpty())
        quiz.forEach { item -> assertTrue(item.explain.endsWith(item.choices[item.answer] + ".")) }
    }

    @Test fun plainQuestionsGetNoParts() {
        assertTrue(builtParts("Why did Wren stay?", scope).isEmpty())
        assertTrue(builtParts("Who are the characters?", AskScope(null, emptyList(), emptyList())).isEmpty())
    }

    @Test fun refinesAPartByChapterCountAndKind() {
        // One chapter: counts are that chapter's alone, and the caption says so.
        val inTwo = builtParts("People so far: only chapter 2", scope).single()
        assertEquals("Chapter 2 only", inTwo.caption)
        assertTrue(inTwo.rows.all { it[2].toInt() <= 2 })
        // The top few.
        val top = builtParts("People so far: top 1", scope).single()
        assertEquals(1, top.rows.size)
        assertEquals("Up to Chapter 3, top 1", top.caption)
        // One kind of name in the glossary, and no separate table of places.
        val places = builtParts("Glossary: only places", scope)
        assertEquals(listOf("Places"), places.single().tabs.map { it.name })
        // A chapter that names no one yet still answers, and says so.
        val quiet = builtParts("People so far: only chapter 3", AskScope(3, passages.filter { it.chapter < 3 }, emptyList())).single()
        assertTrue(quiet.rows.isEmpty())
        assertEquals("No one is named yet in the part of Chapter 3 you've read.", quiet.caption)
        // A chapter past the reader's place is ignored.
        assertEquals("Up to Chapter 3", builtParts("People so far: only chapter 9", scope).single().caption)
    }
}
