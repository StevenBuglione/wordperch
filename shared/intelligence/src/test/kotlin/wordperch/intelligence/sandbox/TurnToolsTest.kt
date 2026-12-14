package wordperch.intelligence.sandbox

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.claude.ClaudeFailure
import wordperch.intelligence.claude.ClaudeModel
import wordperch.intelligence.claude.ClaudeProblem
import wordperch.intelligence.claude.ClaudeProcess
import wordperch.intelligence.claude.ClaudeTurnGuard
import wordperch.intelligence.codex.CodexFailure
import wordperch.intelligence.codex.CodexProblem
import wordperch.intelligence.codex.CodexProcess
import wordperch.intelligence.codex.CodexStream

/**
 * A chat turn's tools (#215) in each harness: WordPerch's turn server is the only MCP server, its turn tools the only
 * tools, the token only the turn's, and a call to anything else stops the turn. OpenCode's turn is in the server's
 * `OpenCodeAllowlistTest`, against its stand-in.
 */
class TurnToolsTest {
    private val token = "wpt_" + "Q".repeat(43)
    private val tools = TurnTools("http://10.89.0.9:8090/mcp", token, "10.89.0.9")

    @Test fun turnToolsAreOnlyAnInternalAddressAndATurnToken() {
        assertFailsWith<IllegalArgumentException> { TurnTools("http://10.89.0.9:8090/mcp", "wpa_" + "Q".repeat(43), "10.89.0.9") }
        assertFailsWith<IllegalArgumentException> { TurnTools("http://books.example:8090/mcp", token, "books.example") }
        assertFailsWith<IllegalArgumentException> { TurnTools("http://10.89.0.9:8090/mcp/other", token, "10.89.0.9") }
        assertFailsWith<IllegalArgumentException> { TurnTools("http://10.89.0.8:8090/mcp", token, "10.89.0.9") }
        assertFalse(token in tools.toString())
    }

