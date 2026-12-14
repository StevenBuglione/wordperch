package wordperch.intelligence.claude

import java.util.Base64
import java.util.concurrent.TimeUnit
import kotlin.test.*

/** The read-only sign-in's write-back checks (#175), on synthetic sign-ins only. */
class ClaudeCredentialsTest {
    private val good = """{"claudeAiOauth":{"accessToken":"a-1","refreshToken":"r-1","expiresAt":4102444800000,""" +
        """"scopes":["user:inference","user:profile"],"subscriptionType":"pro","rateLimitTier":null}}"""

    @Test fun onlyClaudesOwnSignInShapeIsAccepted() {
        assertTrue(ClaudeCredentials.expected(good))
        assertTrue(ClaudeCredentials.expected("""{"claudeAiOauth":{"accessToken":"a","refreshToken":"r","expiresAt":1}}"""))
        for (refused in listOf(
            "", "not json", "[]", """{"unexpected":true}""",
            // Something besides the sign-in, at either level.
            """{"claudeAiOauth":{"accessToken":"a","refreshToken":"r","expiresAt":1},"mcpServers":{}}""",
            """{"claudeAiOauth":{"accessToken":"a","refreshToken":"r","expiresAt":1,"apiKeyHelper":"sh"}}""",
            // A missing, empty or wrongly typed part.
            """{"claudeAiOauth":{"accessToken":"a","expiresAt":1}}""",
            """{"claudeAiOauth":{"accessToken":"","refreshToken":"r","expiresAt":1}}""",
            """{"claudeAiOauth":{"accessToken":"a","refreshToken":"r","expiresAt":"1"}}""",
            """{"claudeAiOauth":{"accessToken":"a","refreshToken":{"x":1},"expiresAt":1}}""",
            """{"claudeAiOauth":{"accessToken":"a","refreshToken":"r","expiresAt":1,"scopes":["../x"]}}""",
            """{"claudeAiOauth":{"accessToken":"a\u0000","refreshToken":"r","expiresAt":1}}""",
            "{\"claudeAiOauth\":{\"accessToken\":\"" + "a".repeat(ClaudeCredentials.LIMIT) + "\",\"refreshToken\":\"r\",\"expiresAt\":1}}",
        )) assertFalse(ClaudeCredentials.expected(refused), refused.take(80))
    }

    private fun report(credentials: String = good, from: String = "a".repeat(64), account: String = "reader", copy: String = account) =
        CredentialsReport(from, credentials, account, copy)

    @Test fun aReportIsRefusedUnlessItIsTheSameAccountsSignInInTheExpectedShape() {
        assertNull(report().problem())
        assertEquals("The refreshed sign-in belongs to another account", report(copy = "someone-else").problem())
        assertEquals("The refreshed sign-in belongs to another account", report(account = "", copy = "").problem())
        assertEquals("The refreshed sign-in is not in the expected shape", report("""{"unexpected":true}""").problem())
        assertEquals("The run started without a sign-in", report(from = "").problem())
        // Nothing in a report is ever printed.
        assertFalse("r-1" in report().toString() || "reader" in report().toString())
    }

    @Test fun theLaunchersReportIsTakenOutOfClaudesOutput() {
        val nonce = "0123456789abcdef0123456789abcdef"
        val line = """{"from":"${"b".repeat(64)}","credentials":${kotlinx.serialization.json.JsonPrimitive(good)},"account":"reader","copyAccount":"reader"}"""
        val frame = "wordperch-result $nonce " + Base64.getEncoder().encodeToString(line.encodeToByteArray())
        // A line marked with another nonce is Claude's own output and passes through untouched.
        val forged = "wordperch-result ${"f".repeat(32)} " + Base64.getEncoder().encodeToString(line.encodeToByteArray())
        val inner = ProcessBuilder("sh", "-c", "printf 'warning one\\n%s\\n%s\\n' \"$1\" \"$2\" >&2; exit 4", "claude", frame, forged).start()
        var settled: CredentialsReport? = null
        var called = false
        val process = ReportingProcess(inner, nonce) { settled = it; called = true }
        val errors = process.errorStream.readAllBytes().decodeToString()
        assertTrue(process.waitFor(10, TimeUnit.SECONDS))
        assertEquals(4, process.exitValue())
        assertTrue(called)
        assertEquals("warning one\n$forged\n", errors)
        assertEquals("b".repeat(64), settled!!.from)
        assertNull(settled!!.problem())
    }

    @Test fun withoutAReportNothingIsWrittenBack() {
        val inner = ProcessBuilder("sh", "-c", "echo said >&2").start()
        var settled: CredentialsReport? = CredentialsReport("x", "", "", "")
        val process = ReportingProcess(inner, "0123456789abcdef0123456789abcdef") { settled = it }
        assertEquals("said\n", process.errorStream.readAllBytes().decodeToString())
        assertEquals(0, process.waitFor())
        assertNull(settled)
    }
}
