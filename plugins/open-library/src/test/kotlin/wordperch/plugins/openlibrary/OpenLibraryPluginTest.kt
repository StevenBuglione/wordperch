package wordperch.plugins.openlibrary

import wordperch.plugin.api.MetadataCandidate
import wordperch.plugin.api.ViewNode
import kotlin.test.Test
import kotlin.test.assertEquals

class OpenLibraryPluginTest {
    @Test fun `search results become candidates`() {
        val body = """{"docs":[{"key":"/works/OL1W","title":"A Fictional Edition","author_name":["Test Author"],
            "first_publish_year":1999,"subject":["Fiction","Sea stories"],"isbn":["0123456789","9780123456786"],
            "number_of_pages_median":321}]}"""
        val candidate = OpenLibraryClient(FakeContext()).parseSearch(body).single()
        assertEquals("openlibrary:/works/OL1W", candidate.reference)
        assertEquals(1999, candidate.firstPublishedYear)
        assertEquals("9780123456786", candidate.isbn13)
        assertEquals("https://openlibrary.org/works/OL1W", candidate.link)
    }

    @Test fun `the view shows only the facts that exist`() {
        val view = bookFacts(MetadataCandidate(reference = "openlibrary:/works/OL1W", firstPublishedYear = 1999))
        assertEquals(listOf(ViewNode.Row("First published", "1999")), view.children)
    }
}

private class FakeContext : wordperch.plugin.api.PluginContext {
    override val manifest get() = error("unused")
    override val log get() = error("unused")
    override val settings get() = error("unused")
    override val storage get() = error("unused")
    override val http get() = error("unused")
    override fun <T : Any> contribute(point: wordperch.plugin.api.ExtensionPoint<T>, extension: T) = Unit
    override fun schedule(name: String, every: kotlin.time.Duration, task: suspend () -> Unit) = Unit
    override fun onStop(action: () -> Unit) = Unit
}
