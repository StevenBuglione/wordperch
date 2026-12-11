package wordperch.ui.screens

import wordperch.client.MemoryStore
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
}
