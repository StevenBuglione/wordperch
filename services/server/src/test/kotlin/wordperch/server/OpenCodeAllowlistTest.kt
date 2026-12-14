package wordperch.server

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.opencode.OpenCodeAllowlist
import wordperch.intelligence.opencode.OpenCodeBook
import wordperch.intelligence.opencode.OpenCodeFailure
import wordperch.intelligence.opencode.OpenCodeNote
import wordperch.intelligence.opencode.OpenCodeOutcome
import wordperch.intelligence.opencode.OpenCodeProblem
import wordperch.intelligence.opencode.OpenCodeTools

/**
 * #157's allowlist run in the stand-in engine: WordPerch's tools serve one reader's book to one task at a path only
 * that task knows, staged files reach `/work` read-only, OpenCode may call only the listed tools, and every container
 * is gone afterwards. The live run with the real programs is in [OpenCodeAllowlistLiveTest].
 */
class OpenCodeAllowlistTest {
    private val bench = OpenCodeBench()
    private val openCode = bench.openCode

    @AfterTest fun close() = bench.close()

    /** The server's fields the relay puts on every completion; the stand-in OpenRouter answers in this schema. */
    private val pinned = buildJsonObject {
        putJsonObject("response_format") {
            put("type", "json_schema")
            putJsonObject("json_schema") { put("name", "explanation"); putJsonObject("schema") { } }
        }
    }

    private fun book(reader: String) = OpenCodeBook("The River Key", listOf("Mara left the old iron key with Jory. ($reader)", "Jory waited."),
        listOf(OpenCodeNote(1, "Mara trusts Jory. ($reader)")))

    private fun allowlist(reader: String) = OpenCodeAllowlist(book(reader), mapOf("shelf-notes.txt" to "Shelf note ($reader)".encodeToByteArray()))

    private fun run(agent: OpenCodeStandIn.Agent, allowlist: OpenCodeAllowlist? = allowlist("reader-a")): OpenCodeOutcome {
        openCode.agent = agent
        return openCode.containers.run(bench.router.good, StandInRouter.ROUTE.model, pinned, "Explain the passage.", 20, allowlist)
    }

    private fun env(spec: JsonObject) = spec["Env"]!!.jsonArray.map { it.jsonPrimitive.content }
        .associate { it.substringBefore('=') to it.substringAfter('=') }

    private fun settle() {
        val until = System.nanoTime() + 5_000_000_000L
        while (openCode.alive > 0 && System.nanoTime() < until) Thread.sleep(20)
    }

