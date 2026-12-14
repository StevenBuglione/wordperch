package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlin.test.*
import wordperch.intelligence.Qualification
import wordperch.intelligence.claude.*
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ClaudeHosting
import wordperch.server.providers.ClaudeReaders
import wordperch.server.providers.HostClaudeProfiles
import wordperch.study.providers.SignInSurface

/** Server-held Claude connections, one per reader (#69). A stand-in binary keeps its state in each profile. */
class ClaudeReadersTest {
    private val root = Files.createTempDirectory("claude-readers-")
    private val binary = root.resolve("claude").also {
        Files.writeString(it, "#!/bin/sh\nexit 0\n")
        Files.setPosixFilePermissions(it, PosixFilePermissions.fromString("rwxr-xr-x"))
    }
    private val digest = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(binary)).joinToString("") { "%02x".format(it) }
    private var clock = 1_000L
    private var logoutWorks = true
    /** Which profile each launch used, by action. */
    private val launches = mutableListOf<Pair<String, String>>()
    /** The working folder a container's Claude would report, instead of the host folder. */
    private var reportedCwd: String? = null

    private val launcher: ClaudeLauncher = { command, env, work ->
        val profile = env.getValue("CLAUDE_CONFIG_DIR")
        val marker = Path.of(profile, "signed-in")
        val action = when { "status" in command -> "status"; "login" in command -> "login"; "logout" in command -> "logout"; else -> "explain" }
        launches += action to profile
        val out = Files.createTempFile(root, "out", "")
        when (action) {
            "status" -> Files.writeString(out, """{"loggedIn":${Files.exists(marker)},"authMethod":"claude.ai","apiProvider":"firstParty"}""")
            "logout" -> if (logoutWorks) Files.deleteIfExists(marker)
            "explain" -> Files.writeString(out, listOf(
                """{"type":"system","subtype":"init","cwd":"${reportedCwd ?: work.toRealPath()}","session_id":"s","tools":["StructuredOutput"],"mcp_servers":[],""" +
                    """"model":"claude-haiku-5-5","permissionMode":"dontAsk","slash_commands":[],"skills":[],"apiKeySource":"none",""" +
                    """"claude_code_version":"9.9.9","plugins":[],"additional_directories":[]}""",
                """{"type":"result","subtype":"success","is_error":false,"session_id":"s","permission_denials":[],""" +
                    """"structured_output":{"meaning":"Mara left the iron key with Jory beside the river.","evidence":"left the old iron key with Jory"}}""",
            ).joinToString("\n"))
        }
        if (action == "login") ProcessBuilder("sh", "-c",
            "echo https://claude.ai/oauth/authorize?state=x; read code; [ \"\$code\" = good-code-123 ] && echo ok > \"$1\"", "fake",
            marker.toString()).directory(work.toFile()).start()
        else ProcessBuilder("sh", "-c", "cat >/dev/null; cat \"$1\"", "fake", out.toString()).directory(work.toFile()).start()
    }

    private val readers = ClaudeReaders(HostClaudeProfiles(root.resolve("state/claude"),
        ClaudeBinaries(binary, published = mapOf("9.9.9" to digest)), launcher), { clock })

    @AfterTest fun clean() { root.toFile().deleteRecursively() }

    private fun signIn(reader: String, surface: SignInSurface = SignInSurface.PHONE): ClaudeAccount {
        val pending = readers.begin(reader, surface)
        assertEquals("claude.ai", pending.domain)
        assertTrue(pending.authorizeUrl.startsWith("https://claude.ai/oauth/authorize?"))
        return readers.complete(reader, surface, pending.id, "good-code-123")
    }

    private fun failure(action: () -> Unit) = assertFailsWith<ReaderFailure> { action() }.reason
    private fun profiles(action: String) = launches.filter { it.first == action }.map { it.second }.toSet()

    @Test fun eachReadersRequestRunsOnlyInTheirOwnProfile() {
        assertEquals(ClaudeAccount.PLAN, signIn("reader-a"))
        assertEquals(ClaudeAccount.SIGNED_OUT, readers.status("reader-b"))
        launches.clear()
        readers.explain("reader-a", Qualification.fixtureText)
        val alice = profiles("explain").single()
        // Reader B has no connection of their own, so nothing runs, and never in reader A's profile.
        launches.clear()
        assertEquals("claude_signed_out", failure { readers.explain("reader-b", Qualification.fixtureText) })
        assertTrue(launches.isEmpty())
        assertEquals(ClaudeAccount.PLAN, signIn("reader-b", SignInSurface.WEB))
        launches.clear()
        readers.explain("reader-b", Qualification.fixtureText)
        val bob = profiles("explain").single()
        assertNotEquals(alice, bob)
        assertTrue(launches.all { it.second == bob })
        // Profiles are private, separate and named without the reader identifier.
        for (path in listOf(alice, bob)) {
            assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(Path.of(path))))
            assertFalse("reader" in Path.of(path).fileName.toString())
        }
        assertEquals("rwx------", PosixFilePermissions.toString(Files.getPosixFilePermissions(root.resolve("state/claude"))))
    }

    @Test fun anotherReaderCannotFinishOrCancelYourSignIn() {
        val pending = readers.begin("reader-a", SignInSurface.PHONE)
        assertEquals("claude_sign_in_invalid", failure { readers.complete("reader-b", SignInSurface.PHONE, pending.id, "good-code-123") })
        readers.cancelSignIn("reader-b", pending.id)
        assertEquals(ClaudeAccount.PLAN, readers.complete("reader-a", SignInSurface.PHONE, pending.id, "good-code-123"))
        assertEquals("claude_sign_in_invalid", failure { readers.complete("reader-a", SignInSurface.PHONE, pending.id, "good-code-123") })
        assertEquals(ClaudeAccount.SIGNED_OUT, readers.status("reader-b"))
        // A wrong code leaves the reader signed out, with no retry on the same flow.
        val second = readers.begin("reader-b", SignInSurface.TABLET)
        assertEquals(ClaudeAccount.SIGNED_OUT, readers.complete("reader-b", SignInSurface.TABLET, second.id, "wrong-code-456"))
        // An expired flow is gone.
        val late = readers.begin("reader-b", SignInSurface.DESKTOP)
        clock += ClaudeReaders.SIGN_IN_SECONDS
        assertEquals("claude_sign_in_invalid", failure { readers.complete("reader-b", SignInSurface.DESKTOP, late.id, "good-code-123") })
    }

    @Test fun theTvOnlyShowsAQrReferenceThatTheSameReadersPhoneRedeemsOnce() {
        assertEquals("claude_sign_in_on_tv", failure { readers.begin("reader-a", SignInSurface.TV) })
        val qr = readers.handoff("reader-a", SignInSurface.TV)
        assertEquals("claude_sign_in_on_tv", failure { readers.redeem("reader-a", SignInSurface.TV, qr.reference) })
        assertEquals("claude_handoff_other_reader", failure { readers.redeem("reader-b", SignInSurface.PHONE, qr.reference) })
        // The reference was spent by the refused attempt. A new one works for the same reader's phone, once.
        val fresh = readers.handoff("reader-a", SignInSurface.TV)
        val pending = readers.redeem("reader-a", SignInSurface.PHONE, fresh.reference)
        assertEquals("claude_handoff_invalid", failure { readers.redeem("reader-a", SignInSurface.PHONE, fresh.reference) })
        assertEquals("claude_sign_in_on_tv", failure { readers.complete("reader-a", SignInSurface.TV, pending.id, "good-code-123") })
        assertEquals(ClaudeAccount.PLAN, readers.complete("reader-a", SignInSurface.PHONE, pending.id, "good-code-123"))
        // The TV then uses the connection like any other device of the same reader.
        assertEquals(ClaudeAccount.PLAN, readers.status("reader-a"))
        val expired = readers.handoff("reader-a", SignInSurface.TV)
        clock += ClaudeReaders.HANDOFF_SECONDS
        assertEquals("claude_handoff_invalid", failure { readers.redeem("reader-a", SignInSurface.PHONE, expired.reference) })
        assertEquals("claude_handoff_invalid", failure { readers.redeem("reader-a", SignInSurface.PHONE, "made-up-reference") })
        assertFalse(qr.reference in qr.toString())
    }

    @Test fun disconnectSignsOutAndRemovesOnlyThatReadersProfile() {
        signIn("reader-a")
        signIn("reader-b")
        readers.explain("reader-a", Qualification.fixtureText)
        val alice = profiles("explain").single()
        launches.clear()
        assertTrue(readers.disconnect("reader-a"))
        assertEquals(setOf(alice), profiles("logout"))
        assertFalse(Files.exists(Path.of(alice)))
        assertEquals("claude_signed_out", failure { readers.explain("reader-a", Qualification.fixtureText) })
        assertEquals(ClaudeAccount.PLAN, readers.status("reader-b"))
        // An unconfirmed sign-out keeps the profile so the reader can finish at claude.ai.
        logoutWorks = false
        assertFalse(readers.disconnect("reader-b"))
        assertEquals(ClaudeAccount.PLAN, readers.status("reader-b"))
        assertTrue(readers.disconnect("reader-c"))
    }

    @Test fun aModifiedOrMissingBinaryRunsNothing() {
        val wrapped = ClaudeReaders(HostClaudeProfiles(root.resolve("other"),
            ClaudeBinaries(binary, published = mapOf("9.9.9" to "0".repeat(64))), launcher), { clock })
        assertEquals("claude_unavailable", failure { wrapped.begin("reader-a", SignInSurface.PHONE) })
        assertEquals("claude_unavailable", failure { ClaudeReaders(HostClaudeProfiles(root.resolve("none"), ClaudeBinaries(null))).begin("reader-a", SignInSurface.WEB) })
        assertTrue(launches.isEmpty())
        assertFails { readers.status("../reader-b") }
    }

    /** The seam #154 fills: one volume per reader and Claude's own folder inside a container, with no host binary. */
    @Test fun aContainerHostServesEachReaderFromTheirOwnVolumeOnly() {
        val volumes = root.resolve("volumes")
        val started = mutableListOf<Pair<String, List<String>>>()
        fun volume(reader: String) = volumes.resolve("claude-$reader")
        val containers = object : ClaudeHosting {
            override fun has(reader: String) = Files.isDirectory(volume(reader))
            override fun runtime(reader: String) = object : ClaudeRuntime {
                override val version = "9.9.9"
                override fun start(arguments: List<String>): ClaudeRun {
                    started += reader to arguments
                    Files.createDirectories(volume(reader))
                    val work = Files.createTempDirectory(root, "container-work")
                    return ClaudeRun(launcher(arguments, mapOf("CLAUDE_CONFIG_DIR" to volume(reader).toString()), work), "/work") {
                        work.toFile().deleteRecursively()
                    }
                }
            }
            override fun remove(reader: String) { volume(reader).toFile().deleteRecursively() }
        }
        val hosted = ClaudeReaders(containers, { clock })
        reportedCwd = "/work"
        val pending = hosted.begin("reader-a", SignInSurface.PHONE)
        assertEquals(ClaudeAccount.PLAN, hosted.complete("reader-a", SignInSurface.PHONE, pending.id, "good-code-123"))
        assertEquals("left the old iron key with Jory", hosted.explain("reader-a", Qualification.fixtureText).evidence)
        assertEquals(ClaudeAccount.SIGNED_OUT, hosted.status("reader-b"))
        assertEquals("claude_signed_out", failure { hosted.explain("reader-b", Qualification.fixtureText) })
        // Claude's own arguments only: the runtime, not the caller, decides which program runs.
        assertTrue(started.all { (_, arguments) -> arguments.none { it.endsWith("claude") } })
        assertEquals(setOf(volume("reader-a").toString()), profiles("explain"))
        assertTrue(hosted.disconnect("reader-a"))
        assertFalse(Files.exists(volume("reader-a")))
        // A container that reports a different folder than its runtime promised is refused.
        assertEquals(ClaudeAccount.PLAN, hosted.complete("reader-c", SignInSurface.PHONE, hosted.begin("reader-c", SignInSurface.PHONE).id, "good-code-123"))
        reportedCwd = "/elsewhere"
        assertEquals("claude_failed", failure { hosted.explain("reader-c", Qualification.fixtureText) })
    }
}
