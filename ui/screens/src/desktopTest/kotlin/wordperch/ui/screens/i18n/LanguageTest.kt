package wordperch.ui.screens.i18n

import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ago_days
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.language_device_detail
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The interface follows the reader's language, falls back to English and formats numbers its way (#139). */
class LanguageTest {
    @AfterTest fun deviceLanguage() = applyPlatformLocale(null)

    @Test fun stringsFollowTheChosenLanguage() = runTest {
        applyPlatformLocale("es")
        Words.load(UiLocale.of("es"))
        assertEquals("Guardar", tr(Res.string.common_save))
        assertEquals("hace 3 días", plural(Res.plurals.ago_days, 3, 3))
        assertEquals("hace 1 día", plural(Res.plurals.ago_days, 1, 1))
        applyPlatformLocale("en-XA")
        Words.load(UiLocale.of("en-XA"))
        assertEquals("⟦Šåʋé ŏ⟧", tr(Res.string.common_save))
        applyPlatformLocale("en")
        Words.load(UiLocale.of("en"))
        assertEquals("Save", tr(Res.string.common_save))
        assertEquals("Follows this device: Español", tr(Res.string.language_device_detail, "Español"))
        assertEquals("1 day ago", plural(Res.plurals.ago_days, 1, 1))
        // A language with no catalog shows English.
        applyPlatformLocale("fi")
        Words.load(UiLocale.of("fi"))
        assertEquals("Save", tr(Res.string.common_save))
    }

    @Test fun numbersFollowTheLanguage() {
        assertEquals("12,345", UiLocale("en").number(12_345))
        assertEquals("1234", UiLocale("es").number(1234))
        assertEquals("12.345", UiLocale("es").number(12_345))
        assertEquals("-1,000", UiLocale("en").number(-1000))
        assertEquals("1,5", UiLocale("es").decimal(1.5))
        assertEquals("2.0", UiLocale("en").decimal(2.0))
    }

    @Test fun aChoiceNamesTheLanguageAndItsDirection() {
        val pseudo = UiLocale.of("en-XA")
        assertEquals("en", pseudo.language); assertEquals("XA", pseudo.region); assertTrue(pseudo.pseudo)
        assertEquals("es", UiLocale.of("es").tag)
        assertTrue(UiLocale.of("ar").rtl)
        assertFalse(UiLocale.of("es").rtl)
        applyPlatformLocale("es")
        assertEquals("es", UiLocale.of("device").language, "device follows the platform's locale")
    }
}
