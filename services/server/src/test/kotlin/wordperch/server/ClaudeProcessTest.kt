package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlin.test.*
import kotlinx.serialization.json.*
import wordperch.intelligence.Qualification
import wordperch.intelligence.claude.*
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.intelligence.sandbox.SmokeTest
import wordperch.server.providers.claudeQualification

/** The fixed Claude process boundary (#69) with a stand-in binary and engine. No network, account, container or real Claude build. */
class ClaudeProcessTest {
    private val root = Files.createTempDirectory("claude-test-")
    private val binary = executable("claude", "#!/bin/sh\nexit 0\n")
    private val published = mapOf("9.9.9" to digest(binary))
    private val install = ClaudeInstall.verify(binary, published)
    private val passage = Qualification.fixtureText
    private val launches = mutableListOf<Triple<List<String>, Map<String, String>, Path>>()
    private var current: FakeClaude = { _, _, _ -> error("no fake set") }
    private val engine = ClaudeFakeEngine(root) { current }
    private val containers = engine.containers(digest(binary))
    private val volume = containers.volume("reader-a")
    private val profile get() = engine.volume(volume)
    private fun session(launch: FakeClaude, with: ClaudeContainers = containers): ClaudeSession {
        current = launch
        return ClaudeSession(install, volume, with)
    }

    @AfterTest fun clean() { root.toFile().deleteRecursively() }

    private fun executable(name: String, text: String) = root.resolve(name).also {
        Files.writeString(it, text)
        Files.setPosixFilePermissions(it, PosixFilePermissions.fromString("rwxr-xr-x"))
    }

