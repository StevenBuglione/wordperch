package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.Path
import kotlin.io.path.extension
import kotlin.io.path.invariantSeparatorsPathString
import kotlin.io.path.readText
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * No AI agent program can start outside the sandbox (#154, owner rule of December 13, 2026). The server, the shared
 * modules and every plugin start no host process at all: their main sources hold no process launcher. So for every
 * provider, built in or plugin, the only way to run a program is a container through the agent runtime, whose gate
 * refuses a weakened sandbox ([wordperch.intelligence.sandbox.SandboxTest]) and which has no host-process fallback.
 */
class NoHostProcessTest {
    private val root = Path(System.getProperty("wordperch.projectRoot"))
    private val launchers = Regex("""\bProcessBuilder\b|Runtime\.getRuntime\(\)\s*\.\s*exec|\bProcessHandle\b.*\bstart\b|\bjava\.lang\.Process\b""")

    private fun mainSources(): List<Path> = listOf("services", "shared", "plugins").flatMap { top ->
        Files.walk(root.resolve(top)).use { paths ->
            paths.filter { Files.isRegularFile(it) && it.extension in setOf("kt", "java") }
                .filter { path ->
                    val text = root.relativize(path).invariantSeparatorsPathString
                    "/src/" in text && "/build/" !in text && "/src/test/" !in text && "/src/testFixtures/" !in text &&
                        "/src/lab/" !in text && !Regex("/src/\\w*Test/").containsMatchIn(text)
                }
                .toList()
        }
    }

    @Test fun noServerSharedOrPluginCodeStartsAHostProcess() {
        val sources = mainSources()
        assertTrue(sources.size > 100, "found the main sources (${sources.size})")
        assertTrue(sources.any { it.endsWith("AgentRuntime.kt") } && sources.any { it.endsWith("Claude.kt") })
        val offenders = sources.filter { launchers.containsMatchIn(it.readText()) }.map { root.relativize(it).invariantSeparatorsPathString }
        assertEquals(emptyList(), offenders, "a host process launcher outside tests and labs")
    }
}
