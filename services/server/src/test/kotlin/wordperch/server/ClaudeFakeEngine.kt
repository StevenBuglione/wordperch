package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import wordperch.intelligence.claude.ClaudeSandbox

/** A stand-in Claude run: Claude's own arguments, the variables Claude sees, and a scratch folder for the fake. */
typealias FakeClaude = (List<String>, Map<String, String>, Path) -> Process

/**
 * Answers for the container engine in tests. It reads the real engine command, so every test still goes through the
 * sandbox's arguments. A run reaches [claude] with the arguments after the mounted binary, the `--env` values
 * (with `CLAUDE_CONFIG_DIR` mapped back to the mounted profile) and a fresh scratch folder.
 */
class ClaudeFakeEngine(private val root: Path, private val name: String = "podman", private val claude: () -> FakeClaude) {
    var rootless = true
    val runs = mutableListOf<List<String>>()
    val removed = mutableListOf<String>()

    private fun file(name: String, text: String) = root.resolve(name).also {
        Files.writeString(it, text)
        Files.setPosixFilePermissions(it, PosixFilePermissions.fromString("rwxr-xr-x"))
    }

    private val engine = Files.createDirectories(root.resolve("engine-$name")).let { file("engine-$name/$name", "#!/bin/sh\nexit 9\n") }
    private val relay = file("relay", "#!/bin/sh\nexit 9\n")
    private val network = Files.createDirectories(root.resolve("net"))

    fun sandbox(image: String = "sha256:" + "a".repeat(64), allowRootful: Boolean = false) =
        ClaudeSandbox(engine, image, relay, network, allowRootful, ::start)

    private fun info(): String = when {
        name == "podman" -> rootless.toString()
        rootless -> """["name=seccomp,profile=builtin","name=rootless","name=cgroupns"]"""
        else -> """["name=seccomp,profile=builtin","name=cgroupns"]"""
    }

    private fun start(command: List<String>): Process {
        require(command.first() == engine.toString())
        return when (command[1]) {
            "info" -> ProcessBuilder("echo", info()).start()
            "rm" -> { removed += command.last(); ProcessBuilder("true").start() }
            "run" -> {
                runs += command
                val profile = command.zipWithNext().first { (flag, value) -> flag == "-v" && value.endsWith(":/profile:rw") }
                    .second.removeSuffix(":/profile:rw")
                val env = command.zipWithNext().filter { it.first == "--env" }.associate { it.second.substringBefore('=') to it.second.substringAfter('=') }
                    .toMutableMap().apply { put("CLAUDE_CONFIG_DIR", profile) }
                val binary = command.zipWithNext().first { (flag, value) -> flag == "-v" && value.endsWith(":/opt/claude/claude:ro") }
                    .second.removeSuffix(":/opt/claude/claude:ro")
                val arguments = command.drop(command.indexOf("/opt/claude/claude") + 1)
                claude()(listOf(binary) + arguments, env, Files.createTempDirectory(root, "work"))
            }
            else -> error("unexpected engine command")
        }
    }
}
