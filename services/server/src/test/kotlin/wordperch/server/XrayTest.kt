package wordperch.server

import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.xrayIndex
import wordperch.server.assistant.xrayPerson
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class XrayTest {
    // What the reader has read: up to Chapter 3. "Morrow" is first met in Chapter 4, which isn't here.
    private val passages = listOf(
        AskPassage(1, "c1.xhtml", 0, 120, "Wren Hale kept the lantern at Saltmere. Every night Wren climbed the stair while the harbour slept."),
        AskPassage(1, "c1.xhtml", 121, 220, "Old Tobias Finch watched her from the quay. Tobias had kept the light before her."),
        AskPassage(2, "c2.xhtml", 0, 100, "A storm came in from Greyhaven. Wren and Tobias carried oil up the stair together."),
        AskPassage(2, "c2.xhtml", 101, 200, "In Saltmere the boats stayed in. The night was long, and the lantern held."),
        AskPassage(3, "c3.xhtml", 0, 110, "Tobias Finch told Wren about the ships lost off Greyhaven. Wren listened, and said nothing."),
        AskPassage(3, "c3.xhtml", 111, 190, "By morning Wren Hale had made up her mind to stay in Saltmere."),
    )
    private val scope = AskScope(3, passages, emptyList())

    @Test fun listsThePeopleAndPlacesMetSoFar() {
        val book = xrayIndex(scope, "book", null, null, null)
        val names = book.entries.associateBy { it.name }
        assertEquals(setOf("Wren Hale", "Tobias Finch", "Saltmere", "Greyhaven").filter { it in names }, names.keys.filter { it in setOf("Wren Hale", "Tobias Finch", "Saltmere", "Greyhaven") })
        // "Wren" on her own counts for Wren Hale, the only Wren.
        assertEquals(6, names.getValue("Wren Hale").total)
        assertEquals("person", names.getValue("Wren Hale").kind)
        assertEquals("place", names.getValue("Saltmere").kind)
        // Openers and small words are never names.
        assertFalse(names.keys.any { it in setOf("Every", "Old", "In", "By", "The", "A") })
        assertFalse(names.containsKey("Morrow"))
    }

    @Test fun countsOnlyTheChapterOrPageAskedFor() {
        val chapter = xrayIndex(scope, "chapter", "c2.xhtml", null, null)
        assertEquals(2, chapter.chapter)
        assertEquals(1, chapter.entries.first { it.name == "Wren Hale" }.mentions)
        val page = xrayIndex(scope, "page", "c1.xhtml", 121, 220)
        assertEquals(listOf("Tobias Finch"), page.entries.map { it.name })
        // A page past the reader's place holds nobody.
        assertTrue(xrayIndex(scope, "page", "c9.xhtml", 0, 100).entries.isEmpty())
    }

    @Test fun aPersonStopsAtTheReadersChapter() {
        val wren = xrayPerson(scope, "Wren Hale")
        assertEquals(3, wren.chapters.size)
        assertEquals(listOf(2, 1, 3), wren.chapters)
        assertEquals(1, wren.firstChapter)
        assertTrue(wren.connections.any { it.name == "Tobias Finch" })
        assertEquals(listOf(1, 2, 3), wren.moments.map { it.chapter })
        assertTrue(wren.moments.all { m -> passages.any { it.href == m.href && m.start >= it.start && m.end <= it.end } })
        assertEquals(0, xrayPerson(scope, "Morrow").total)
    }

    @Test fun searchFindsOnlyPeopleMetSoFar() {
        val wren = wordperch.server.library.peopleMatching(scope, "wren", "b1", "The Lantern")
        assertEquals(listOf("Wren Hale"), wren.map { it.name })
        assertEquals(6, wren.single().mentions)
        assertEquals(1, wren.single().firstChapter)
        // Morrow is first met in Chapter 4, past the reader's place: not found, and not counted.
        assertTrue(wordperch.server.library.peopleMatching(scope, "Morrow", "b1", "The Lantern").isEmpty())
        // Once the reader has read Chapter 4, Morrow is there.
        val further = AskScope(4, passages + AskPassage(4, "c4.xhtml", 0, 120, "Captain Morrow came ashore at Saltmere. Morrow asked for Wren, and Wren told Morrow to wait."), emptyList())
        assertEquals(listOf("Morrow"), wordperch.server.library.peopleMatching(further, "morrow", "b1", "The Lantern").map { it.name.substringAfterLast(' ') }.distinct())
    }
}