    private fun digest(path: Path) = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(path))
        .joinToString("") { "%02x".format(it) }

    private fun status(loggedIn: Boolean = true, method: String = "claude.ai", provider: String = "firstParty") =
        """{"loggedIn":$loggedIn,"authMethod":"$method","apiProvider":"$provider","email":"private@example.test"}"""

    private fun init(@Suppress("UNUSED_PARAMETER") work: Path, tools: String = """["StructuredOutput"]""", key: String = "none", cwd: String = "/work",
                     version: String = "9.9.9", model: String = "claude-haiku-5-5", mcp: String = "[]", skills: String = "[]",
                     plugins: String = """[{"name":"x","path":"builtin"}]""") =
        """{"type":"system","subtype":"init","cwd":"$cwd","session_id":"s","tools":$tools,"mcp_servers":$mcp,""" +
            """"model":"$model","permissionMode":"dontAsk","slash_commands":[],"skills":$skills,"apiKeySource":"$key",""" +
            """"claude_code_version":"$version","plugins":$plugins,"additional_directories":[]}"""

    private fun assistant(content: String, model: String = "claude-haiku-5-5") =
        """{"type":"assistant","session_id":"s","message":{"model":"$model","content":[$content]}}"""

    private val toolUse = """{"type":"tool_use","id":"t1","name":"StructuredOutput","input":{}}"""
    private val toolResult = """{"type":"user","session_id":"s","message":{"content":[{"type":"tool_result","tool_use_id":"t1"}]}}"""
    private val display = """{"type":"system","subtype":"ui_invalidate","event":"ui.render","session_id":"s"}"""
    private fun result(meaning: String = "Mara left the iron key with Jory beside the river.",
                       evidence: String = "left the old iron key with Jory") =
        """{"type":"result","subtype":"success","is_error":false,"session_id":"s","permission_denials":[],""" +
            """"structured_output":{"meaning":"$meaning","evidence":"$evidence"}}"""

    private fun good(work: Path) = listOf(display, init(work), assistant(toolUse), toolResult, result())

    /** Replies like the binary: auth status, then one Explain. Records every launch. */
    private fun fake(account: String = status(), events: (Path) -> List<String> = ::good, hang: Boolean = false): FakeClaude =
        { command, env, work ->
            launches += Triple(command, env, work)
            val out = root.resolve("out-${launches.size}")
            Files.writeString(out, if ("status" in command) account else events(work).joinToString("\n"))
            ProcessBuilder("sh", "-c", if (hang && "status" !in command) "cat >/dev/null; sleep 30; true" else "cat >/dev/null; cat \"$1\"",
                "fake", out.toString()).directory(work.toFile()).start()
        }

    private fun explain(launch: FakeClaude, deadline: Long = 10) = session(launch).explain(ClaudeModel.HAIKU, deadline)

    @Test fun oneExplainRunsTheVerifiedBinaryWithEveryToolAndCustomizationOff() {
        val answer = explain(fake()).run(passage)
        assertEquals("left the old iron key with Jory", answer.evidence)
        val (command, env, work) = launches.last()
        assertEquals(ClaudeImage.BINARY, command.first())
        for (flag in listOf("--print", "--strict-mcp-config", "--safe-mode", "--disable-slash-commands",
            "--no-session-persistence", "--no-chrome")) assertTrue(flag in command, flag)
        fun after(flag: String) = command[command.indexOf(flag) + 1]
        assertEquals("", after("--tools"))
        assertEquals("", after("--setting-sources"))
        assertEquals("""{"mcpServers":{}}""", after("--mcp-config"))
        assertEquals("dontAsk", after("--permission-mode"))
        assertEquals("none", after("--permission-prompts"))
        assertEquals("stream-json", after("--output-format"))
        assertTrue(Json.parseToJsonElement(after("--settings")).jsonObject["disableAllHooks"]!!.jsonPrimitive.boolean)
        // The passage travels on standard input only, never on the command line.
        assertTrue(command.none { passage in it || "Mara" in it })
        assertFalse("--bare" in command || "--dangerously-skip-permissions" in command || "--add-dir" in command)
        // A clean environment: a copy of this reader's volume, a tmpfs home, the egress proxy, no key, token, endpoint
        // or browser. The launcher's report marker never reaches Claude.
        assertEquals(profile.toString(), engine.profileOf(env.getValue("CLAUDE_CONFIG_DIR")))
        assertNotEquals(profile.toString(), env["CLAUDE_CONFIG_DIR"])
        assertEquals(ClaudeProcess.environment.keys + setOf("HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy", "NO_PROXY"), env.keys)
        assertTrue(env.keys.none { it.startsWith("ANTHROPIC_") || it == "CLAUDE_CODE_OAUTH_TOKEN" || it == "BROWSER" || it == "DISPLAY" })
        assertEquals(ClaudeFakeEngine.PROXY, env["HTTPS_PROXY"])
        assertTrue(Files.isDirectory(work))
        // Every run is a new container from the agent runtime: non-root, read-only, no capabilities, only the reader's
        // volume, and Claude's internal network whose only way out is the egress proxy.
        val run = engine.runs.last()
        val host = run["HostConfig"]!!.jsonObject
        assertEquals(engine.image, run["Image"]!!.jsonPrimitive.content)
        assertEquals("1000:1000", run["User"]!!.jsonPrimitive.content)
        // Through the image's launcher, with the reader's volume read-only (#175).
        assertEquals(listOf(ClaudeImage.LAUNCH, "run"), run["Entrypoint"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertTrue(run["Env"]!!.jsonArray.any { it.jsonPrimitive.content.startsWith("${ClaudeContainers.NONCE}=") })
        assertTrue(host["ReadonlyRootfs"]!!.jsonPrimitive.boolean)
        assertEquals(listOf("ALL"), host["CapDrop"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertTrue(host["CapAdd"]!!.jsonArray.isEmpty())
        assertEquals(listOf("no-new-privileges"), host["SecurityOpt"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals(256, host["PidsLimit"]!!.jsonPrimitive.int)
        assertEquals("wp-agent-claude-int", host["NetworkMode"]!!.jsonPrimitive.content)
        assertEquals(listOf("volume:$volume:/profile:true"), host["Mounts"]!!.jsonArray.map {
            val m = it.jsonObject
            "${m["Type"]!!.jsonPrimitive.content}:${m["Source"]!!.jsonPrimitive.content}:${m["Target"]!!.jsonPrimitive.content}:${m["ReadOnly"]!!.jsonPrimitive.content}" })
        assertEquals(setOf("/work", "/tmp"), host["Tmpfs"]!!.jsonObject.keys)
        assertFalse(passage in run.toString() || "Mara" in run.toString())
        assertTrue(engine.engine.containers.isEmpty(), "The container is removed after the run")
    }

    @Test fun claudeNeverStartsOutsideTheSandbox() {
        // An image name instead of a local image id is refused before anything runs.
        val runtime = AgentRuntime(engine.ready(null), ByteArray(32))
        for (image in listOf("docker.io/library/claude:latest", "claude", "")) {
            assertEquals(ClaudeProblem.SANDBOX, assertFailsWith<ClaudeFailure> { ClaudeContainers(runtime, image, engine.prepare) { "http://x:1" } }.problem)
        }
        // No engine: nothing runs at all, not even a status check or a sign-in.
        val missing = engine.containers(digest(binary), EngineStatus.Unavailable("Needs Docker or Podman on your server"))
        assertEquals(ClaudeProblem.SANDBOX, assertFailsWith<ClaudeFailure> { session(fake(), missing).explain().run(passage) }.problem)
        assertEquals(ClaudeProblem.SANDBOX, assertFailsWith<ClaudeFailure> { session(fake(), missing).beginSignIn(1) }.problem)
        assertEquals(ClaudeProblem.SANDBOX, assertFailsWith<ClaudeFailure> { missing.volume("reader-b") }.problem)
        assertTrue(engine.runs.isEmpty() && launches.isEmpty())
        // An image that does not hold the verified program runs nothing either.
        val other = engine.containers("0".repeat(64))
        assertEquals(ClaudeProblem.SANDBOX, assertFailsWith<ClaudeFailure> { session(fake(), other).account() }.problem)
        assertTrue(engine.runs.isEmpty() && launches.isEmpty())
    }

    @Test fun rootlessDockerRunsTheSameSandbox() {
        val docker = ClaudeFakeEngine(root, EngineKind.DOCKER) { fake() }
        val containers = docker.containers(digest(binary))
        assertNull(containers.warning)
        val volume = containers.volume("reader-a")
        assertEquals("left the old iron key with Jory", ClaudeSession(install, volume, containers).explain().run(passage).evidence)
        val run = docker.runs.last()
        assertEquals("1000:1000", run["User"]!!.jsonPrimitive.content)
        assertTrue("uid=1000" in run["HostConfig"]!!.jsonObject["Tmpfs"]!!.jsonObject["/work"]!!.jsonPrimitive.content)
        assertTrue(docker.engine.containers.isEmpty())
    }

    @Test fun aRootfulEngineCarriesItsWarning() {
        // Discovery refuses a rootful engine unless the owner allows it (EngineDiscoveryTest). When allowed, Claude runs
        // in the same sandbox and the warning stays visible.
        val allowed = engine.containers(digest(binary), engine.ready(EngineDiscovery.ROOTFUL_WARNING))
        assertEquals(EngineDiscovery.ROOTFUL_WARNING, allowed.warning)
        assertEquals(ClaudeAccount.PLAN, session(fake(), allowed).account())
        assertEquals("1000:1000", engine.runs.last()["User"]!!.jsonPrimitive.content)
    }

    @Test fun signedOutApiKeyConsoleAndCloudAccountsNeverExplain() {
        for ((account, problem) in listOf(status(loggedIn = false) to ClaudeProblem.SIGNED_OUT,
            status(method = "api_key") to ClaudeProblem.ACCOUNT, status(method = "console") to ClaudeProblem.ACCOUNT,
            status(provider = "bedrock") to ClaudeProblem.ACCOUNT, "not json" to ClaudeProblem.ACCOUNT)) {
            launches.clear()
            assertEquals(problem, assertFailsWith<ClaudeFailure> { explain(fake(account)).run(passage) }.problem)
            assertTrue(launches.all { "status" in it.first }, "No Explain after $problem")
        }
    }

    @Test fun anyToolMcpServerSkillKeyOrOtherBuildIsRefused() {
        val unsafe = listOf<(Path) -> List<String>>(
            { w -> listOf(init(w, tools = """["StructuredOutput","Read"]"""), result()) },
            { w -> listOf(init(w, tools = "[]"), result()) },
            { w -> listOf(init(w, key = "ANTHROPIC_API_KEY"), result()) },
            { w -> listOf(init(w, version = "9.9.8"), result()) },
            { w -> listOf(init(w, mcp = """[{"name":"files"}]"""), result()) },
            { w -> listOf(init(w, skills = """["notes"]"""), result()) },
            { w -> listOf(init(w, plugins = """[{"name":"x","path":"/home/reader/plugin"}]"""), result()) },
            { w -> listOf(init(w), assistant("""{"type":"tool_use","id":"t2","name":"Read","input":{}}"""), result()) },
            { w -> listOf(init(w), assistant(toolUse), """{"type":"user","session_id":"s","message":{"content":[{"type":"text","text":"x"}]}}""", result()) },
            { w -> listOf(init(w), """{"type":"system","subtype":"hook_started","session_id":"s"}""", result()) },
            { _ -> listOf(result()) },
            { w -> listOf(init(w), """{"type":"stream_event","session_id":"s"}""", result()) },
            { w -> listOf(init(w, cwd = "/home/reader"), result()) },
        )
        for (events in unsafe) assertEquals(ClaudeProblem.ISOLATION,
            assertFailsWith<ClaudeFailure> { explain(fake(events = events)).run(passage) }.problem)
    }

    @Test fun answersMustMatchTheSelectedModelAndQuoteThePassage() {
        val cases = listOf<Pair<(Path) -> List<String>, ClaudeProblem>>(
            { w: Path -> listOf(init(w, model = "claude-opus-5-5"), result()) } to ClaudeProblem.MODEL,
            { w: Path -> listOf(init(w), assistant(toolUse, model = "claude-opus-5-5"), result()) } to ClaudeProblem.MODEL,
            { w: Path -> listOf(init(w), assistant("""{"type":"text","text":"Not logged in"}""", model = "<synthetic>")) } to ClaudeProblem.SIGNED_OUT,
            { w: Path -> listOf(init(w), result(evidence = "a sentence that is not there")) } to ClaudeProblem.EVIDENCE,
            { w: Path -> listOf(init(w), result().replace("\"success\"", "\"error_max_turns\"")) } to ClaudeProblem.RESPONSE,
            { w: Path -> listOf(init(w), result(), result()) } to ClaudeProblem.RESPONSE,
            { w: Path -> listOf(init(w)) } to ClaudeProblem.RESPONSE,
        )
        for ((events, problem) in cases)
            assertEquals(problem, assertFailsWith<ClaudeFailure> { explain(fake(events = events)).run(passage) }.problem)
    }

    @Test fun cancelStopsTheProcessAndARequestRunsOnce() {
        val request = explain(fake(hang = true))
        val worker = Thread { Thread.sleep(700); request.cancel() }.apply { start() }
        val started = System.nanoTime()
        assertEquals(ClaudeProblem.CANCELLED, assertFailsWith<ClaudeFailure> { request.run(passage) }.problem)
        assertTrue(System.nanoTime() - started < 8_000_000_000L)
        worker.join()
        assertEquals(ClaudeProblem.CANCELLED, assertFailsWith<ClaudeFailure> { request.run(passage) }.problem)
        val once = explain(fake())
        once.run(passage)
        assertEquals(ClaudeProblem.CANCELLED, assertFailsWith<ClaudeFailure> { once.run(passage) }.problem)
    }

    @Test fun timeoutIsReportedAndCancelBeforeStartSendsNothing() {
        assertEquals(ClaudeProblem.TIMEOUT, assertFailsWith<ClaudeFailure> { explain(fake(hang = true), 1).run(passage) }.problem)
        launches.clear()
        val early = explain(fake())
        early.cancel()
        assertFailsWith<ClaudeFailure> { early.run(passage) }
        assertTrue(launches.isEmpty())
    }

    @Test fun signInRelaysOneValidCodeToClaudesOwnLoginOnly() {
        val received = root.resolve("received")
        var signedIn = false
        val login: FakeClaude = { command, env, work ->
            launches += Triple(command, env, work)
            if ("login" in command) ProcessBuilder("sh", "-c",
                "echo 'Opening browser to sign in…'; echo 'If the browser did not open, visit:'; " +
                    "echo 'https://claude.ai/oauth/authorize?code=true&state=abc'; printf 'Paste code here if prompted > '; " +
                    "read code; printf '%s' \"\$code\" > \"$1\"", "fake", received.toString()).directory(work.toFile()).start()
            else fake(status(loggedIn = signedIn))(command, env, work)
        }
        val session = session(login)
        val flow = session.beginSignIn(5)
        assertEquals("https://claude.ai/oauth/authorize?code=true&state=abc", flow.authorizeUrl)
        assertEquals(listOf(ClaudeImage.BINARY, "auth", "login", "--claudeai"), launches.first().first)
        assertEquals(profile.toString(), launches.first().second["CLAUDE_CONFIG_DIR"])
        assertFalse("DISPLAY" in launches.first().second || "BROWSER" in launches.first().second)
        signedIn = true
        assertEquals(ClaudeAccount.PLAN, flow.submit("abcDEF123_-#state.~x"))
        assertEquals("abcDEF123_-#state.~x", Files.readString(received))
        assertFailsWith<ClaudeFailure> { flow.submit("abcDEF123_-#state") }
        assertFalse("abcDEF" in flow.toString())

        for (bad in listOf("short", "has space 12345", "line\nbreak123", "x".repeat(2049), "ünïcode1234", "a;rm -rf /",
            "\u0016abcdefgh123", "tab\tcode1234"))
            assertFalse(ClaudeSignIn.validCode(bad), bad)
        for (url in listOf("http://claude.ai/oauth/authorize?x=1", "https://claude.ai.evil.test/oauth/authorize?x=1",
            "https://evil.test/?u=https://claude.ai/oauth/authorize", "https://user@claude.ai/oauth/authorize?x=1",
            "https://claude.ai/oauth/authorize", "https://claude.ai:444/oauth/authorize?x=1", "https://claude.ai/login?x=1"))
            assertFalse(ClaudeSignIn.validAuthorizeUrl(url), url)
    }

    /** The shapes Claude 2.1.337 really prints and accepts, and a refusal the reader can act on. */
    @Test fun aRefusedSignInSaysWhyWithoutTheCodeOrAnyToken() {
        val short = "https://claude.ai/oauth/authorize?Zq-8xWm3TbV0kLp2Rr7NcY5eHu4AdJs_9gQfOiXv1nB6tE"
        assertTrue(ClaudeSignIn.validAuthorizeUrl(short))
        val code = "Xk3vR9pLm2QwT8zN5bYcH7dJ4fGs6aE1uI0oPyKe_-AbCdEf#Zq-8xWm3TbV0kLp2Rr7NcY5eHu4AdJs"
        assertTrue(ClaudeSignIn.validCode(code))
        assertEquals(code, ClaudeSignIn.cleanCode("\u001b[200~ $code\n\u001b[201~"))
        assertEquals("1 characters, control characters, perhaps from Ctrl+V in a terminal", ClaudeSignIn.describeCode("\u0016"))

        val rejected: FakeClaude = { command, env, work ->
            if ("login" in command) ProcessBuilder("sh", "-c",
                "printf '\\033[1mOpening browser to sign in…\\033[0m\\nIf the browser didn\\047t open, visit:\\n$short\\nPaste code here if prompted > '; " +
                    "read code; echo \"Couldn't log in: That code wasn't accepted. It may be incomplete. Token $code\" >&2; exit 1")
                .directory(work.toFile()).start()
            else fake(status(loggedIn = false))(command, env, work)
        }
        val flow = session(rejected).beginSignIn(5)
        assertEquals(short, flow.authorizeUrl)
        // A damaged paste never reaches Claude and leaves the sign-in open.
        val damaged = assertFailsWith<ClaudeFailure> { flow.submit("\u0016") }
        assertEquals(ClaudeProblem.SIGN_IN, damaged.problem)
        assertTrue("Ctrl+V" in damaged.detail!!)
        val refused = assertFailsWith<ClaudeFailure> { flow.submit(code) }
        assertEquals(ClaudeProblem.SIGN_IN, refused.problem)
        val detail = refused.detail!!
        assertTrue(detail.startsWith("Claude exited with code 1. Claude said: "), detail)
        assertTrue("That code wasn't accepted" in detail, detail)
        for (secret in listOf(code, code.substringBefore('#'), code.substringAfter('#'), short, "Zq-8xWm3TbV0kLp2", "\u001b"))
            assertFalse(secret in detail, detail)

        val quiet: FakeClaude = { _, _, work -> ProcessBuilder("sh", "-c", "echo 'Unable to start: no TTY' >&2; sleep 30").directory(work.toFile()).start() }
        val none = assertFailsWith<ClaudeFailure> { session(quiet).beginSignIn(1) }
        assertTrue("no claude.ai sign-in address" in none.detail!! && "Unable to start: no TTY" in none.detail!!, none.detail)
    }

    @Test fun aSignInWithoutAnthropicsAddressIsStoppedAndCanBeCancelled() {
        val silent: FakeClaude = { _, _, work -> ProcessBuilder("sh", "-c", "echo 'visit https://evil.test/x'; sleep 30").directory(work.toFile()).start() }
        assertEquals(ClaudeProblem.SIGN_IN, assertFailsWith<ClaudeFailure> { session(silent).beginSignIn(1) }.problem)
        val pending: FakeClaude = { _, _, work -> ProcessBuilder("sh", "-c", "echo https://claude.ai/oauth/authorize?a=b; sleep 30").directory(work.toFile()).start() }
        val flow = session(pending).beginSignIn(5)
        flow.cancel()
        assertFailsWith<ClaudeFailure> { flow.submit("abcdefgh123") }
    }

    @Test fun onlyAnthropicsPublishedUnmodifiedBinaryIsAcceptedWithAClearReason() {
        val wrapper = executable("wrapper", "#!/bin/sh\nexport DISABLE_INSTALLATION_CHECKS=1\nexec claude \"$@\"\n")
        assertEquals(BinaryRefusal.WRAPPER, assertFailsWith<ClaudeBinaryRefused> { ClaudeInstall.verify(wrapper, published) }.refusal)
        assertEquals(BinaryRefusal.PATCHED, assertFailsWith<ClaudeBinaryRefused> {
            ClaudeInstall.verify(elf("patched", "/nix/store/abc-glibc/lib/ld-linux-x86-64.so.2"), published) }.refusal)
        assertEquals(BinaryRefusal.UNKNOWN, assertFailsWith<ClaudeBinaryRefused> {
            ClaudeInstall.verify(elf("other", "/lib64/ld-linux-x86-64.so.2"), published) }.refusal)
        val official = elf("official", "/lib64/ld-linux-x86-64.so.2")
        assertEquals("1.0.0", ClaudeInstall.verify(official, mapOf("1.0.0" to digest(official))).version)
        val link = Files.createSymbolicLink(root.resolve("link"), binary)
        assertEquals("9.9.9", ClaudeInstall.verify(link, published).version)
        assertEquals(BinaryRefusal.MISSING, assertFailsWith<ClaudeBinaryRefused> { ClaudeInstall.verify(root.resolve("none"), published) }.refusal)
        assertEquals(BinaryRefusal.NOT_A_FILE, assertFailsWith<ClaudeBinaryRefused> { ClaudeInstall.verify(root, published) }.refusal)
        Files.setPosixFilePermissions(official, PosixFilePermissions.fromString("rwxrwxrwx"))
        assertEquals(BinaryRefusal.SHARED_WRITE, assertFailsWith<ClaudeBinaryRefused> {
            ClaudeInstall.verify(official, mapOf("1.0.0" to digest(official))) }.refusal)
        // The seam: a reader's choice wins and a refused choice never falls back to the managed copy.
        assertEquals("9.9.9", ClaudeBinaries(managed = binary, published = published).resolve().version)
        assertEquals(BinaryRefusal.WRAPPER, assertFailsWith<ClaudeBinaryRefused> {
            ClaudeBinaries(managed = binary, chosen = wrapper, published = published).resolve() }.refusal)
        assertEquals(BinaryRefusal.MISSING, assertFailsWith<ClaudeBinaryRefused> { ClaudeBinaries(null).resolve() }.refusal)
        assertTrue(BinaryRefusal.entries.all { "Claude Code" !in it.reason })
        assertEquals(64, AnthropicBuilds.linuxX64.getValue("2.1.337").length)
    }

    @Test fun claudesImageIsBuiltLocallyAndNamesItsHarness() {
        val glibc = Files.createDirectory(root.resolve("glibc"))
        for (name in ClaudeImage.LIBRARIES + "ld-linux-x86-64.so.2") Files.writeString(glibc.resolve(name), "synthetic")
        val trust = Files.writeString(root.resolve("ca.pem"), "synthetic")
        val runtime = AgentRuntime(engine.ready(null), ByteArray(32))
        val launcher = "synthetic launcher".encodeToByteArray()
        val id = ClaudeImage.build(runtime, install, glibc, trust, launcher)
        val (tag, containerfile) = engine.engine.builds.single()
        assertTrue(tag.startsWith("localhost/wordperch-claude:${install.version}-") && containerfile.startsWith("FROM scratch\n"))
        // The runtime status (#178) finds it by the harness labels; each run checks the digest label.
        assertEquals(mapOf(ClaudeImage.LABEL to digest(binary), ClaudeImage.LAUNCH_LABEL to MessageDigest.getInstance("SHA-256").digest(launcher).joinToString("") { "%02x".format(it) }, RuntimeStatus.PROGRAM_LABEL to "claude",
            RuntimeStatus.VERSION_LABEL to install.version), runtime.labels(id).filterKeys { it != "dev.wordperch.agent" })
        // Bytes that changed after verification are refused before anything is built.
        assertEquals(ClaudeProblem.BINARY, assertFailsWith<ClaudeFailure> {
            ClaudeImage.build(runtime, install, glibc, trust, launcher, "changed".encodeToByteArray()) }.problem)
        assertEquals(1, engine.engine.builds.size)
    }

    @Test fun aNewImageQualifiesOnlyWhenClaudeAnswersAsExpected() {
        val runtime = AgentRuntime(engine.ready(null), ByteArray(32))
        fun qualify(account: String, version: String, checks: List<SmokeTest> = emptyList()): List<String> {
            current = fake(account, events = { listOf("$version (Claude Code)") })
            return claudeQualification(runtime, install, { engine.prepare }, { ClaudeFakeEngine.PROXY }, checks).failures(engine.image)
        }
        assertEquals(emptyList(), qualify(status(loggedIn = false), "9.9.9"))
        assertEquals(listOf("Claude reported another version"), qualify(status(loggedIn = false), "9.9.8"))
        assertEquals(listOf("Claude did not report signed out in an empty volume"), qualify(status(), "9.9.9"))
        // The hook for the checks that need a signed-in reader: Explain, canaries and a refused tool.
        assertEquals(listOf("the canary was read"), qualify(status(loggedIn = false), "9.9.9", listOf(SmokeTest { listOf("the canary was read") })))
        // Each check used a fresh volume, removed afterwards; the version ran in the sandbox with that volume only.
        assertTrue(launches.any { (command, _, _) -> command == listOf(ClaudeImage.BINARY, "--version") })
        assertTrue(engine.engine.volumes.none { it.startsWith("wp-agent-claude-") && it != volume })
    }

    @Test fun eachReaderHasTheirOwnVolumeNamedWithoutTheReader() {
        val other = containers.volume("reader-b")
        assertNotEquals(volume, other)
        assertTrue(volume.startsWith("wp-agent-claude-") && "reader" !in volume)
        assertTrue(containers.hasVolume("reader-a") && containers.hasVolume("reader-b"))
        // Each volume was given to the agent's user by the fixed root step with only CHOWN and no network.
        val prepares = engine.engine.created.filter { it["User"]!!.jsonPrimitive.content == "0:0" }
        assertEquals(2, prepares.size)
        assertTrue(prepares.all { it["HostConfig"]!!.jsonObject["CapAdd"]!!.jsonArray.map { c -> c.jsonPrimitive.content } == listOf("CHOWN") })
        assertTrue(prepares.all { it["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content == "none" })
        containers.removeVolume("reader-b")
        assertFalse(containers.hasVolume("reader-b"))
        assertEquals("ClaudeContainers", containers.toString())
    }

    @Test fun readerCopyNamesClaudeAndNeverTheDeveloperTool() {
        val copy = listOf(ClaudeCopy.explain, ClaudeCopy.payer, ClaudeCopy.signIn, ClaudeCopy.signOut)
        assertTrue(copy.all { "Claude" in it && "Claude Code" !in it && "Anthropic" !in it })
        val declared = listOf(ClaudeRoute.provider, ClaudeRoute.cost, ClaudeRoute.dataHandling, ClaudeRoute.licensing, ClaudeRoute.signIn)
        assertTrue(declared.none { "Claude Code" in it })
        assertEquals(setOf("explain"), ClaudeRoute.tasks)
        assertEquals(wordperch.study.providers.InferencePath.CLAUDE.payer, ClaudeRoute.payer)
        assertEquals(wordperch.study.providers.InferencePath.CLAUDE.destination, ClaudeRoute.destination)
        assertFalse(install.toString().contains(root.toString()))
    }

    /** A minimal 64-bit little-endian ELF header with one PT_INTERP entry. */
    private fun elf(name: String, loader: String): Path {
        val interp = (loader + "\u0000").encodeToByteArray()
        val buffer = java.nio.ByteBuffer.allocate(64 + 56 + interp.size).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        buffer.put(byteArrayOf(0x7f, 'E'.code.toByte(), 'L'.code.toByte(), 'F'.code.toByte(), 2, 1, 1))
        buffer.position(0x20); buffer.putLong(64)
        buffer.position(0x36); buffer.putShort(56); buffer.putShort(1)
        buffer.position(64); buffer.putInt(3); buffer.putInt(4); buffer.putLong(120L)
        buffer.position(64 + 0x20); buffer.putLong(interp.size.toLong())
        buffer.position(120); buffer.put(interp)
        val path = root.resolve(name)
        Files.write(path, buffer.array())
        Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("rwxr-xr-x"))
        return path
    }
}
