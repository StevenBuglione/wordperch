package wordperch.ui.screens

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import wordperch.client.ApiException

/** A PDF the server can't turn into reading text says why, on every device, without offering to try again (#124). */
class PdfProblemTest {
    @Test fun aScannedPdfSaysItHasNoTextToRead() {
        val failed = failure(ApiException(422, "pdf_without_text"))
        assertEquals("This PDF has no text to read", failed.book?.title)
        assertTrue(failed.book!!.scan)
        assertTrue("scan" in failed.message)
        assertTrue(!failed.signedOut && !failed.unreachable)
    }

    @Test fun eachPdfRefusalHasItsOwnTitle() {
        assertEquals(
            listOf("This PDF is locked", "This PDF can't be opened", "This PDF is too long to read here"),
            listOf("unsupported_pdf_encryption", "invalid_pdf", "pdf_text_limit").map { failure(ApiException(422, it)).book?.title },
        )
        assertTrue(listOf("unsupported_pdf_encryption", "invalid_pdf", "pdf_text_limit").none { failure(ApiException(422, it)).book!!.scan })
    }

    @Test fun otherFailuresAreNotAboutTheBook() {
        assertNull(failure(ApiException(503, "upstream_unavailable")).book)
        assertNull(failure(ApiException(422, "invalid_epub")).book)
    }
}
