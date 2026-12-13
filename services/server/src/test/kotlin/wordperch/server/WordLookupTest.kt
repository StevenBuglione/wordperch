package wordperch.server

import kotlinx.coroutines.runBlocking
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.LocalDictionary
import wordperch.server.assistant.WordDraft
import wordperch.reader.WordRequest
import wordperch.reader.WordLocation
import wordperch.server.assistant.cleanWord
import wordperch.server.assistant.lookUpWord
import wordperch.server.library.ReaderFailure
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class WordLookupTest {
    private val passages = listOf(
        AskPassage(1, "c1.xhtml", 0, 60, "She lit the lantern and set it in the window."),
        AskPassage(3, "c3.xhtml", 0, 80, "The Lantern Keeper walked the harbour wall. Lanterns swung from every mast."),
        AskPassage(3, "c3.xhtml", 81, 120, "Her lantern was the last to go out."),
    )
    private val scope = AskScope(3, passages, emptyList())

    @Test fun findsTheWordOnlyInWhatHasBeenRead() { runBlocking {
        val found = lookUpWord(scope, WordRequest("lantern,"), null, null)
        assertEquals("lantern", found.word)
        // Whole words only: "Lanterns" is another word.
        assertEquals(3, found.count)
        assertEquals(1, found.firstChapter)
        assertEquals(listOf(1, 3), found.moments.map { it.chapter })
        assertTrue(found.moments.all { m -> passages.any { it.href == m.href && m.start >= it.start && m.end <= it.end } })
        // A book not started has nothing to find in.
        assertEquals(0, lookUpWord(AskScope(null, emptyList(), emptyList()), WordRequest("lantern"), null, null).count)
    } }

    @Test fun explainsWhyWhenThereIsNoDictionaryOrModel() { runBlocking {
        val found = lookUpWord(scope, WordRequest("lantern", translateTo = "es"), null, null)
        assertNull(found.definition)
        assertNotNull(found.defineReason)
        assertNull(found.translation)
        assertNotNull(found.translateReason)
    } }

    @Test fun prefersTheServersDictionaryAndItsPlainerForms() { runBlocking {
        val file = Files.createTempFile("words", ".tsv")
        Files.writeString(file, "# word\tpart\tdefinition\nlantern\tnoun\tA lamp with a transparent case.\n")
        val dictionary = LocalDictionary.read(file)
        var asked = 0
        val found = lookUpWord(scope, WordRequest("Lanterns"), dictionary) { _, _, _ -> asked++; WordDraft(definition = "never") }
        assertEquals("A lamp with a transparent case.", found.definition)
        assertEquals("dictionary", found.definedBy)
        assertEquals(0, asked)
        Files.delete(file)
    } }

    @Test fun usesTheModelForDefinitionsAndTranslations() { runBlocking {
        val seen = ArrayList<String?>()
        val found = lookUpWord(scope, WordRequest("lantern", "She lit the lantern and set it in the window.", "es"), null) { w, s, language ->
            seen.add(language)
            assertEquals("lantern", w); assertEquals("She lit the lantern and set it in the window.", s)
            if (language == null) WordDraft(partOfSpeech = "Noun", definition = "A lamp with a case around it.")
            else WordDraft(translation = "farol", sentence = "Ella encendió el farol.")
        }
        assertEquals(listOf(null, "Spanish"), seen)
        assertEquals("noun", found.partOfSpeech)
        assertEquals("model", found.definedBy)
        assertEquals("farol", found.translation)
        assertEquals("Ella encendió el farol.", found.sentenceTranslation)
        // Only translating doesn't ask for the definition again.
        seen.clear()
        val again = lookUpWord(scope, WordRequest("lantern", "She lit the lantern and set it in the window.", "fr", define = false), null) { _, _, l -> seen.add(l); WordDraft(translation = "lanterne") }
        assertEquals(listOf<String?>("French"), seen)
        assertNull(again.definition)
    } }

    @Test fun aSelectionUsesOnlyItsExactOccurrenceInsideTheConfirmedEdition() = runBlocking {
        val line = "A lantern flickered. She carried the lantern."
        val p = AskPassage(2, "chapter", 8, 8 + line.length, line)
        val book = AskScope(2, listOf(p), emptyList(), "edition")
        val start = p.start + line.lastIndexOf("lantern")
        val at = WordLocation("edition", p.href, start, start + 7)
        val input = WordRequest("lantern", translateTo = "es", define = false, location = at)
        val answer = lookUpWord(book, input, null) { w, sentence, lang ->
            assertEquals("lantern", w)
            assertEquals("She carried the lantern.", sentence)
            assertEquals("Spanish", lang)
            WordDraft(translation = "farol")
        }
        assertEquals("farol", answer.translation)
        for (bad in listOf(
            input.copy(location = at.copy(edition = "stale")),
            input.copy(location = at.copy(href = "other")),
            input.copy(location = at.copy(start = -1)),
            input.copy(location = at.copy(end = Int.MAX_VALUE)),
            input.copy(location = at.copy(start = start - 1, end = start + 6)),
            input.copy(location = at.copy(end = start + 4), word = "lant"),
            input.copy(location = null, sentence = "The lantern was gone."),
            input.copy(location = null, sentence = "She carried the lantern. Private notebook"),
            input.copy(location = null, word = "unread"),
        )) {
            val noAnswer = lookUpWord(book, bad, null) { _, _, _ -> error("Unverified text reached the model") }
            assertNull(noAnswer.translation)
            assertNotNull(noAnswer.translateReason)
        }
        val before = AskScope(2, listOf(p.copy(end = start, text = line.substring(0, start - p.start))), emptyList(), "edition")
        val missing = lookUpWord(before, input, null) { _, _, _ -> error("Read beyond the checkpoint") }
        assertNull(missing.translation)
        assertEquals(1, missing.count)
    }

    @Test fun refusesWhatIsNotAWord() { runBlocking {
        assertNull(cleanWord("12345"))
        assertEquals("script", cleanWord("<script>"))
        assertNull(cleanWord("a b"))
        assertEquals("don't", cleanWord("“don't”"))
        assertFailsWith<ReaderFailure> { lookUpWord(scope, WordRequest("!!"), null, null) }
        assertFailsWith<ReaderFailure> { lookUpWord(scope, WordRequest("lantern", translateTo = "xx"), null, null) }
    } }
}
