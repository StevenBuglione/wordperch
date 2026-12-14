package wordperch.ui.screens.settings

import wordperch.client.ChoiceOption
import wordperch.client.ViewNode
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** What VoiceOver and TalkBack read for each part a plugin sends (#107). */
class PluginViewsTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun aPluginsOwnLabelIsReadInPlaceOfItsVisibleWords() {
        assertEquals("Summaries of each chapter", ViewNode.Toggle("Summaries", "summaries", true, accessibilityLabel = "Summaries of each chapter").spoken())
        assertEquals("How searching questions are",
            ViewNode.Choice("Questions", "depth", listOf(ChoiceOption("a", "A"), ChoiceOption("b", "B")), "a", "How searching questions are").spoken())
        assertEquals("Mark for review", ViewNode.ActionButton("Mark for review", "review").spoken())
    }

    @Test fun everyOtherPartIsReadFromWhatItShows() {
        assertEquals("Chapters read, 12", ViewNode.Row("Chapters read", "12").spoken())
        assertEquals("Read, 40 percent", ViewNode.Progress("Read", 0.4).spoken())
        assertEquals("Guide, opens in your browser", ViewNode.Link("Guide", "https://example.test/").spoken())
        assertNull(ViewNode.Unsupported.spoken(), "a part from a newer catalog is skipped, so nothing is read")
    }
}
