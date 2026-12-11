package wordperch.server

import wordperch.server.library.KavitaProgress
import wordperch.server.library.ReadPlace
import wordperch.server.library.anchorOffset
import wordperch.server.library.furthestPlace
import wordperch.server.library.kavitaPlace
import wordperch.server.library.kavitaTime
import wordperch.server.library.latestPlace
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class KavitaPlaceTest {
    private val hrefs = listOf("cover.xhtml", "c1.xhtml", "c2.xhtml", "c3.xhtml", "c4.xhtml")

    @Test fun kavitaPageIsTheSection() {
        // Kavita's page is the zero-based spine section the reader is on.
        assertEquals("c3.xhtml", kavitaPlace(hrefs, KavitaProgress(3, 5, "2026-12-01T10:00:00Z"))!!.href)
        // Kavita counted ten pages where WordPerch keeps five sections: placed proportionally.
        assertEquals("c3.xhtml", kavitaPlace(hrefs, KavitaProgress(6, 10, null))!!.href)
        assertTrue(kavitaPlace(hrefs, KavitaProgress(5, 5, null))!!.whole)
        assertNull(kavitaPlace(hrefs, KavitaProgress(0, 5, null)))
    }

    @Test fun readsKavitaDatesWithOrWithoutAZone() {
        assertEquals(1764583200, kavitaTime("2025-12-01T10:00:00Z"))
        assertEquals(1764583200, kavitaTime("2025-12-01T10:00:00"))
        assertEquals(1764583200, kavitaTime("2025-12-01T10:00:00.0000000"))
        assertEquals(0, kavitaTime(null))
    }

    @Test fun opensWhereTheReaderLastRead() {
        val here = ReadPlace("c1.xhtml", 400, at = 100)
        val kavita = ReadPlace("c3.xhtml", 0, at = 200)
        assertEquals(kavita, latestPlace(hrefs, here, kavita))
        assertEquals(here.copy(at = 300), latestPlace(hrefs, here.copy(at = 300), kavita))
        // In the same section WordPerch knows the paragraph.
        assertEquals(here, latestPlace(hrefs, here, kavita.copy(href = "c1.xhtml")))
    }

    @Test fun answersReachTheFurthestEitherReaderGot() {
        val here = ReadPlace("c3.xhtml", 400, at = 300)
        val kavita = ReadPlace("c2.xhtml", 0, at = 400)
        assertEquals(here, furthestPlace(hrefs, here, kavita))
        val finished = ReadPlace("c4.xhtml", 0, at = 400, whole = true)
        assertEquals(finished, furthestPlace(hrefs, here, finished))
    }

    @Test fun scrollAnchorIsTheParagraphBeforeIt() {
        val text = "Chapter One\n\nFirst.\n\nSecond.\n\nThird."
        assertEquals(text.indexOf("First."), anchorOffset(text, "//html[1]/BODY/APP-ROOT[1]/DIV[1]/P[3]"))
        assertEquals(0, anchorOffset(text, "//html[1]/BODY/P[1]"))
        assertEquals(text.indexOf("Third."), anchorOffset(text, "//P[40]"))
        assertEquals(0, anchorOffset(text, null))
    }
}
