package wordperch.ui.screens.settings

import kotlinx.coroutines.test.runTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.client.ServerRelease
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.tokens.Device

/** #45: the quiet About line on each kind of device. */
class VersionLineTest {
    private val label = "0.1.0 Beta"

    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun theSameBuildAsTheServerIsUpToDate() {
        assertEquals(VersionLine("218 · Up to date", label), versionLine(218, label, ServerRelease("0.1.0", 218), Device.PHONE))
        // A server rolled back to an earlier build has nothing newer to offer.
        assertEquals(VersionLine("218 · Up to date", label), versionLine(218, label, ServerRelease("0.1.0", 217), Device.TV))
    }

    @Test fun aNewerServerBuildSaysHowToGetItOnThisDevice() {
        val server = ServerRelease("0.2.0", 221)
        assertEquals("A newer version is on your server (build 221). Reload this page to get it.",
            versionLine(218, label, server, Device.WEB).detail)
        assertEquals("A newer version is on your server (build 221). Ask your server's admin to install it on this TV.",
            versionLine(218, label, server, Device.TV).detail)
        assertEquals("Ask your server's admin to install it on this phone.", howToUpdate(Device.PHONE))
        assertEquals("Ask your server's admin to install it on this tablet.", howToUpdate(Device.TABLET))
        assertEquals("218", versionLine(218, label, server, Device.PHONE).value)
    }

    @Test fun withoutAnAnswerOrWithADevelopmentBuildNothingIsCompared() {
        assertEquals(VersionLine("218", label), versionLine(218, label, null, Device.WEB))
        assertEquals(VersionLine("218", label), versionLine(218, label, ServerRelease("0.1.0", 0), Device.WEB))
        assertEquals(VersionLine(label, "A development build"), versionLine(0, label, ServerRelease("0.1.0", 221), Device.WEB))
    }
}
