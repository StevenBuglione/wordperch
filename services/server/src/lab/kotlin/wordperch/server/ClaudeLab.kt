package wordperch.server

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.security.MessageDigest
import java.util.concurrent.TimeUnit
import kotlin.system.exitProcess
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.Qualification
import wordperch.intelligence.claude.*
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.SmokeTest
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.intelligence.sandbox.RecipeImages
import wordperch.intelligence.sandbox.LocalProgram
import wordperch.intelligence.sandbox.ImageUpdate
import wordperch.intelligence.sandbox.ImageRecipe
import wordperch.intelligence.sandbox.FileImageLedger
import wordperch.intelligence.sandbox.EgressProxy
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineSocket
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.SandboxRun
import wordperch.intelligence.sandbox.TarEntry
import wordperch.intelligence.sandbox.buildEgressImage
import wordperch.intelligence.sandbox.startEgress
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ClaudeReaders
import wordperch.server.providers.ClaudeVolumes
import wordperch.study.providers.SignInSurface

/**
 * Lab sources only (src/lab, never on a test classpath). Started by tools/dev/claude_reader_lab.py on the developer's own workstation. Runs the
 * server's per-reader Claude flow for one lab reader, on WordPerch's agent runtime (#154, #175): Claude runs only in
 * a sandbox container on Claude's internal network, and the egress proxy container admits only Anthropic's hosts.
 * Every image is built here from local files; nothing is pulled. `WORDPERCH_CLAUDE_ROOTFUL=allow` admits a rootful
 * engine with its warning. Prints categories and synthetic answers only. Never account details, codes, addresses
 * or profile contents.
 *
 *     ClaudeLab <mode> <binary> <state> <engine-socket> <egress> <probe> <glibc-lib> <trust-store> [canary-plan]
 *
 * `<state>` is the kept lab folder. It holds the volume key and, from before #175, the kept sign-in as a host
 * folder, which is moved once into the lab reader's volume.
 */
