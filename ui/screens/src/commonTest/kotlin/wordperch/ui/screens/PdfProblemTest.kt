package wordperch.ui.screens

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import wordperch.client.ApiException

/** A PDF the server can't open says why, on every device, without offering to try again (#124). */
class PdfProblemTest {
    @Test fun eachPdfRefusalHasItsOwnTitle() {
        assertEquals(
            listOf("This PDF is locked", "This PDF can't be opened", "This PDF is too long to read here"),
            listOf("unsupported_pdf_encryption", "invalid_pdf", "pdf_text_limit").map { failure(ApiException(422, it)).book?.title },
        )
        val locked = failure(ApiException(422, "unsupported_pdf_encryption"))
        assertTrue("password" in locked.message)
        assertTrue(!locked.signedOut && !locked.unreachable)
    }

    @Test fun otherFailuresAreNotAboutTheBook() {
        assertNull(failure(ApiException(503, "upstream_unavailable")).book)
        assertNull(failure(ApiException(422, "invalid_epub")).book)
    }
}
