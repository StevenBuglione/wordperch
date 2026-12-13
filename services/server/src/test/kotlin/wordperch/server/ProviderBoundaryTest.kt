package wordperch.server

import wordperch.server.library.ReaderFailure
import wordperch.server.providers.LocalReadingProvider
import wordperch.server.providers.ProviderRegistry
import wordperch.server.providers.ProviderSummaryPayload
import wordperch.server.providers.validateSummary
import wordperch.server.providers.ReadingProvider
import java.net.URI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class ProviderBoundaryTest {
    @Test
    fun registryNeverSilentlyFallsBackFromLocalToRemote() {
        val remote = object : ReadingProvider {
            override val id = "fixture"
            override val kind = "test"
            override val destination = "remote"
            override val model = "test-model"
            override val profile = "fixture:test-model"
            override suspend fun probe() = error("Selection must not contact the provider")
            override suspend fun studyPrompt(href: String, source: String) = error("Unexpected inference")
            override suspend fun chapterSummary(href: String, source: String, language: String) = error("Unexpected inference")
        }
        val local = LocalReadingProvider(URI("http://127.0.0.1:11434"), "qwen2.5:3b", "a".repeat(64))

        val remoteOnly = ProviderRegistry(listOf(remote))
        assertEquals("local_provider_unavailable", assertFailsWith<ReaderFailure> {
            remoteOnly.resolve(explicitId = null, allowRemote = true)
        }.reason)
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> {
            remoteOnly.resolve(explicitId = remote.id, allowRemote = false)
        }.reason)
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> {
            remoteOnly.resolve(explicitId = remote.profile, allowRemote = false)
        }.reason)
        assertEquals(remote.id, remoteOnly.resolve(explicitId = remote.id, allowRemote = true).id)

        val both = ProviderRegistry(listOf(remote, local))
        assertEquals(local.id, both.resolve(explicitId = null, allowRemote = false).id)
        assertEquals("provider_not_found", assertFailsWith<ReaderFailure> {
            both.resolve(explicitId = "unknown", allowRemote = true)
        }.reason)
    }

    @Test
    fun summaryValidationChecksBoundsAndExactUniqueQuote() {
        val passage = "A📖 harbor light blinked twice. The tide turned."
        val ok = validateSummary("ch1.xhtml", passage, ProviderSummaryPayload(
            "The harbor light blinked twice before the tide turned.", "The tide turned.",
        ))
        assertEquals("The tide turned.", passage.substring(ok.start, ok.end))
        assertEquals("ungrounded_enrichment", assertFailsWith<ReaderFailure> {
            validateSummary("ch1.xhtml", "The tide turned. The tide turned.",
                ProviderSummaryPayload("Repeated quote should fail.", "The tide turned."))
        }.reason)
        assertEquals("ungrounded_enrichment", assertFailsWith<ReaderFailure> {
            validateSummary("ch1.xhtml", passage, ProviderSummaryPayload("Short", "The tide turned."))
        }.reason)
    }
}