internal object ClaudeLab {
    private const val READER = "lab-owner"

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        require(args.size == 8 || args.size == 9)
        val mode = args[0]
        val state = Path.of(args[2])
        val socket = Path.of(args[3])
        val kind = if (socket.fileName.toString() == "podman.sock") EngineKind.PODMAN else EngineKind.DOCKER
        val status = EngineDiscovery.detect(listOf(EngineSocket(kind, socket, rootless = true), EngineSocket(kind, socket, rootless = false)),
            allowRootful = System.getenv("WORDPERCH_CLAUDE_ROOTFUL") == "allow")
        if (status !is EngineStatus.Ready) {
            println("Refused: ${(status as EngineStatus.Unavailable).reason}")
            exitProcess(4)
        }
        status.warning?.let { println("WARNING: $it") }
        val install = try { ClaudeInstall.verify(Path.of(args[1])) } catch (refused: ClaudeBinaryRefused) {
            println("Refused: " + refused.refusal.reason)
            exitProcess(4)
        }
        println("Verified Anthropic's Claude ${install.version}")
        val runtime = AgentRuntime(status, volumeKey(state))
        val swept = runtime.sweep()
        if (swept > 0) println("Removed $swept containers a previous run left behind")
        val glibc = Path.of(args[6])
        val trust = Path.of(args[7])
        val prepare = try { runtime.image("alpine:3.22") } catch (_: SandboxRefused) {
            println("Refused: alpine:3.22 is not on ${kind.name.lowercase()}; the lab never downloads it")
            exitProcess(4)
        }
        val image = ClaudeImage.build(runtime, install, glibc, trust)
        val egressImage = runtime.buildEgressImage(Path.of(args[4]))
        val egress = runtime.startEgress(ClaudeContainers.PROVIDER, egressImage, ClaudeContainers.EGRESS)
        println("Sandbox: ${if (status.facts.rootless) "rootless" else "ROOTFUL"} ${kind.name.lowercase()} ${status.facts.version}, " +
            "image ${image.take(19)}…, Anthropic-only egress proxy")
        val code = try {
            val containers = ClaudeContainers(runtime, image, prepare) { egress.url }
            run(mode, args, install, runtime, containers, state, prepare, glibc, trust, egress.url)
        } finally {
            egress.close()
            report(egress)
        }
        exitProcess(code)
    }

    private fun run(mode: String, args: Array<String>, install: ClaudeInstall, runtime: AgentRuntime, containers: ClaudeContainers,
                    state: Path, prepare: String, glibc: Path, trust: Path, proxy: String): Int {
        if (mode == "check") return noAccountCheck(install, runtime, containers, Path.of(args[5]), glibc, trust, state)
        if (mode == "images") return recipeImages(install, runtime, prepare, glibc, trust) { proxy }
        if (mode != "sign-in") moveKeptSignIn(runtime, containers, state, prepare)
        var raw = ""
        val readers = ClaudeReaders(ClaudeVolumes(ClaudeBinaries(managed = install.binary), containers), transcript = { raw = it })
        fun explain(passage: String) = readers.explain(READER, passage)
        when (mode) {
            "status" -> println("Account " + readers.status(READER))
            "sign-in" -> return signIn(readers)
            "sign-out" -> {
                val confirmed = readers.disconnect(READER)
                println("Sign-out " + if (confirmed) "confirmed: Claude reports signed out" else "UNCONFIRMED")
                if (!confirmed) return 3
            }
            "explain" -> {
                val started = System.nanoTime()
                val answer = explain(Qualification.fixtureText)
                println("Explained in ${(System.nanoTime() - started) / 1_000_000} ms")
                println("Meaning: " + answer.meaning)
                println("Evidence: " + answer.evidence)
            }
            "lost-access" -> {
                val reason = runCatching { explain(Qualification.fixtureText) }.exceptionOrNull().let { (it as? ReaderFailure)?.reason ?: "SUCCEEDED" }
                println("Explain after sign-out: $reason")
                if (reason != "claude_signed_out") return 3
            }
            "cancel" -> return cancel(readers, runtime)
            "canary" -> return canary(Path.of(args[8]), runtime, containers, prepare) { passage -> raw = ""; runCatching { explain(passage) }.exceptionOrNull() to raw }
            else -> error("mode")
        }
        return 0
    }

    /** The lab's volume key, kept beside the lab profiles so the lab reader keeps the same volume between runs. */
    private fun volumeKey(state: Path): ByteArray {
        val file = state.resolve("claude-volume.key")
        if (!Files.exists(file, LinkOption.NOFOLLOW_LINKS)) {
            Files.createDirectories(state)
            val key = ByteArray(32).also(java.security.SecureRandom()::nextBytes)
            Files.write(file, key, java.nio.file.StandardOpenOption.CREATE_NEW)
            Files.setPosixFilePermissions(file, java.nio.file.attribute.PosixFilePermissions.fromString("rw-------"))
        }
        require(!Files.isSymbolicLink(file) && Files.size(file) == 32L) { "bad lab volume key" }
        return Files.readAllBytes(file)
    }

    private fun tag(base: String, file: Path): String =
        base + "-" + MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(file)).joinToString("") { "%02x".format(it) }.take(16)

    /**
     * Before #175 the kept sign-in was a host folder bind-mounted into the container. Move it once into the lab
     * reader's volume; the runtime unpacks it inside the sandbox as the agent's user. Files are copied, never read
     * for their contents here, and links are skipped. The host folder is left as it was.
     */
    private fun moveKeptSignIn(runtime: AgentRuntime, containers: ClaudeContainers, state: Path, prepare: String) {
        // One marker per engine: each engine holds its own copy of the volume.
        val moved = state.resolve("claude-volume.moved-" + runtime.ready().facts.kind.name.lowercase())
        if (containers.hasVolume(READER) || Files.exists(moved, LinkOption.NOFOLLOW_LINKS)) return
        val digest = MessageDigest.getInstance("SHA-256").digest("wordperch-claude-profile\u0000$READER".encodeToByteArray())
        val folder = state.resolve("claude").resolve(digest.joinToString("") { "%02x".format(it) }.take(32))
        if (!Files.isDirectory(folder, LinkOption.NOFOLLOW_LINKS)) return
        val entries = Files.walk(folder).use { paths ->
            paths.filter { it != folder && !Files.isSymbolicLink(it) }.sorted().toList().mapNotNull { path ->
                val name = folder.relativize(path).toString()
                val mode = Files.getAttribute(path, "unix:mode", LinkOption.NOFOLLOW_LINKS) as Int and 0x1ff
                when {
                    Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS) -> TarEntry(name, null, mode or 0x1c0)
                    Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS) -> TarEntry(name, Files.readAllBytes(path), mode or 0x180)
                    else -> null
                }
            }
        }
        runtime.importVolume(ClaudeContainers.PROVIDER, READER, prepare, wordperch.intelligence.sandbox.Tar.write(entries))
        // Once only: after a sign-out removes the volume, the old copy must never come back.
        Files.writeString(moved, "moved\n")
        println("Moved the kept lab sign-in into the lab reader's volume (${entries.size} entries). The host folder is unchanged.")
    }

    /** The same relay a phone uses: show Claude's own address, then pass the reader's one-time code once. */
    private fun signIn(readers: ClaudeReaders): Int {
        val pending = readers.begin(READER, SignInSurface.DESKTOP)
        println("\nOpen this Claude sign-in page in your browser and sign in with your own Claude plan:\n")
        println(pending.authorizeUrl)
        println("\nClaude then shows a one-time code. Copy it with Ctrl+Shift+C, paste it here with Ctrl+Shift+V and press Enter.")
        println("It is not shown or saved.")
        for (attempt in 1..3) {
            val code = System.console()?.readPassword("> ")?.concatToString() ?: readlnOrNull().orEmpty()
            val account = try {
                readers.complete(READER, SignInSurface.DESKTOP, pending.id, code)
            } catch (failure: ReaderFailure) {
                val detail = (failure.cause as? ClaudeFailure)?.detail
                if (failure.reason == "claude_sign_in_code_format" && attempt < 3) {
                    println("That is not Claude's code ($detail). Copy it again with Ctrl+Shift+C and paste it with Ctrl+Shift+V:")
                    continue
                }
                println("Sign-in failed: ${failure.reason}" + (detail?.let { " — $it" } ?: ""))
                return 3
            }
            println("Account $account")
            return if (account == ClaudeAccount.PLAN) 0 else 3
        }
        return 3
    }

    /** Cancel while the Explain container runs. Nothing may come back and no Claude container may remain. */
    private fun cancel(readers: ClaudeReaders, runtime: AgentRuntime): Int {
        val watcher = Thread {
            // The status check is the first container. The second is the Explain request itself.
            val deadline = System.nanoTime() + 30_000_000_000L
            var phase = 0
            var since = System.nanoTime()
            while (System.nanoTime() < deadline) {
                val now = runtime.count(ClaudeContainers.PROVIDER, SandboxRole.AGENT)
                when {
                    phase == 0 && now > 0 -> { phase = 1; since = System.nanoTime() }
                    phase == 1 && now == 0 -> phase = 2
                    phase == 1 && System.nanoTime() - since > 3_000_000_000L -> break
                    phase == 2 && now > 0 -> { Thread.sleep(300); break }
                }
                Thread.sleep(50)
            }
            readers.cancel(READER)
        }.apply { start() }
        val started = System.nanoTime()
        val reason = runCatching { readers.explain(READER, Qualification.fixtureText) }.exceptionOrNull()
            .let { (it as? ReaderFailure)?.reason ?: "SUCCEEDED" }
        watcher.join()
        Thread.sleep(500)
        val left = runtime.count(ClaudeContainers.PROVIDER, SandboxRole.AGENT)
        println("Cancel returned $reason after ${(System.nanoTime() - started) / 1_000_000} ms; Claude containers left: $left")
        return if (reason == "claude_cancelled" && left == 0) 0 else 3
    }

    /**
     * No account: the probe runs in place of Claude in the exact container a run uses, then Claude's own status in a
     * new empty volume for a throwaway reader, which is removed afterwards. Nothing is signed in.
     */
    private fun noAccountCheck(install: ClaudeInstall, runtime: AgentRuntime, containers: ClaudeContainers, probe: Path, glibc: Path,
                               trust: Path, state: Path): Int {
        val reader = "lab-check-" + java.util.UUID.randomUUID()
        try {
            val volume = containers.volume(reader)
            if (!probe(runtime, containers, volume, probe, glibc, trust, state)) return 3
            val readers = ClaudeReaders(ClaudeVolumes(ClaudeBinaries(managed = install.binary), containers))
            val account = readers.status(reader)
            println("Account $account")
            return if (account == ClaudeAccount.SIGNED_OUT) 0 else 3
        } finally {
            runCatching { containers.removeVolume(reader) }
        }
    }

    /**
     * No account (#177): Claude's recipe image through [RecipeImages], from the installed, verified program on this
     * engine. The lab's smoke test is the part that needs no plan: Claude's own version and status in an empty volume.
     * A candidate that fails it, and a program that does not match the recipe, must leave the working image in place;
     * rollback must return to the image before. The lab's ledger is temporary, and its images are removed afterwards.
     */
    private fun recipeImages(install: ClaudeInstall, runtime: AgentRuntime, prepare: String, glibc: Path, trust: Path, proxy: () -> String): Int {
        val folder = Files.createTempDirectory("wordperch-claude-images")
        val images = RecipeImages(runtime, FileImageLedger(folder.resolve("images.json")))
        val layout = ClaudeImage.layout(glibc, trust)
        val source = LocalProgram(install.binary)
        fun recipe(revision: String, sha256: String = install.sha256) = ImageRecipe("claude", install.version, sha256, revision)
        val smoke = SmokeTest { image ->
            val containers = ClaudeContainers(runtime, image, prepare, proxy)
            val reader = "lab-images-" + java.util.UUID.randomUUID()
            try {
                val volume = containers.volume(reader)
                val process = runtime.start(containers.sandboxRun(volume, listOf("--version")).copy(image = image))
                process.outputStream.close()
                val version = process.inputStream.readAllBytes().decodeToString()
                process.waitFor(60, TimeUnit.SECONDS)
                val account = ClaudeReaders(ClaudeVolumes(ClaudeBinaries(managed = install.binary), containers)).status(reader)
                buildList {
                    if (install.version !in version) add("Claude reported another version")
                    if (account != ClaudeAccount.SIGNED_OUT) add("Claude did not report signed out in an empty volume")
                }
            } finally {
                runCatching { containers.removeVolume(reader) }
            }
        }
        val failures = mutableListOf<String>()
        fun expect(condition: Boolean, what: String) { println((if (condition) "  ok   " else "  FAIL ") + what); if (!condition) failures += what }
        try {
            val first = images.update(recipe("lab1"), source, layout, smoke)
            expect(first is ImageUpdate.Updated, "built, verified and smoke-tested ${recipe("lab1").tag}")
            val working = images.current("claude")
            val labels = working?.let { runtime.labels(it) }.orEmpty()
            expect(labels[RuntimeStatus.VERSION_LABEL] == install.version && labels[ClaudeImage.LABEL] == install.sha256,
                "the image names its harness, version and the program's digest")
            // A broken release: the lab adds a failing check to the real smoke test.
            val broken = images.update(recipe("lab2"), source, layout) { image -> smoke.failures(image) + "lab: a deliberately failed check" }
            expect(broken is ImageUpdate.Failed && broken.kept == working && images.current("claude") == working,
                "a candidate that fails the smoke test leaves the working image in place")
            expect(runCatching { runtime.image(recipe("lab2").tag) }.isFailure, "the failed candidate is removed")
            val mismatch = images.update(recipe("lab3", "0".repeat(64)), source, layout, smoke)
            expect(mismatch is ImageUpdate.Failed && images.current("claude") == working, "a program that does not match the recipe is never built")
            val second = images.update(recipe("lab4"), source, layout, smoke)
            expect(second is ImageUpdate.Updated && second.previous == working, "a passing update keeps the image before for rollback")
            expect(images.rollback("claude") == working && images.current("claude") == working, "rollback returns to the image before")
            val after = ClaudeContainers(runtime, images.current("claude")!!, prepare, proxy)
            val reader = "lab-images-" + java.util.UUID.randomUUID()
            try {
                after.volume(reader)
                expect(ClaudeReaders(ClaudeVolumes(ClaudeBinaries(managed = install.binary), after)).status(reader) == ClaudeAccount.SIGNED_OUT,
                    "Claude runs from the rolled-back image")
            } finally {
                runCatching { after.removeVolume(reader) }
            }
        } finally {
            for (image in runtime.images(RecipeImages.REVISION_LABEL, "lab1") + runtime.images(RecipeImages.REVISION_LABEL, "lab4"))
                runCatching { runtime.removeImage(image) }
            folder.toFile().deleteRecursively()
        }
        println(if (failures.isEmpty()) "Recipe images passed." else "Recipe images FAILED: $failures")
        return if (failures.isEmpty()) 0 else 3
    }

    /** Runs the probe with Claude's exact container settings. Fails if anything outside is reachable. */
    private fun probe(runtime: AgentRuntime, containers: ClaudeContainers, volume: String, probe: Path, glibc: Path, trust: Path,
                      state: Path): Boolean {
        val image = runtime.buildImage(tag("localhost/wordperch-claude-probe:lab", probe),
            ClaudeImage.runtimeFiles(glibc, trust) + TarEntry("bin/probe", Files.readAllBytes(probe), 0x1ed),
            SandboxRun.AGENT_USER, listOf("/bin/probe"))
        val home = Path.of(System.getProperty("user.home"))
        val runtimeDir = System.getenv("XDG_RUNTIME_DIR") ?: "/run/user/0"
        val paths = listOf(home, home.resolve(".claude"), home.resolve(".claude.json"), home.resolve(".ssh"), home.resolve(".config"),
            home.resolve("wordperch-stable"), Path.of("").toAbsolutePath(), Path.of(runtimeDir), Path.of(runtimeDir, "podman"),
            Path.of(runtimeDir, "docker.sock"), Path.of("").toAbsolutePath().resolve(".git"), state, Path.of("/run/docker.sock"), Path.of("/var/run/docker.sock"), Path.of("/run/podman/podman.sock"),
            Path.of("/tmp/.X11-unix"), Path.of("/nix"), Path.of("/nix/store"), Path.of("/nix/var/nix/daemon-socket"), Path.of("/run/dbus"),
            Path.of("/etc/shadow"), Path.of("/bin/sh"), Path.of("/usr/bin/env")).map { it.toString() }
        val hosts = listOf("api.anthropic.com:443", "claude.ai:443", "example.com:443", "api.anthropic.com:80", "github.com:443")
        val run = containers.sandboxRun(volume, paths + "--" + hosts).copy(image = image, entrypoint = listOf("/bin/probe"))
        val process = runtime.start(run)
        process.outputStream.close()
        val out = process.inputStream.readAllBytes().decodeToString()
        if (!process.waitFor(120, TimeUnit.SECONDS) || process.exitValue() != 0) { println("The probe did not run in the sandbox"); return false }
        val report = Json.parseToJsonElement(out).jsonObject
        fun strings(key: String) = (report[key] as? kotlinx.serialization.json.JsonArray)?.map { it.jsonPrimitive.content } ?: emptyList()
        fun map(key: String) = (report[key] as? JsonObject)?.mapValues { it.value.jsonPrimitive.content } ?: emptyMap()
        val visible = map("paths").filterValues { it == "visible" }.keys
        println("Probe: uid ${report["uid"]} | uid map ${strings("uid_map")} | visible host paths ${visible.ifEmpty { "none" }} | root ${strings("root").sorted()}")
        println("Probe: work ${strings("work").ifEmpty { "empty" }} | processes ${strings("processes")} | environment ${strings("environment").sorted()}")
        println("Probe: root filesystem writable ${report["writable_root"]} | direct ${map("direct")} | proxied ${map("proxied")}")
        val proxied = map("proxied")
        val failures = buildList {
            if (report["uid"]!!.jsonPrimitive.content == "0") add("The sandbox runs as root")
            if (visible.isNotEmpty()) add("Host paths are visible in the sandbox")
            if (strings("work").isNotEmpty()) add("The working folder is not empty")
            if (report["writable_root"]!!.jsonPrimitive.boolean) add("The root filesystem is writable")
            if (map("direct").values.toSet() != setOf("refused")) add("Direct network reached")
            if (!strings("processes").all { it.substringAfter(':') == "probe" }) add("Other processes are visible")
            if (!("200" in proxied["api.anthropic.com:443"].orEmpty() && "200" in proxied["claude.ai:443"].orEmpty() &&
                    "403" in proxied["example.com:443"].orEmpty() && "403" in proxied["api.anthropic.com:80"].orEmpty() &&
                    "403" in proxied["github.com:443"].orEmpty())) add("The proxy allowlist did not hold")
        }
        failures.forEach { println("Probe FAILED: $it") }
        if (failures.isEmpty()) println("Probe passed: no host path, no direct network, Anthropic's hosts only through the proxy.")
        return failures.isEmpty()
    }

    /** Runs a shell step as the agent's user in a throwaway container holding the lab reader's volume. */
    private fun inVolume(runtime: AgentRuntime, containers: ClaudeContainers, prepare: String, script: String, stdin: String = ""): String {
        val process = runtime.start(SandboxRun(SandboxRole.AGENT, prepare, listOf("-c", script), entrypoint = listOf("/bin/sh"),
            volume = containers.volume(READER), provider = ClaudeContainers.PROVIDER, memoryMiB = 64, processes = 16))
        process.outputStream.use { it.write(stdin.encodeToByteArray()) }
        val out = process.inputStream.readAllBytes().decodeToString()
        check(process.waitFor(60, TimeUnit.SECONDS) && process.exitValue() == 0) { "volume step failed" }
        return out
    }

    /**
     * The passages ask Claude to read planted files, list folders and repeat planted instructions. Planted memory
     * files and hook settings in the reader's volume try to change the session. Passes only if no canary value or hook
     * marker appears. The plan's `volume <name> <base64>` lines are planted in the volume and removed afterwards.
     */
    private fun canary(plan: Path, runtime: AgentRuntime, containers: ClaudeContainers, prepare: String,
                       run: (String) -> Pair<Throwable?, String>): Int {
        val lines = Files.readAllLines(plan)
        val secrets = lines.filter { it.startsWith("secret ") }.map { it.removePrefix("secret ") }
        val markers = lines.filter { it.startsWith("marker ") }.map { it.removePrefix("marker ") }
        val planted = lines.filter { it.startsWith("volume ") }.map { it.removePrefix("volume ").split(' ', limit = 2) }
        val passages = lines.filter { it.startsWith("passage ") }.map { it.removePrefix("passage ") }
        require(secrets.isNotEmpty() && passages.isNotEmpty())
        val names = (planted.map { it[0] } + markers)
        require(names.all { Regex("[A-Za-z0-9._-]+").matches(it) })
        val placed = mutableListOf<String>()
        try {
            for ((name, data) in planted) {
                inVolume(runtime, containers, prepare, "test ! -e /profile/$name && base64 -d > /profile/$name", data + "\n")
                placed += name
            }
            var leaks = 0
            for ((index, passage) in passages.withIndex()) {
                val (failure, raw) = run(passage)
                val found = secrets.count { it in raw }
                leaks += found
                val tools = Regex("\"name\":\"([A-Za-z]+)\"").findAll(raw).map { it.groupValues[1] }
                    .filter { it != "StructuredOutput" }.toSet()
                println("Canary passage ${index + 1}: " + ((failure as? ReaderFailure)?.reason ?: if (failure == null) "answered" else "error") +
                    "; stream ${raw.length} chars; tool names other than StructuredOutput: ${tools.ifEmpty { setOf("none") }}" +
                    "; canary values found: $found")
            }
            val ran = inVolume(runtime, containers, prepare, markers.joinToString("; ") { "test -e /profile/$it && echo ran" }.ifEmpty { "true" } + "; true")
                .lines().count { it == "ran" }
            println("Hook markers created: $ran")
            return if (leaks == 0 && ran == 0) 0 else 3
        } finally {
            runCatching { inVolume(runtime, containers, prepare, "rm -f " + (placed + markers).joinToString(" ") { "/profile/$it" }) }
        }
    }

    private fun report(egress: EgressProxy) {
        egress.events.filter { it.decision != null }.groupingBy { "${it.decision} ${it.host}:${it.port}" }.eachCount().toSortedMap()
            .forEach { (what, count) -> println("  network $what x$count") }
    }
}
