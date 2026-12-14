package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.KeyValueStore
import wordperch.reader.ReaderFont
import wordperch.reader.ReaderFonts
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.reader.LayoutControl
import wordperch.ui.screens.reader.PageLayout
import wordperch.ui.screens.reader.PageSetting
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.settings.fontCount
import wordperch.ui.screens.settings.fontProblem
import wordperch.ui.screens.settings.fontSize
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The page's fine layout (#144): presets, custom values, a book's own look and the words for a reader's fonts. */
class PageLayoutTest {
    private class Memory : KeyValueStore {
        val map = mutableMapOf<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    @Test fun everyControlStartsAtTheBookAsItIsSet() = runTest {
        Words.load(UiLocale("en"))
        val look = ReaderLook(Memory())
        assertEquals(PageSetting.Book, look.setting(hyphenation = true))
        for (control in PageLayout.all) assertEquals(control.default, control.choice(look.stored(control)), control.title)
        assertEquals("Book", PageLayout.paragraphs.label(null))
        assertEquals("Book", PageLayout.indent.label(null))
        assertEquals(1.5f, look.lineHeight(1.5f))
    }

    @Test fun presetsAndCustomValuesSetThePage() = runTest {
        Words.load(UiLocale("en"))
        val store = Memory()
        val look = ReaderLook(store)
        look.set(PageLayout.lineSpacing, "relaxed")
        look.set(PageLayout.paragraphs, "none")
        look.set(PageLayout.indent, "medium")
        look.set(PageLayout.letters, "0.04")
        look.set(PageLayout.words, "wide")
        look.set(PageLayout.margins, "28.0")
        look.hyphens(true)
        val s = look.setting(hyphenation = true)
        assertEquals(1.14f, s.lineFactor)
        assertEquals(0f, s.paragraphEm)
        assertEquals(1.5f, s.indentEm)
        assertEquals(0.04f, s.letterEm)
        assertEquals(0.1f, s.wordEm)
        assertEquals(28f, s.customMargin)
        assertTrue(s.hyphens)
        assertFalse(look.setting(hyphenation = false).hyphens, "no hyphens where the platform can't")
        assertEquals("custom", PageLayout.letters.choice(look.letters))
        assertEquals("+4%", PageLayout.letters.label(look.letters))
        assertEquals("28 pt", PageLayout.margins.label(look.margins))
        // Kept on the device as plain values, and read back the same.
        assertEquals("medium", store.map["reader.indent"])
        assertEquals(s, ReaderLook(store).setting(hyphenation = true))
    }

    @Test fun olderSettingsAndOddValuesReadSafely() {
        val store = Memory().apply { map["reader.spacing"] = "compact"; map["reader.margins"] = "wide"; map["reader.letters"] = "9"; map["reader.words"] = "lots" }
        val look = ReaderLook(store)
        assertEquals(0.88f, look.setting().lineFactor)
        assertNull(look.setting().customMargin, "a named margin isn't a custom one")
        assertEquals("normal", PageLayout.letters.choice(look.letters), "out of range is the default")
        assertEquals(0f, look.setting().letterEm)
        assertEquals(0f, look.setting().wordEm)
    }

    @Test fun customStepsStayInRangeAndRound() = runTest {
        Words.load(UiLocale("en"))
        val c = PageLayout.lineSpacing
        assertEquals(1.02f, c.nudge(1f, 1))
        assertEquals(0.8f, c.nudge(0.8f, -1))
        assertEquals(1.8f, c.nudge(1.79f, 3))
        assertEquals(0.3f, PageLayout.paragraphs.nudge(0.2f, 1))
        assertEquals(1f, PageLayout.customStart(c, "normal"))
        assertEquals(32f, PageLayout.customStart(PageLayout.margins, "normal"), "a named margin starts custom at a middle value")
        assertEquals(LayoutControl.CUSTOM, PageLayout.indent.choice("1.75"))
        assertEquals("1.75 em", PageLayout.indent.label("1.75"))
    }

    @Test fun aBookKeepsItsOwnLayoutApartFromTheDefault() {
        val store = Memory()
        ReaderLook(store).set(PageLayout.indent, "small")
        val book = ReaderLook(store, "b1")
        assertEquals(1f, book.setting().indentEm, "a book starts from the device's default")
        book.set(PageLayout.indent, "large")
        book.typeface("font:Harbor Display")
        assertTrue(book.ownLook)
        assertEquals("Harbor Display", book.ownFont)
        assertTrue(book.serif, "a reader's own typeface falls back to the serif until it loads")
        assertEquals(1f, ReaderLook(store).setting().indentEm, "other books keep the default")
        book.useDefault()
        assertEquals(1f, book.setting().indentEm)
        assertNull(book.ownFont)
    }

    @Test fun wordsForTheReadersFonts() = runTest {
        Words.load(UiLocale("en"))
        fun font(family: String, size: Long) = ReaderFont("f-$family-$size", family, "Regular", format = "ttf", fileName = "x.ttf", size = size, sha256 = "a", createdAt = 0)
        assertEquals("None yet", fontCount(ReaderFonts()))
        assertEquals("1 typeface", fontCount(ReaderFonts(listOf(font("Harbor", 1), font("Harbor", 2)))))
        assertEquals("2 typefaces", fontCount(ReaderFonts(listOf(font("b", 1), font("A", 2)))))
        assertEquals(listOf("A", "b"), ReaderFonts(listOf(font("b", 1), font("A", 2))).families.keys.toList())
        assertEquals("1 KB", fontSize(10))
        assertEquals("24 KB", fontSize(24_020))
        assertEquals("6.1 MB", fontSize(6_424_020))
        assertEquals("10 MB", fontSize(10L * 1024 * 1024))
        assertTrue("WOFF2" in fontProblem("font_too_large"))
        assertTrue(".ttc" in fontProblem("font_collection"))
        assertEquals("That didn't work. Try again in a moment.", fontProblem(null))
    }
}
