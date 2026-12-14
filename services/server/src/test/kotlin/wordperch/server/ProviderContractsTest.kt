package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import wordperch.intelligence.Qualification
import wordperch.intelligence.claude.ClaudeBinaries
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.testing.provider.FakeProvider
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.ClaudeVolumes
import wordperch.server.providers.ReaderProviders
import wordperch.study.providers.Provider
import wordperch.study.providers.SignInSurface

/**
 * Every built-in provider runs the provider contract (#96). Claude runs against a stand-in binary in the stand-in
 * engine, so each check still goes through the real sandbox arguments. No real account or lab profile is used.
 */
class ClaudeProviderContractTest : ProviderContract() {
    override fun subject(): Subject = ClaudeSubject()

    private class ClaudeSubject : Subject {
        private val root = Files.createTempDirectory("claude-contract-")
        private val stall = AtomicBoolean()
        private val unground = AtomicBoolean()
        private val tasks = java.util.concurrent.atomic.AtomicInteger()
        private val markers = java.util.concurrent.ConcurrentHashMap.newKeySet<Path>()
        private val binary = root.resolve("claude").also {
            Files.writeString(it, "#!/bin/sh\nexit 0\n")
            Files.setPosixFilePermissions(it, PosixFilePermissions.fromString("rwxr-xr-x"))
        }
        private val digest = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(binary)).joinToString("") { "%02x".format(it) }

        private val launcher: FakeClaude = { command, env, work ->
            val marker = Path.of(env.getValue("CLAUDE_CONFIG_DIR"), "signed-in")
            val out = Files.createTempFile(root, "out", "")
            when {
                "status" in command -> Files.writeString(out, """{"loggedIn":${Files.exists(marker)},"authMethod":"claude.ai","apiProvider":"firstParty"}""")
                "logout" in command -> Files.deleteIfExists(marker)
                "login" in command -> markers.add(marker)
                else -> Files.writeString(out, listOf(
                    """{"type":"system","subtype":"init","cwd":"/work","session_id":"s","tools":["StructuredOutput"],"mcp_servers":[],""" +
                        """"model":"claude-haiku-5-5","permissionMode":"dontAsk","slash_commands":[],"skills":[],"apiKeySource":"none",""" +
                        """"claude_code_version":"9.9.9","plugins":[],"additional_directories":[]}""",
                    """{"type":"result","subtype":"success","is_error":false,"session_id":"s","permission_denials":[],""" +
                        """"structured_output":{"meaning":"Mara left the iron key with Jory beside the river.","evidence":"${
                            if (unground.getAndSet(false)) "a key nobody found" else "left the old iron key with Jory"}"}}""",
                ).joinToString("\n")).also { tasks.incrementAndGet() }
            }
            when {
                "login" in command -> ProcessBuilder("sh", "-c",
                    "echo https://claude.ai/oauth/authorize?state=x; read code; [ \"\$code\" = good-code-123 ] && echo ok > \"$1\"", "fake",
                    marker.toString()).directory(work.toFile()).start()
                "status" !in command && "logout" !in command && stall.getAndSet(false) ->
                    ProcessBuilder("sh", "-c", "cat >/dev/null; exec sleep 60").directory(work.toFile()).start()
                else -> ProcessBuilder("sh", "-c", "cat >/dev/null; cat \"$1\"", "fake", out.toString()).directory(work.toFile()).start()
            }
        }

        private val engine = ClaudeFakeEngine(root) { launcher }
        override val provider = ClaudeProvider(ClaudeVolumes(ClaudeBinaries(binary, published = mapOf("9.9.9" to digest)),
            engine.containers(digest)))
        override val passage = Qualification.fixtureText
        override val goodCode = "good-code-123"
        override val refusedCode = "wrong-code-456"
        override fun stallNextRun() = stall.set(true)
        override val sent get() = tasks.get()
        override fun ungroundNextAnswer() = unground.set(true)
        // Signing out everywhere at claude.ai leaves the program logged out.
        override fun revoke(reader: String) { markers.forEach(Files::deleteIfExists) }
        override val waived = mapOf(
            Steer.LIMITED to "Claude Code picks its model inside the program, which reports no output limit before a task starts",
            Steer.INTERRUPTED to "the stand-in program can't cut a task short in the middle; a stalled one is cancelled instead",
        )
        override fun close() { root.toFile().deleteRecursively() }
    }
}

