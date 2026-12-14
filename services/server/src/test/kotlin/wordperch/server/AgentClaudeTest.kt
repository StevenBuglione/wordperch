package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.server.testing.testApplication
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.UUID
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.test.*
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.intelligence.Qualification
import wordperch.intelligence.claude.ClaudeImage
import wordperch.intelligence.claude.ClaudeInstall
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineSocket
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.HarnessPlan
import wordperch.intelligence.sandbox.HarnessState
import wordperch.intelligence.sandbox.HarnessStatus
import wordperch.intelligence.sandbox.Harness
import wordperch.intelligence.sandbox.ImageFacts
import wordperch.intelligence.sandbox.ImageLayout
import wordperch.intelligence.sandbox.ImageRecipe
import wordperch.intelligence.sandbox.LocalProgram
import wordperch.intelligence.sandbox.MemoryImageLedger
import wordperch.intelligence.sandbox.PrepareImage
import wordperch.intelligence.sandbox.RecipeImages
import wordperch.intelligence.sandbox.RuntimeReport
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.TarEntry
import wordperch.intelligence.sandbox.UpdateRecord
import wordperch.intelligence.sandbox.buildEgressImage
import wordperch.intelligence.sandbox.EgressState
import wordperch.server.admin.AgentRuntimeProbe
import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.AgentClaude
import wordperch.server.providers.AgentEgress
import wordperch.server.providers.AgentImages
import wordperch.server.providers.AgentRuns
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.ClaudeReaders
import wordperch.server.providers.EgressPlans
import wordperch.server.providers.claudeQualification
import wordperch.server.vault.CredentialVault
import wordperch.study.providers.SignInSurface

/**
 * Readers' Claude on the server's agent runtime (#175): only from the image verified just before use, only behind
 * Claude's egress proxy, refused with the reason when either is missing, and the same tasks with the same results
 * on the in-memory engine and on live rootless engines. Synthetic text and a stand-in program; no account.
 */
class AgentClaudeTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val root = Files.createTempDirectory("agent-claude-")
    private val digest = "e".repeat(64)
    private var verified: () -> ImageFacts = { ImageFacts(engine.image, "claude", "9.9.9", "r1", digest) }
    private var proxy: () -> String = { ClaudeFakeEngine.PROXY }
    // Room for every run of the longest scenario.
    private val runs = AgentRuns(keep = 200)

    /** The tests' stand-in, speaking the same protocol as `tools/dev/opencode/claudestub`. */
    private val launcher: FakeClaude = { command, env, work ->
        val marker = Path.of(env.getValue("CLAUDE_CONFIG_DIR"), "signed-in")
        val script = when {
            command.drop(1) == listOf("--version") -> "echo '9.9.9 (stand-in)'"
            "status" in command -> "[ -e \"\$1\" ] && s=true || s=false; echo \"{\\\"loggedIn\\\":\$s,\\\"authMethod\\\":\\\"claude.ai\\\",\\\"apiProvider\\\":\\\"firstParty\\\"}\""
            "logout" in command -> "d=\$(dirname \"\$1\"); rm -f \"\$1\" \"\$d/.credentials.json\" \"\$d/.claude.json\""
            "login" in command -> "$CRED\necho 'Opening https://claude.ai/oauth/authorize?state=standin'; read code; " +
                "[ \"\$code\" = good-code-123 ] || { echo 'Invalid code' >&2; exit 1; }; echo ok > \"\$1\"; d=\$(dirname \"\$1\"); " +
                "cred 1 > \"\$d/.credentials.json\"; printf '{\"oauthAccount\":{\"accountUuid\":\"standin-reader\"}}' > \"\$d/.claude.json\""
            else -> listOf(
                "input=\$(cat); [ -e \"\$1\" ] || exit 1",
                "case \"\$input\" in *'[slow]'*) exec sleep 600;; esac",
                CRED,
                // The stand-in's sign-in requests, as in claudestub: it reads and writes only its own profile folder.
                "d=\$(dirname \"\$1\"); c=\"\$d/.credentials.json\"",
                "n=\$(sed -n 's/.*\"refreshToken\":\"standin-refresh-\\([0-9]*\\)\".*/\\1/p' \"\$c\" 2>/dev/null); n=\${n:-0}",
                "case \"\$input\" in *'[expect-refresh-'*) w=\$(printf %s \"\$input\" | sed -n 's/.*\\[expect-refresh-\\([0-9]*\\)\\].*/\\1/p'); " +
                    "[ \"\$w\" = \"\$n\" ] || { echo 'stale sign-in' >&2; exit 1; };; esac",
                "case \"\$input\" in *'[pause]'*) sleep 3;; esac",
                "case \"\$input\" in *'[write-profile]'*) ( echo x > /profile/intruder ) 2>/dev/null && { echo 'wrote the volume' >&2; exit 1; };; esac",
                "case \"\$input\" in *'[refresh]'*) cred \$((n+1)) > \"\$c\";; *'[malformed]'*) printf '{\"unexpected\":true}' > \"\$c\";; " +
                    "*'[other-account]'*) printf '{\"oauthAccount\":{\"accountUuid\":\"someone-else\"}}' > \"\$d/.claude.json\"; cred \$((n+1)) > \"\$c\";; esac",
                "echo '{\"type\":\"system\",\"subtype\":\"init\",\"cwd\":\"/work\",\"session_id\":\"s\",\"tools\":[\"StructuredOutput\"],\"mcp_servers\":[]," +
                    "\"model\":\"claude-haiku-5-5\",\"permissionMode\":\"dontAsk\",\"slash_commands\":[],\"skills\":[],\"apiKeySource\":\"none\"," +
                    "\"claude_code_version\":\"9.9.9\",\"plugins\":[],\"additional_directories\":[]}'",
                "echo '{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"session_id\":\"s\",\"permission_denials\":[]," +
                    "\"structured_output\":{\"meaning\":\"Mara left the iron key with Jory beside the river.\",\"evidence\":\"left the old iron key with Jory\"}}'",
            ).joinToString("\n")
        }
        ProcessBuilder("sh", "-c", script, "stand-in", marker.toString()).directory(work.toFile()).start()
    }

    private val engine = ClaudeFakeEngine(root) { launcher }

    private val images = object : AgentImages {
        override val schedule = AgentImages.MANUAL
        override fun last() = emptyMap<String, UpdateRecord>()
        override fun request(program: String) = false
        override fun verified(program: String) = verified()
    }

    private val egress = object : AgentEgress {
        override fun url(provider: String) = proxy()
        override fun states() = emptyList<Pair<String, EgressState>>()
    }

    private fun hosting() = AgentClaude(engine.runtime(digest), images, egress, { engine.prepare }, runs)

    @AfterTest fun clean() { root.toFile().deleteRecursively() }

    private fun failure(action: () -> Unit) = assertFailsWith<ReaderFailure> { action() }.reason

    @Test fun theSameTasksGiveTheSameResultsOnTheInMemoryEngine() {
        val readers = ClaudeReaders(hosting())
        assertEquals(PARITY, scenario(readers, runs))
        // Every run was Claude's own container from the verified image, behind Claude's proxy, as the agent's user.
        assertTrue(engine.runs.isNotEmpty())
        for (run in engine.runs) {
            assertEquals(engine.image, run["Image"]!!.jsonPrimitive.content)
            assertEquals("1000:1000", run["User"]!!.jsonPrimitive.content)
            assertTrue("HTTPS_PROXY=${ClaudeFakeEngine.PROXY}" in run["Env"]!!.jsonArray.map { it.jsonPrimitive.content })
        }
    }

    @Test fun withoutItsVerifiedImageOrProxyClaudeIsRefusedWithTheReason() {
        val readers = ClaudeReaders(hosting())
        verified = { throw SandboxRefused("There is no image of claude yet") }
        assertEquals("claude_unavailable", failure { readers.begin("reader-a", SignInSurface.PHONE) })
        assertTrue(engine.runs.isEmpty() && engine.engine.volumes.isEmpty(), "nothing started and no volume was made")
        assertEquals(AgentRun("other", "refused", "There is no image of claude yet"), runs.last("claude").map(::AgentRun).first())

        // A changed image is refused by the check just before use.
        verified = { ImageFacts(engine.image, "claude", "9.9.9", "r1", "f".repeat(64)) }
        assertEquals("claude_unavailable", failure { readers.begin("reader-a", SignInSurface.PHONE) })
        assertEquals("The Claude image does not hold the verified program", runs.last("claude").first().reason)
        assertTrue(engine.runs.isEmpty())

        // The proxy is down: Claude never starts without it.
        verified = { ImageFacts(engine.image, "claude", "9.9.9", "r1", digest) }
        proxy = { throw SandboxRefused("The proxy stopped") }
        assertEquals("claude_unavailable", failure { readers.begin("reader-a", SignInSurface.PHONE) })
        assertTrue(engine.runs.isEmpty())
        assertEquals(AgentRun("sign_in", "refused", "The proxy stopped"), runs.last("claude").map(::AgentRun).first())
    }

    @Test fun withoutAnEngineTheRouteIsListedAndRefusesEveryRequest() {
        val vault = CredentialVault(Store(directory.root.toPath().resolve("state"), directory.root.toPath().resolve("assets")), { null })
        assertFailsWith<IllegalArgumentException>("Claude needs the runtime") {
            AccountRoutes.fromEnvironment(mapOf("WORDPERCH_AI_PROVIDERS" to "claude"), vault)
        }
        val route = AccountRoutes.fromEnvironment(mapOf("WORDPERCH_AI_PROVIDERS" to "claude"), vault,
            claude = AgentClaude.unavailable(AgentClaude.NO_ENGINE, runs)).routes.single()
        assertEquals("account:claude", route.choiceId)
        assertEquals("paste_code", route.entry.method)
        assertEquals("allowance", route.charge)
        assertTrue(route.paid, "a comparison on a plan is confirmed first")
        val readers = ClaudeReaders(AgentClaude.unavailable(AgentClaude.NO_ENGINE, runs))
        assertEquals("claude_unavailable", failure { readers.status("reader-a") })
        assertEquals("claude_unavailable", failure { readers.explain("reader-a", Qualification.fixtureText) })
        assertEquals(listOf("status", "status"), runs.last("claude").map { it.kind })
        assertTrue(runs.last("claude").all { it.outcome == "refused" && it.reason == AgentClaude.NO_ENGINE })
        assertTrue(engine.engine.created.isEmpty())
    }

    @Test fun aRefreshedSignInIsWrittenBackOnlyWhenItIsTheReadersOwnAndNewest() {
        val hosting = hosting()
        assertEquals(REFRESH, refreshScenario(ClaudeReaders(hosting), hosting, runs))
        assertEquals(2, engine.stores.get(), "the rotation and one of the two concurrent refreshes")
        // Only sign-in and sign-out mounted the volume writable, besides the server's own write-backs.
        for (run in engine.runs) {
            val command = (run["Entrypoint"]!!.jsonArray + run["Cmd"]!!.jsonArray).map { it.jsonPrimitive.content }
            val mount = run["HostConfig"]!!.jsonObject["Mounts"]!!.jsonArray.single().jsonObject
            val writable = mount["ReadOnly"]!!.jsonPrimitive.content == "false"
            assertEquals(command.take(2) == listOf(ClaudeImage.LAUNCH, "store") || "login" in command || "logout" in command, writable, "$command")
        }
    }

    @Test fun theOwnerSeesClaudesLastRuns() {
        val readers = ClaudeReaders(hosting())
        readers.complete("reader-a", SignInSurface.PHONE, readers.begin("reader-a", SignInSurface.PHONE).id, "good-code-123")
        val pending = readers.begin("reader-a", SignInSurface.PHONE)
        val store = Store(directory.root.toPath().resolve("state"), directory.root.toPath().resolve("assets"))
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        val report = RuntimeReport(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), null, null,
            listOf(HarnessStatus(Harness("claude", "Claude", "9.9.9"), "9.9.9", HarnessState.READY)))
        testApplication {
            application {
                wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(directory.root.toPath().resolve("web"))),
                    agentRuntime = AgentRuntimeProbe { report }, agentRuns = runs)
            }
            val body = Json.parseToJsonElement(client.get("/api/v2/admin/agent-runtime") {
                header(HttpHeaders.Cookie, "wordperch-owner=$owner")
            }.bodyAsText()).jsonObject
            val shown = body["harnesses"]!!.jsonArray.single().jsonObject["runs"]!!.jsonArray.map { it.jsonObject }
            // Newest first: the sign-in still waiting for its code, then the first sign-in and the status check after it.
            assertEquals(listOf("sign_in" to "running", "status" to "completed", "sign_in" to "completed"),
                shown.map { it["kind"]!!.jsonPrimitive.content to it["outcome"]!!.jsonPrimitive.content })
            assertTrue(shown.none { "reader" in it.toString() }, "no reader is named")
            assertTrue(shown.all { it["startedAt"]!!.jsonPrimitive.content.toLong() > 0 })
        }
        readers.cancelSignIn("reader-a", pending.id)
    }

    // ---- Live parity -------------------------------------------------------------------------------------------

    private val sockets = System.getProperty("wordperch.test.engines").orEmpty().split(',').filter { it.isNotBlank() }
    private fun built(name: String) = System.getProperty("wordperch.test.$name")?.takeIf { it.isNotBlank() }?.let { Path.of(it) }

    /**
     * The same tasks on each live rootless engine named with `-Pwordperch.test.engines`, through the server's own
     * path: the stand-in's recipe image built, qualified and verified (#177), its supervised proxy (#176), and its
     * volumes made by the volume helper, with Claude's launcher keeping them read-only. Needs `-Pwordperch.test.egress`,
     * `.prepare`, `.claude` (claudestub) and `.launch` (claudelaunch).
     */
    @Test fun theSameTasksGiveTheSameResultsOnLiveEngines() {
        val egressBinary = built("egress"); val prepareBinary = built("prepare"); val stub = built("claude"); val launch = built("launch")
        assumeTrue("set -Pwordperch.test.engines, .egress, .prepare, .claude and .launch for the live parity check",
            sockets.isNotEmpty() && egressBinary != null && prepareBinary != null && stub != null && launch != null)
        val launcher = Files.readAllBytes(launch!!)
        val bytes = Files.readAllBytes(stub!!)
        val sha = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        for (path in sockets) {
            val kind = if ("podman" in path) EngineKind.PODMAN else EngineKind.DOCKER
            val status = EngineDiscovery.detect(listOf(EngineSocket(kind, Path.of(path), rootless = true)), allowRootful = false)
            assertIs<EngineStatus.Ready>(status, "$kind")
            val runtime = AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
            val egress = AgentEgress.Supervised(runtime, EgressPlans({ listOf(ClaudeProvider.DECLARATION) }),
                AgentEgress.lazyImage { runtime.buildEgressImage(Files.readAllBytes(egressBinary!!)) }).also { it.start() }
            val prepare = PrepareImage.build(runtime, prepareBinary!!)
            val install = ClaudeInstall.verify(stub, mapOf("9.9.9" to sha))
            val plan = HarnessPlan(ImageRecipe("claude", "9.9.9", sha, "parity"), LocalProgram(stub), { ClaudeImage.withLauncher(standInLayout(it), launcher) },
                claudeQualification(runtime, install, { prepare }, { egress.url("claude") }), unmanaged = true)
            val images = AgentImages.Managed(runtime, RecipeImages(runtime, MemoryImageLedger()), { listOf(plan) }, AgentImages.MANUAL)
            val liveRuns = AgentRuns(keep = 200)
            try {
                assertTrue(images.request("claude"))
                images.settle()
                val record = images.last().getValue("claude")
                assertEquals(UpdateRecord.Outcome.UPDATED, record.outcome, "$kind: ${record.reasons}")
                assertEquals(sha, images.verified("claude").sha256)
                val hosting = AgentClaude(runtime, images, egress, { prepare }, liveRuns)
                val readers = ClaudeReaders(hosting)
                assertEquals(PARITY, scenario(readers, liveRuns), "$kind")
                assertEquals(REFRESH, refreshScenario(readers, hosting, liveRuns), "$kind")
                assertEquals(0, settled { runtime.count("claude", SandboxRole.AGENT) }, "$kind: no Claude container is left")
            } finally {
                for (reader in listOf("reader-a", "reader-b")) runCatching { runtime.removeVolume("claude", reader) }
                images.close()
                egress.close()
                images.images()["claude"]?.current?.image?.let { runCatching { runtime.removeImage(it) } }
                runCatching { runtime.removeImage(prepare) }
            }
        }
    }

    private fun settled(read: () -> Int): Int {
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (true) {
            val value = read()
            if (value == 0 || System.nanoTime() > until) return value
            Thread.sleep(250)
        }
    }

    /** The stand-in's image: the static program at Claude's path, a user entry and the folders Claude's runs use. */
    private fun standInLayout(bytes: ByteArray): ImageLayout {
        val sha = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        return ImageLayout(listOf("etc", "opt", "opt/claude", "profile", "work", "tmp", "var", "var/empty")
            .map { TarEntry(it, null, if (it == "tmp") 0x3ff else 0x1ed) } +
            TarEntry("etc/passwd", "claude:x:1000:1000::/tmp:/nonexistent\n".encodeToByteArray(), 0x1a4) +
            TarEntry("etc/group", "claude:x:1000:\n".encodeToByteArray(), 0x1a4) +
            TarEntry(ClaudeImage.BINARY.removePrefix("/"), bytes, 0x1ed), listOf(ClaudeImage.BINARY), mapOf(ClaudeImage.LABEL to sha))
    }

    /** One run as the parity check compares it: what it was for, how it ended, and why. */
    private data class AgentRun(val kind: String, val outcome: String, val reason: String?) {
        constructor(run: wordperch.server.providers.AgentRun) : this(run.kind, run.outcome, run.reason)
    }

    companion object {
        /** The stand-in's numbered synthetic sign-in, in the shape Claude keeps (`cred N`), as in claudestub. */
        private const val CRED = "cred() { printf '{\"claudeAiOauth\":{\"accessToken\":\"standin-access-%s\",\"refreshToken\":\"standin-refresh-%s\"," +
            "\"expiresAt\":4102444800000,\"scopes\":[\"user:inference\"],\"subscriptionType\":null}}' \"\$1\" \"\$1\"; }"

        private const val EVIDENCE = "left the old iron key with Jory"

        /**
         * Read-only sign-ins with the server's write-back (#175): a rotated sign-in is saved and the next run sees it;
         * a malformed one or another account's is refused and the volume keeps what it had; of two runs refreshing
         * the same sign-in at once, one is saved and the other dropped; and a run can't write the volume itself.
         */
        private val REFRESH = listOf(
            "sign in: PLAN",
            "rotate: $EVIDENCE",
            "next run sees it: $EVIDENCE",
            "malformed: $EVIDENCE",
            "unchanged: $EVIDENCE",
            "other account: $EVIDENCE",
            "unchanged: $EVIDENCE",
            "together: 0 0",
            "one of them saved: $EVIDENCE",
            "write to the volume: $EVIDENCE",
            "unchanged: $EVIDENCE",
            "refreshes: completed, refused The refreshed sign-in is not in the expected shape, " +
                "refused The refreshed sign-in belongs to another account, completed, discarded",
        )

        private fun refreshScenario(readers: ClaudeReaders, hosting: AgentClaude, runs: AgentRuns): List<String> {
            fun outcome(action: () -> Any?): String = try { action().toString() } catch (failure: ReaderFailure) { failure.reason }
            fun explain(request: String) = outcome { readers.explain("reader-a", "${Qualification.fixtureText} $request").evidence }
            val result = mutableListOf<String>()
            result += "sign in: " + outcome {
                readers.complete("reader-a", SignInSurface.PHONE, readers.begin("reader-a", SignInSurface.PHONE).id, "good-code-123")
            }
            result += "rotate: " + explain("[refresh]")
            result += "next run sees it: " + explain("[expect-refresh-2]")
            result += "malformed: " + explain("[malformed]")
            result += "unchanged: " + explain("[expect-refresh-2]")
            result += "other account: " + explain("[other-account]")
            result += "unchanged: " + explain("[expect-refresh-2]")
            // Two runs start from the same sign-in and both refresh it.
            val runtime = hosting.runtime("reader-a")
            val together = (1..2).map {
                java.util.concurrent.CompletableFuture.supplyAsync {
                    val run = runtime.start(wordperch.intelligence.claude.ClaudeProcess.explainArguments(wordperch.intelligence.claude.ClaudeModel.HAIKU))
                    try {
                        val output = java.util.concurrent.CompletableFuture.supplyAsync { run.process.inputStream.readAllBytes() }
                        java.util.concurrent.CompletableFuture.runAsync { run.process.errorStream.readAllBytes() }
                        run.process.outputStream.use { it.write("${Qualification.fixtureText} [pause] [refresh]".encodeToByteArray()) }
                        assertTrue(run.process.waitFor(120, TimeUnit.SECONDS))
                        output.get(30, TimeUnit.SECONDS)
                        run.process.exitValue()
                    } finally {
                        run.close()
                    }
                }
            }.map { it.get(180, TimeUnit.SECONDS) }
            result += "together: " + together.joinToString(" ")
            result += "one of them saved: " + explain("[expect-refresh-3]")
            result += "write to the volume: " + explain("[write-profile]")
            result += "unchanged: " + explain("[expect-refresh-3]")
            result += "refreshes: " + runs.last("claude").filter { it.kind == "credentials" }.reversed()
                .joinToString(", ") { listOfNotNull(it.outcome, it.reason).joinToString(" ") }
            readers.disconnect("reader-a")
            return result
        }

        /**
         * The tasks both paths run, and what each must give: sign-in with a refused and a good code, status, Explain,
         * a cancelled Explain, a second reader who sees none of it, and sign-out.
         */
        private val PARITY = listOf(
            "status: SIGNED_OUT",
            "explain: claude_signed_out",
            "wrong code: claude_sign_in_failed",
            "good code: PLAN",
            "status: PLAN",
            "explain: left the old iron key with Jory",
            "slow explain: claude_cancelled",
            "other reader: SIGNED_OUT",
            "sign out: true",
            "status: SIGNED_OUT",
            // A reader without a volume is signed out without running anything; every other step starts Claude once.
            "runs: sign_in failed, sign_in completed, status completed, status completed, status completed, explain completed, " +
                "status completed, explain stopped, sign_out completed, status completed",
        )

        private fun scenario(readers: ClaudeReaders, runs: AgentRuns): List<String> {
            fun outcome(action: () -> Any?): String = try { action().toString() } catch (failure: ReaderFailure) { failure.reason }
            val result = mutableListOf<String>()
            result += "status: " + outcome { readers.status("reader-a") }
            result += "explain: " + outcome { readers.explain("reader-a", Qualification.fixtureText) }
            result += "wrong code: " + outcome {
                readers.complete("reader-a", SignInSurface.PHONE, readers.begin("reader-a", SignInSurface.PHONE).id, "wrong-code-456")
            }
            result += "good code: " + outcome {
                readers.complete("reader-a", SignInSurface.PHONE, readers.begin("reader-a", SignInSurface.PHONE).id, "good-code-123")
            }
            result += "status: " + outcome { readers.status("reader-a") }
            result += "explain: " + outcome { readers.explain("reader-a", Qualification.fixtureText).evidence }
            // Cancelled once Claude is running: the whole run stops.
            val canceller = thread {
                val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60)
                while (runs.last("claude").firstOrNull()?.let { it.kind == "explain" && it.outcome == "running" } != true &&
                    System.nanoTime() < until) Thread.sleep(50)
                Thread.sleep(500)
                readers.cancel("reader-a")
            }
            result += "slow explain: " + outcome { readers.explain("reader-a", Qualification.fixtureText + " [slow]") }
            canceller.join()
            result += "other reader: " + outcome { readers.status("reader-b") }
            result += "sign out: " + outcome { readers.disconnect("reader-a") }
            result += "status: " + outcome { readers.status("reader-a") }
            // Every run has ended by now; the newest is last here, in the order they ran.
            val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
            while (runs.last("claude").any { it.outcome == "running" } && System.nanoTime() < until) Thread.sleep(50)
            result += "runs: " + runs.last("claude").reversed().joinToString(", ") { "${it.kind} ${it.outcome}" }
            return result
        }
    }
}