    @Test fun anAllowedToolServesOnlyThisReadersBookAtThisTasksPath() {
        val outcome = run(OpenCodeStandIn.Agent.PASSAGE_TOOL)
        assertEquals("[wordperch_get_passage:completed]", outcome.calls.toString())
        assertEquals(listOf("returned"), outcome.tools.filter { it.tool != null }.map { it.outcome })
        assertEquals(1, outcome.completions.size)

        val bundle = openCode.bundles.single()
        val path = bundle["token"]!!.jsonPrimitive.content
        assertTrue(Regex("[A-Za-z0-9_-]{43}").matches(path), "a 256-bit path made for this task")
        assertEquals(listOf("Mara left the old iron key with Jory. (reader-a)", "Jory waited."),
            bundle["passages"]!!.jsonArray.map { it.jsonPrimitive.content })

        // Three containers: the tools first, then the relay, then OpenCode, which reaches the tools directly.
        val (tools, relay, agent) = openCode.created.also { assertEquals(3, it.size) }
        assertEquals(listOf(OpenCodeTools.BINARY), tools["Entrypoint"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("http://10.89.0.3:3128", env(tools)["HTTPS_PROXY"], "like every agent, only the egress proxy")
        assertTrue(env(relay).keys.none { "OPENCODE" in it })
        val settings = env(agent)
        assertEquals("localhost,127.0.0.1,::1,10.89.0.2", settings["NO_PROXY"])
        val config = Json.parseToJsonElement(settings.getValue("OPENCODE_CONFIG_CONTENT")).jsonObject
        assertEquals("http://10.89.0.2:${OpenCodeTools.PORT}/mcp/$path",
            config["mcp"]!!.jsonObject["servers"]!!.jsonObject["wordperch"]!!.jsonObject["url"]!!.jsonPrimitive.content)
        assertTrue(settings.values.none { "Mara" in it }, "the book reaches the tools on standard input, never a setting")

        // The staged file is in OpenCode's /work; nothing else was copied anywhere.
        val containers = openCode.engine.calls.filter { it.method == "PUT" }.map { it.path.split('/')[3] }
        assertEquals(1, containers.size)
        assertEquals(mapOf("shelf-notes.txt" to "Shelf note (reader-a)"),
            openCode.engine.staged.getValue(containers.single()).mapValues { it.value.decodeToString() })
        settle()
        assertEquals(0, openCode.alive, "the tools, the relay and OpenCode are all removed")
    }

    @Test fun aProposalComesBackForTheReaderAndChangesNothing() {
        val outcome = run(OpenCodeStandIn.Agent.PROPOSE)
        assertEquals("[wordperch_propose_note:completed]", outcome.calls.toString())
        assertEquals("Mara trusts Jory.", outcome.proposals.single()["text"]!!.jsonPrimitive.content)
        assertEquals(listOf("Mara trusts Jory. (reader-a)"),
            openCode.bundles.single()["notes"]!!.jsonArray.map { it.jsonObject["text"]!!.jsonPrimitive.content })
    }

    @Test fun aToolOutsideTheAllowlistOrAnUnannouncedCallStopsTheTask() {
        for (agent in listOf(OpenCodeStandIn.Agent.SHELL, OpenCodeStandIn.Agent.UNANNOUNCED)) {
            val failure = assertFailsWith<OpenCodeFailure>("$agent") { run(agent) }
            assertEquals(OpenCodeProblem.TOOL, failure.problem, "$agent")
            assertEquals("OpenCode used a tool outside the allowlist", failure.detail, "$agent")
        }
        assertTrue(bench.router.sent.isEmpty(), "nothing reached OpenRouter")
        settle()
        assertEquals(0, openCode.alive)
    }

    @Test fun aDenyAllTaskHasNoToolsAndStopsAtEvenTheAllowedNames() {
        val failure = assertFailsWith<OpenCodeFailure> { run(OpenCodeStandIn.Agent.PASSAGE_TOOL, allowlist = null) }
        assertEquals(OpenCodeProblem.TOOL, failure.problem)
        assertEquals("OpenCode used a tool", failure.detail)
        assertTrue(openCode.bundles.isEmpty(), "no tools container started")
        assertEquals(2, openCode.created.size)
        val config = Json.parseToJsonElement(env(openCode.created.last()).getValue("OPENCODE_CONFIG_CONTENT")).jsonObject
        assertTrue(config["mcp"] == null)
        assertTrue(openCode.engine.calls.none { it.method == "PUT" }, "nothing is staged")
    }

    /** Cross-reader: each task gets its own tools, holding only its reader's book, at its own path, gone afterwards. */
    @Test fun eachReadersTaskHasItsOwnToolsAndNothingOfAnotherReader() {
        run(OpenCodeStandIn.Agent.PASSAGE_TOOL, allowlist("reader-a"))
        settle()
        assertEquals(0, openCode.alive, "reader A's tools are gone before reader B starts")
        run(OpenCodeStandIn.Agent.PASSAGE_TOOL, allowlist("reader-b"))
        val (a, b) = openCode.bundles.toList()
        assertNotEquals(a["token"], b["token"])
        assertTrue("reader-a" !in b.toString() && "reader-b" !in a.toString())
        val staged = openCode.engine.staged.values.map { files -> files.values.single().decodeToString() }
        assertEquals(listOf("Shelf note (reader-a)", "Shelf note (reader-b)"), staged.sorted())
    }
}