/** Core's policy around any per-reader provider, shown with the fake provider on Claude's qualified path. */
class ReaderProvidersTest {
    private var clock = 1_000L
    private val fake = FakeProvider()
    private val readers = ReaderProviders(fake, Provider.CLAUDE) { clock }

    private fun failure(action: suspend () -> Unit) = assertFailsWith<ReaderFailure> { runBlocking { action() } }.reason
    private fun request(reader: String, task: String = "explain") = TaskRequest(reader, task, listOf(FakeProvider.PASSAGE))

    private fun signIn(reader: String) = runBlocking {
        val pending = readers.begin(reader, SignInSurface.PHONE)
        readers.complete(reader, SignInSurface.PHONE, pending.id, FakeProvider.GOOD_CODE)
    }

    @AfterTest fun nothingRanForAnotherReader() { assertTrue(fake.ran.all { it == "reader-a" }) }

    @Test fun failuresAreNamedForTheProviderAndCarryNoText() {
        assertEquals("fake_signed_out", failure { readers.run("reader-a", request("reader-a")) })
        val pending = runBlocking { readers.begin("reader-a", SignInSurface.WEB) }
        assertEquals("fake_sign_in_code_format", failure { readers.complete("reader-a", SignInSurface.WEB, pending.id, "x") })
        assertEquals("fake_sign_in_failed", failure { readers.complete("reader-a", SignInSurface.WEB, pending.id, FakeProvider.REFUSED_CODE) })
        assertEquals("fake_sign_in_invalid", failure { readers.complete("reader-a", SignInSurface.WEB, pending.id, FakeProvider.GOOD_CODE) })
        assertEquals("fake_sign_in_on_tv", failure { readers.begin("reader-a", SignInSurface.TV) })
    }

    @Test fun anUndeclaredTaskOrModalityIsAConflictBeforeTheProviderRuns() {
        assertEquals(AccountStatus.CONNECTED, signIn("reader-a"))
        assertEquals("intelligence_conflict", failure { readers.run("reader-a", request("reader-a", "quiz")) })
        assertEquals("intelligence_conflict", failure { readers.run("reader-a", request("reader-a", "summon")) })
        // A provider that declares Explain only for images can't take a text request.
        // Its one model runs that one task: a declared model may not claim a task the provider doesn't declare (#202).
        val images = FakeProvider(FakeProvider.DECLARATION.copy(tasks = listOf(TaskCapability("explain", input = listOf(Modality.IMAGE))),
            models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo(FakeProvider.MODEL, "Fake one")))))
        val imageReaders = ReaderProviders(images, Provider.CLAUDE) { clock }
        assertEquals("intelligence_conflict", failure { imageReaders.run("reader-a", request("reader-a")) })
        assertTrue(images.ran.isEmpty())
        // Only a path core has qualified for server-held connections can run at all. ChatGPT has none on the server.
        val unqualified = ReaderProviders(FakeProvider(), Provider.CHATGPT) { clock }
        assertEquals("intelligence_conflict", failure { unqualified.run("reader-a", request("reader-a")) })
        assertFailsWith<IllegalArgumentException> { ReaderProviders(FakeProvider(FakeProvider.DECLARATION.copy(account = AccountModel.NONE,
            disclosure = FakeProvider.DECLARATION.disclosure.copy(signIn = null))), Provider.CLAUDE) }
    }

    @Test fun oneTaskPerReaderAndOnlyThatReaderCancelsIt() = runBlocking {
        signIn("reader-a")
        fake.stallNextRun()
        val first = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request("reader-a")) } }
        delay(300)
        assertEquals("fake_busy", failure { readers.run("reader-a", request("reader-a")) })
        readers.cancel("reader-b")
        delay(100)
        assertTrue(first.isActive)
        readers.cancel("reader-a")
        assertEquals("fake_cancelled", (first.await().exceptionOrNull() as ReaderFailure).reason)
        // The provider is free again for the same reader.
        readers.run("reader-a", request("reader-a"))
        Unit
    }

    @Test fun aRequestMustBeForTheReaderAsking() {
        signIn("reader-a")
        assertFailsWith<IllegalArgumentException> { runBlocking { readers.run("reader-b", request("reader-a")) } }
        assertFailsWith<IllegalArgumentException> { runBlocking { readers.status("../reader-a") } }
    }
}
