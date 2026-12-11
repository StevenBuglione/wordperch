package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import java.net.URI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class LocalReadingProviderTest {
    @Test
    fun selectableQuotesAreExactUniqueAndSafeAtSurrogateBoundaries() {
        val long = "x".repeat(159) + "📖after"
        val source = "The bell rang. The bell rang.\nA red bird flew home.\n$long"
        assertEquals(listOf("A red bird flew home.", "x".repeat(159)), selectableExcerpts(source))
    }

    @Test
    fun onlyAnUnambiguousExactQuoteProducesAnOffset() {
        val passage = "A📖 red bird. The bell rang."
        val result = validateQuestion("chapter.xhtml", passage, ProviderQuestion("What rang?", "The bell rang."))
        assertEquals(14, result.start)
        assertEquals("The bell rang.", passage.substring(result.start, result.end))
        for (wrong in listOf("The bell chimed.", "bird. The bell rang. ")) {
            assertEquals("ungrounded_study_prompt", assertFailsWith<ReaderFailure> {
                validateQuestion("chapter.xhtml", passage, ProviderQuestion("What rang?", wrong))
            }.reason)
        }
        assertFailsWith<ReaderFailure> {
            validateQuestion("chapter.xhtml", "The bell rang. The bell rang.", ProviderQuestion("What rang?", "The bell rang."))
        }
        assertFailsWith<IllegalArgumentException> {
            LocalReadingProvider(URI("http://example.test:11434"), "local", "a".repeat(64))
        }
    }
}
