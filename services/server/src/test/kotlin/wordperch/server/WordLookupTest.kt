package wordperch.server

import kotlinx.coroutines.runBlocking
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.LocalDictionary
import wordperch.server.assistant.WordDraft
import wordperch.server.assistant.WordRequest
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
        val found = lookUpWord(scope, WordRequest("lantern", "She lit the lantern.", "es"), null) { w, s, language ->
            seen.add(language)
            assertEquals("lantern", w); assertEquals("She lit the lantern.", s)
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
        val again = lookUpWord(scope, WordRequest("lantern", "She lit the lantern.", "fr", define = false), null) { _, _, l -> seen.add(l); WordDraft(translation = "lanterne") }
        assertEquals(listOf<String?>("French"), seen)
        assertNull(again.definition)
    } }

    @Test fun refusesWhatIsNotAWord() { runBlocking {
        assertNull(cleanWord("12345"))
        assertEquals("script", cleanWord("<script>"))
        assertNull(cleanWord("a b"))
        assertEquals("don't", cleanWord("“don't”"))
        assertFailsWith<ReaderFailure> { lookUpWord(scope, WordRequest("!!"), null, null) }
        assertFailsWith<ReaderFailure> { lookUpWord(scope, WordRequest("lantern", translateTo = "xx"), null, null) }
    } }
}
