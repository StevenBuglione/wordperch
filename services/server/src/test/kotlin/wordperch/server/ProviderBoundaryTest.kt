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
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermission
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ProviderBoundaryTest {
    @get:Rule val folder = TemporaryFolder()

    private fun executableStub(name: String, script: String): Path {
        val path = folder.root.toPath().resolve(name)
        Files.writeString(path, "#!/bin/sh\nset -eu\n$script\n")
        Files.setPosixFilePermissions(path, setOf(
            PosixFilePermission.OWNER_READ,
            PosixFilePermission.OWNER_WRITE,
            PosixFilePermission.OWNER_EXECUTE,
        ))
        return path
    }

    @Test
    fun codexCliAdapterPassesTextOnlyOnStdinValidatesOffsetsAndCleansWorkspace() = runBlocking {
        val argvLog = folder.root.toPath().resolve("argv.log")
        val workLog = folder.root.toPath().resolve("work.log")
        val stub = executableStub("fake-codex", """
            if [ "${'$'}1" = "--version" ]; then
              echo "codex-cli 0.166.0"
              exit 0
            fi
            printf '%s\n' "${'$'}@" > "$argvLog"
            pwd > "$workLog"
            out=""
            while [ "${'$'}#" -gt 0 ]; do
              case "${'$'}1" in
                -o) out="${'$'}2"; shift 2 ;;
                *) shift ;;
              esac
            done
            stdin_data=${'$'}(cat)
            if printf '%s' "${'$'}stdin_data" | grep -q "Write a factual summary"; then
              printf '{"summary":"A red bird returned safely home.","quote":"The bell rang."}' > "${'$'}out"
            else
              printf '{"question":"What rang at the end?","quote":"The bell rang."}' > "${'$'}out"
            fi
        """.trimIndent())

        val provider = CodexCliProvider(stub, "gpt-5.4-mini", timeoutSeconds = 10)
        val descriptor = provider.probe()
        assertTrue(descriptor.ready)
        assertEquals("official_codex_cli", descriptor.kind)
        assertEquals("remote", descriptor.destination)
        assertEquals("codex-cli 0.166.0", descriptor.version)
        assertEquals(listOf("study_prompt", "chapter_summary"), descriptor.tasks)

        val passage = "A📖 red bird flew home. The bell rang."
        val question = provider.studyPrompt("chapter.xhtml", passage)
        assertEquals("What rang at the end?", question.question)
        assertEquals("The bell rang.", passage.substring(question.start, question.end))

        // Verify book text never leaked into process arguments and temp workspace was removed.
        val argv = Files.readString(argvLog)
        assertFalse(argv.contains("red bird"), "Book text must not appear in process arguments")
        assertTrue(argv.contains("--ephemeral"))
        assertTrue(argv.contains("--sandbox"))
        assertTrue(argv.contains("read-only"))
        val tempWorkspace = Path.of(Files.readString(workLog).trim())
        assertFalse(Files.exists(tempWorkspace), "Temporary workspace must be deleted after completion")
        assertFalse(Files.exists(tempWorkspace.parent), "Temporary parent directory must be deleted after completion")

        val summary = provider.chapterSummary("chapter.xhtml", passage, "en")
        assertEquals("A red bird returned safely home.", summary.summary)
        assertEquals("The bell rang.", passage.substring(summary.start, summary.end))
    }

    @Test
    fun codexCliRejectsUngroundedQuotesAndCleansUpAfterTimeout() = runBlocking {
        val workLog = folder.root.toPath().resolve("timeout-work.log")
        val badQuoteStub = executableStub("bad-quote-codex", """
            out=""
            while [ "${'$'}#" -gt 0 ]; do
              case "${'$'}1" in
                -o) out="${'$'}2"; shift 2 ;;
                *) shift ;;
              esac
            done
            cat >/dev/null
            printf '{"question":"What happened?","quote":"An invented sentence."}' > "${'$'}out"
        """.trimIndent())
        val badProvider = CodexCliProvider(badQuoteStub, "gpt-5.4-mini", timeoutSeconds = 5)
        assertEquals("ungrounded_study_prompt", assertFailsWith<ReaderFailure> {
            badProvider.studyPrompt("chapter.xhtml", "The bell rang. A red bird flew home.")
        }.reason)

        val slowStub = executableStub("slow-codex", """
            pwd > "$workLog"
            cat >/dev/null
            sleep 30
        """.trimIndent())
        val slowProvider = CodexCliProvider(slowStub, "gpt-5.4-mini", timeoutSeconds = 1)
        val before = System.nanoTime()
        assertEquals("local_provider_unavailable", assertFailsWith<ReaderFailure> {
            slowProvider.studyPrompt("chapter.xhtml", "The bell rang. A red bird flew home.")
        }.reason)
        val elapsedMs = (System.nanoTime() - before) / 1_000_000
        assertTrue(elapsedMs < 5000, "Timeout should terminate quickly, took ${elapsedMs}ms")
        val tempWorkspace = Path.of(Files.readString(workLog).trim())
        assertFalse(Files.exists(tempWorkspace), "Temporary workspace must be cleaned up after timeout")
    }

    @Test
    fun registryNeverSilentlyFallsBackFromLocalToRemote() {
        val codex = CodexCliProvider(folder.root.toPath().resolve("missing"), "gpt-5.4-mini")
        val local = LocalReadingProvider(URI("http://127.0.0.1:11434"), "qwen2.5:3b", "a".repeat(64))

        val remoteOnly = ProviderRegistry(listOf(codex))
        assertEquals("local_provider_unavailable", assertFailsWith<ReaderFailure> {
            remoteOnly.resolve(explicitId = null, allowRemote = true)
        }.reason)
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> {
            remoteOnly.resolve(explicitId = codex.id, allowRemote = false)
        }.reason)
        assertEquals(codex.id, remoteOnly.resolve(explicitId = codex.id, allowRemote = true).id)

        val both = ProviderRegistry(listOf(codex, local))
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
