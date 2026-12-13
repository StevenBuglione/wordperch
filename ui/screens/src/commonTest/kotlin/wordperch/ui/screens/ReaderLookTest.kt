package wordperch.ui.screens

import wordperch.client.MemoryStore
import wordperch.ui.screens.reader.FocusLine
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.focusPivot
import wordperch.ui.screens.reader.pageThemes
import wordperch.ui.screens.reader.sentenceSpan
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ReaderLookTest {
    private fun theme(id: String) = pageThemes.first { it.id == id }

    @Test
    fun aBookKeepsItsOwnLookOverTheDevicesDefault() {
        val store = MemoryStore()
        ReaderLook(store).theme(theme("paper")) // Settings: the device's default
        val lantern = ReaderLook(store, "lantern")
        assertEquals("paper", lantern.theme.id)
        assertFalse(lantern.ownLook)
        lantern.theme(theme("sepia")); lantern.scale(1.2f)
        assertTrue(lantern.ownLook)
        assertEquals("sepia", ReaderLook(store, "lantern").theme.id)
        assertEquals("paper", ReaderLook(store, "dune").theme.id)
        assertEquals("paper", ReaderLook(store).theme.id)
    }

    @Test
    fun aBooksLookCanBecomeEveryBooksOrGoBack() {
        val store = MemoryStore()
        val lantern = ReaderLook(store, "lantern")
        lantern.theme(theme("graphite"))
        lantern.useForEveryBook()
        assertFalse(lantern.ownLook)
        assertEquals("graphite", ReaderLook(store, "dune").theme.id)

        val dune = ReaderLook(store, "dune")
        dune.theme(theme("sepia"))
        dune.useDefault()
        assertEquals("graphite", dune.theme.id)
        assertEquals("graphite", ReaderLook(store, "dune").theme.id)
    }

    @Test
    fun focusPaceAndWordsStayOnePerDevice() {
        val store = MemoryStore()
        ReaderLook(store, "lantern").focusWords(3)
        assertEquals(3, ReaderLook(store, "dune").focusWords)
    }

    @Test
    fun aScreenReaderStepCoversTheRestOfTheSentence() {
        val words = "The lamps came on. Edda counted the boats, one by one! Then".split(" ")
        assertEquals(4, sentenceSpan(words, 0))
        assertEquals(7, sentenceSpan(words, 4))
        assertEquals(1, sentenceSpan(words, 11))
        assertEquals(60, sentenceSpan(List(100) { "word" }, 0))
    }

    @Test
    fun focusKeepsTheSourcePositionAcrossWhitespaceAndUnicode() {
        val page = FocusLine("  First  word.\n\n🌙  Moon rises!   ")
        assertEquals(2, page.wordAt(15))
        assertEquals(16, page.start(2))
        assertEquals(18, page.end(2))
        assertEquals(3, page.wordAt(18))
        assertEquals(4, page.wordAt(100))
        assertEquals("🌙 Moon rises!", page.context(3))
        assertEquals(0, page.previous(2))
        assertEquals(2, page.next(0))
        assertEquals("", FocusLine("  ").context(0))
        assertEquals(0..1, focusPivot("🌙"))
        assertEquals(1..2, focusPivot("be\u0301e"))
    }

    @Test
    fun focusFontAndVoiceAreOptInAndFollowTheDevice() {
        val store = MemoryStore()
        val look = ReaderLook(store, "first")
        assertFalse(look.focusVoice)
        assertFalse(look.focusSerif)
        look.focusVoice(true)
        look.focusSerif(true)
        assertTrue(ReaderLook(store, "second").focusVoice)
        assertTrue(ReaderLook(store, "second").focusSerif)
    }
}
