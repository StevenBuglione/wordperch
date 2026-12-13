package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.client.ApiException
import wordperch.study.*
import wordperch.ui.screens.study.StudyReturn
import wordperch.ui.screens.study.temporaryStudyOutage
import wordperch.ui.tokens.Device

class ExplanationSettingsTest {
    private val plan = PreparedStudy("operation", "prepared", 1, "explain", "reader",
        destination = "source", billing = "none", preview = StudyPage("explain"))

    private fun point(request: StudyRequest = StudyRequest("explain", noteId = "original")) =
        StudyReturn("book", 2, request, plan, 0, emptyList(), plan.copy(operationId = "second"))

    @Test fun onlyTransientLibraryFailuresCanOfferAnExplicitRestore() {
        for (code in listOf("upstream_unavailable", "storage_unavailable", "reader_unavailable")) {
            assertTrue(ApiException(503, code).temporaryStudyOutage())
            assertFalse(ApiException(403, code).temporaryStudyOutage())
        }
        assertFalse(ApiException(503, "provider_unavailable").temporaryStudyOutage())
        assertFalse(ApiException(409, "intelligence_conflict").temporaryStudyOutage())
        assertFalse(IllegalStateException().temporaryStudyOutage())
    }

    @Test fun settingsKeepsOneHopAndNoPreviewWhileAChildPanelCloses() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("notebook")
        val previous = point()
        model.openExplanationSettings(previous)
        assertTrue(model.fromExplanation)
        assertEquals(listOf(Route.Home("notebook"), Route.Home("settings")), model.stack.toList())
        model.backStep = { model.backStep = null; true }
        assertTrue(model.back())
        assertTrue(model.fromExplanation)
        assertTrue(model.back())
        assertFalse(model.fromExplanation)
        assertEquals(Route.Home("notebook"), model.route)
        assertSame(previous, model.studyReturn)
        assertNull(previous.plan.preview)
        assertNull(previous.highlight?.preview)
        assertEquals("second", previous.highlight?.operationId)
        assertTrue(model.back())
        assertNull(model.studyReturn)
    }

    @Test fun redirectsAndExplicitTabChangesForgetTheReturnPath() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        for (leave in listOf<() -> Unit>({ model.tab("settings") }, { model.tab("notebook") },
            { model.open(Route.Export()) }, { model.reset(Route.SignIn) })) {
            model.tab("notebook")
            model.openExplanationSettings(point())
            assertTrue(model.fromExplanation)
            leave()
            assertFalse(model.fromExplanation)
            assertNull(model.studyReturn)
        }
    }

    @Test fun onlyNotebookExplanationsOnPersonalSurfacesCanOpenSettings() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("home")
        model.openExplanationSettings(point())
        assertEquals(Route.Home(), model.route)
        model.tab("notebook")
        model.openExplanationSettings(point(StudyRequest("explain")))
        model.openExplanationSettings(point(StudyRequest("recap", noteId = "original")))
        assertEquals(Route.Home("notebook"), model.route)
        val tv = AppModel(TestPlatform(device = Device.TV), backgroundScope)
        tv.tab("notebook")
        tv.openExplanationSettings(point())
        assertEquals(Route.Home("notebook"), tv.route)
        assertNull(tv.studyReturn)
    }
}
