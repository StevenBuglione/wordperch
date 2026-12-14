package wordperch.ui.screens

import wordperch.client.ImportReport
import wordperch.ui.screens.settings.importSummary
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words

class ImportSummaryTest {
    @Test
    fun anImportSaysHowManyCompletedChaptersCameBack() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Put back 2 notes, 1 completed chapter.", importSummary(ImportReport(notes = 2, chapters = 1)))
        assertEquals("Put back 3 completed chapters. 1 already here, left as they were.",
            importSummary(ImportReport(chapters = 3, alreadyHere = 1)))
        assertEquals("Nothing new to put back.", importSummary(ImportReport()))
    }
}