    @Test fun theBridgeRunsAloneWithNoVolumeOnTheProvidersInternalNetwork() {
        val runtime = AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", true), EngineApi(FakeEngine(EngineKind.PODMAN)), null),
            ByteArray(32) { 7 })
        val run = TurnBridge.run(runtime, "sha256:" + "e".repeat(64), "claude", "http://10.89.0.3:3128")
        assertEquals(listOf("-bridge", "-listen", ":8090"), run.command)
        assertEquals(listOf(TurnBridge.BINARY), run.entrypoint)
        assertNull(run.volume)
        assertTrue(run.environment.isEmpty(), "no token or book in its settings")
        val network = run.network as SandboxNetwork.Internal
        assertEquals("http://10.89.0.3:3128", network.proxy)
        assertTrue(network.direct.isEmpty())
    }

    @Test fun claudeGetsOnlyWordPerchsTurnServerAndItsTools() {
        val arguments = ClaudeProcess.turnArguments(ClaudeModel.SONNET, tools, "Answer from the reader's book.")
        fun after(flag: String) = arguments[arguments.indexOf(flag) + 1]
        assertEquals("", after("--tools"), "no built-in tools")
        assertTrue("--strict-mcp-config" in arguments)
        val servers = Json.parseToJsonElement(after("--mcp-config")).jsonObject["mcpServers"]!!.jsonObject
        assertEquals(setOf("wordperch"), servers.keys)
        val server = servers["wordperch"]!!.jsonObject
        assertEquals("http://10.89.0.9:8090/mcp", server["url"]!!.jsonPrimitive.content)
        assertEquals("Bearer $token", server["headers"]!!.jsonObject["Authorization"]!!.jsonPrimitive.content)
        assertEquals(TurnTools.NAMES.map { "mcp__wordperch__$it" }, after("--allowedTools").split(","))
        assertEquals("dontAsk", after("--permission-mode"))
        assertEquals("", after("--setting-sources"))
        // The token is in that header and nowhere else.
        assertEquals(1, arguments.count { token in it })
    }

    private val init = """{"type":"system","subtype":"init","session_id":"s1","claude_code_version":"2.1.337","model":"claude-sonnet-5-5",""" +
        """"tools":TOOLS,"slash_commands":[],"skills":[],"mcp_servers":SERVERS,"apiKeySource":"none","permissionMode":"dontAsk",""" +
        """"cwd":"/work","plugins":[]}"""
    private val turnTools = TurnTools.NAMES.joinToString(",", "[", "]") { "\"mcp__wordperch__$it\"" }
    private val wordperch = """[{"name":"wordperch","status":"connected"}]"""

    private fun use(name: String) = """{"type":"assistant","session_id":"s1","message":{"model":"claude-sonnet-5-5","content":[""" +
        """{"type":"tool_use","id":"u1","name":"$name","input":{}}]}}"""
    private val result = """{"type":"user","session_id":"s1","message":{"content":[{"type":"tool_result","tool_use_id":"u1","content":"{}"}]}}"""
    private val done = """{"type":"result","session_id":"s1","subtype":"success","is_error":false,"result":"Mara counts stones.","permission_denials":[]}"""

    private fun guard() = ClaudeTurnGuard("2.1.337", ClaudeModel.SONNET, "/work")

    @Test fun claudesTurnMayCallOnlyTheTurnTools() {
        val ok = guard()
        listOf(init.replace("TOOLS", turnTools).replace("SERVERS", wordperch), use("mcp__wordperch__search_book"), result, done).forEach(ok::accept)
        assertEquals("Mara counts stones.", ok.answer!!.text)
        assertEquals(listOf("mcp__wordperch__search_book"), ok.answer!!.calls)

        // Any other tool, server or built-in, or another server connected, or a denial: the turn stops.
        for (name in listOf("Bash", "Read", "WebFetch", "mcp__other__search_book", "mcp__wordperch__get_passage")) {
            val g = guard()
            g.accept(init.replace("TOOLS", turnTools).replace("SERVERS", wordperch))
            assertEquals(ClaudeProblem.ISOLATION, assertFailsWith<ClaudeFailure>(name) { g.accept(use(name)) }.problem)
        }
        val extraTool = turnTools.replace("[", "[\"Bash\",")
        val extraServer = """[{"name":"wordperch","status":"connected"},{"name":"other","status":"connected"}]"""
        for (start in listOf(init.replace("TOOLS", extraTool).replace("SERVERS", wordperch), init.replace("TOOLS", turnTools).replace("SERVERS", extraServer),
                init.replace("TOOLS", turnTools).replace("SERVERS", """[{"name":"wordperch","status":"failed"}]"""))) {
            assertEquals(ClaudeProblem.ISOLATION, assertFailsWith<ClaudeFailure> { guard().accept(start) }.problem)
        }
        val denied = guard()
        denied.accept(init.replace("TOOLS", turnTools).replace("SERVERS", wordperch))
        assertEquals(ClaudeProblem.ISOLATION, assertFailsWith<ClaudeFailure> {
            denied.accept(done.replace("\"permission_denials\":[]", "\"permission_denials\":[{\"tool_name\":\"Bash\"}]"))
        }.problem)
    }

    @Test fun codexGetsOnlyWordPerchsTurnServerWithTheTokenInItsEnvironment() {
        val arguments = CodexProcess.turnArguments("gpt-5.5", tools)
        val settings = arguments.zipWithNext().filter { it.first == "-c" }.map { it.second }
        assertTrue("features.shell_tool=false" in settings && "web_search=\"disabled\"" in settings)
        val mcp = settings.filter { it.startsWith("mcp_servers.") }
        assertTrue(mcp.all { it.startsWith("mcp_servers.wordperch.") }, "one server")
        assertTrue("mcp_servers.wordperch.url=\"http://10.89.0.9:8090/mcp\"" in mcp)
        assertTrue("mcp_servers.wordperch.enabled_tools=[${TurnTools.NAMES.joinToString(",") { "\"$it\"" }}]" in mcp)
        assertEquals("read-only", arguments[arguments.indexOf("--sandbox") + 1])
        assertTrue(arguments.none { token in it }, "the token is never on the command line")
        assertEquals(token, CodexProcess.turnEnvironment(tools)[CodexProcess.TURN_TOKEN])
    }

    private fun item(kind: String, extra: String = "") = """{"type":"item.started","item":{"id":"i1","type":"$kind"$extra}}"""
    private val codexDone = listOf("""{"type":"item.completed","item":{"id":"i2","type":"agent_message","text":"Mara counts stones."}}""",
        """{"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":5}}""")

    @Test fun codexsTurnMayCallOnlyTheTurnTools() {
        val turn = CodexStream.turn((listOf("""{"type":"thread.started","thread_id":"t1"}""",
            item("mcp_tool_call", ""","server":"wordperch","tool":"xray"""")) + codexDone).joinToString("\n"))
        assertEquals("Mara counts stones.", turn.text)
        assertEquals(listOf("xray"), turn.calls)
        for (bad in listOf(item("mcp_tool_call", ""","server":"other","tool":"xray""""),
                item("mcp_tool_call", ""","server":"wordperch","tool":"get_passage""""),
                item("command_execution"), item("file_change"), item("web_search"))) {
            val failure = assertFailsWith<CodexFailure>(bad) { CodexStream.turn((listOf(bad) + codexDone).joinToString("\n")) }
            assertEquals(CodexProblem.TOOL, failure.problem, bad)
        }
    }
}
