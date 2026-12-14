package wordperch.server

import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.server.providers.AgentCheck

/** The household update's provider check (#208), without an engine or an account. */
class AgentCheckTest {
    private val noEngine = Files.createTempDirectory("no-engine").toString()
    private val router = mapOf("WORDPERCH_OPENROUTER_MODEL" to "synthetic/reader:free", "WORDPERCH_OPENROUTER_ENDPOINT" to "synthetic",
        "WORDPERCH_OPENROUTER_CEILING_USD" to "0.01")

    private fun JsonObject.provider(id: String) = getValue("providers").jsonObject.getValue(id).jsonObject
    private fun JsonObject.ready() = getValue("ready").jsonPrimitive.boolean
    private fun JsonObject.reason() = get("reason")?.jsonPrimitive?.content

    @Test
    fun openRouterRunsOnlyThroughOpenCodeSoItNeedsTheArchiveAndAnEngine() {
        // #157: readers' OpenRouter keys run only through OpenCode in the agent runtime.
        val waiting = AgentCheck.run(router + mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter", "XDG_RUNTIME_DIR" to noEngine))
        assertFalse(waiting.ready())
        assertEquals(wordperch.server.providers.AgentImages.OPENCODE_WAITING, waiting.provider("openrouter").reason())
        val placed = AgentCheck.run(router + mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter", "XDG_RUNTIME_DIR" to noEngine,
            "WORDPERCH_OPENCODE_ARCHIVE" to "/nonexistent/opencode-linux-x64.tar.gz"))
        assertFalse(placed.ready())
        assertEquals(AgentCheck.NO_ENGINE, placed.provider("openrouter").reason())
        assertNull(placed.provider("openrouter")["ready"]?.jsonPrimitive?.boolean?.takeIf { it })
    }

    @Test
    fun withoutAnEngineEveryProviderStaysOffWithTheReason() {
        val result = AgentCheck.run(router + mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter,claude", "XDG_RUNTIME_DIR" to noEngine,
            "WORDPERCH_OPENCODE_ARCHIVE" to "/nonexistent/opencode-linux-x64.tar.gz"))
        assertFalse(result.ready())
        assertEquals(AgentCheck.NO_ENGINE, result["environment"]?.jsonPrimitive?.content)
        for (id in listOf("openrouter", "claude")) {
            assertFalse(result.provider(id).ready())
            assertEquals(AgentCheck.NO_ENGINE, result.provider(id).reason())
        }
    }

    @Test
    fun aRouteTheServerWouldRefuseIsReportedHereInstead() {
        // The server takes a ceiling more than 0 and at most 1 US dollar; a ceiling of 0 once stopped a household build.
        for ((name, bad) in listOf("WORDPERCH_OPENROUTER_CEILING_USD" to "0", "WORDPERCH_OPENROUTER_CEILING_USD" to "1.5",
            "WORDPERCH_OPENROUTER_CEILING_USD" to "a cent", "WORDPERCH_OPENROUTER_MODEL" to "openrouter/auto",
            "WORDPERCH_OPENROUTER_ENDPOINT" to "*", "WORDPERCH_OPENROUTER_MODEL" to "synthetic/priced")) {
            val result = AgentCheck.run(router + mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter", "XDG_RUNTIME_DIR" to noEngine,
                "WORDPERCH_OPENCODE_ARCHIVE" to "/nonexistent/opencode-linux-x64.tar.gz", name to bad))
            assertFalse(result.provider("openrouter").ready(), bad)
            val reason = result.provider("openrouter").reason().orEmpty()
            assertTrue(reason.startsWith(name), "$bad: $reason")
        }
        val zero = AgentCheck.run(router + mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter", "XDG_RUNTIME_DIR" to noEngine,
            "WORDPERCH_OPENROUTER_CEILING_USD" to "0"))
        assertEquals("WORDPERCH_OPENROUTER_CEILING_USD is 0: it must be more than 0 and at most 1 US dollar, such as 0.01. " +
            "It is the most one request may cost.", zero.provider("openrouter").reason())
    }

    @Test
    fun aProviderThisBuildCantOfferIsNamedWithItsReason() {
        val result = AgentCheck.run(mapOf("WORDPERCH_AI_PROVIDERS" to "codex,openrouter,gemini", "WORDPERCH_OPENROUTER_MODEL" to "x",
            "XDG_RUNTIME_DIR" to noEngine))
        assertFalse(result.ready())
        // Codex waits for the archive the owner places on the server (#170), and only Codex does.
        assertEquals(wordperch.server.providers.AgentImages.CODEX_WAITING, result.provider("codex").reason())
        assertEquals("OpenRouter needs WORDPERCH_OPENROUTER_ENDPOINT, WORDPERCH_OPENROUTER_CEILING_USD", result.provider("openrouter").reason())
        assertEquals("This build of WordPerch doesn't offer gemini", result.provider("gemini").reason())
    }
}
