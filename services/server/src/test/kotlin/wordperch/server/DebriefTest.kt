package wordperch.server

import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.chapterDebrief
import wordperch.server.library.ReaderNote
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The chapter debrief (F-17): moments from the text and the reader's notes, never past their place. */
class DebriefTest {
    // Read up to Chapter 2. "Morrow" is first met in Chapter 3, which the server leaves out of the scope.
    private val passages = listOf(
        AskPassage(1, "c1.xhtml", 0, 120, "Wren Hale kept the lantern at Saltmere. Every night Wren climbed the stair while the harbour slept."),
        AskPassage(1, "c1.xhtml", 121, 220, "Old Tobias Finch watched her from the quay. Tobias had kept the light before her."),
        AskPassage(2, "c2.xhtml", 0, 100, "A storm came in from Greyhaven. Wren and Tobias carried oil up the stair together."),
        AskPassage(2, "c2.xhtml", 101, 220, "In Greyhaven the boats stayed in. Wren, Tobias and the harbour master Ada Quill waited. Ada Quill said little."),
    )
    private val note = ReaderNote("n1", "book", "c2.xhtml", 0, 30, "A storm came in from Greyhaven.", "The storm is the turn.", 2, 1, 1)
    private val scope = AskScope(2, passages, listOf(note))

    @Test fun aChapterShowsWhoWasMetTheMostTogetherAndTheReadersNotes() {
        val d = chapterDebrief(scope, 2)
        assertTrue("Greyhaven" in d.met && "Ada Quill" in d.met, d.met.toString())
        assertTrue("Wren" !in d.met && "Tobias" !in d.met, "met earlier, not here")
        val kinds = d.moments.map { it.kind }
        assertTrue("first" in kinds && "together" in kinds && "note" in kinds, kinds.toString())
        val together = d.moments.first { it.kind == "together" }
        assertTrue(together.names.size >= 3, together.names.toString())
        assertTrue(together.quote in passages[3].text || together.quote.removeSuffix("…") in passages[3].text)
        assertEquals(1, d.notes)
        assertEquals("You wrote: The storm is the turn.", d.moments.first { it.kind == "note" }.title)
        // Every moment points at real text in this chapter.
        d.moments.filter { it.kind != "note" }.forEach { m -> assertEquals("c2.xhtml", m.href) }
    }

    @Test fun nothingPastTheReadersPlace() {
        assertTrue(chapterDebrief(scope, 3).moments.isEmpty())
        assertTrue(chapterDebrief(AskScope(null, emptyList(), emptyList()), 1).moments.isEmpty())
        val all = chapterDebrief(scope, 1).moments + chapterDebrief(scope, 2).moments
        assertTrue(all.none { "Morrow" in it.quote || "Morrow" in it.title })
    }
}
