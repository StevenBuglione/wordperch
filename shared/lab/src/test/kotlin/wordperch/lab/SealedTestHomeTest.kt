package wordperch.lab

import java.io.File
import java.nio.file.Files
import java.nio.file.Path
import java.util.zip.ZipFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Fails if this test JVM could reach the owner's real AI sign-ins (#163): the kept lab profiles under
 * `~/.local/state/wordperch/lab`, the provider CLIs' `~/.claude` and `~/.codex`, their keys, or the desktop keyring.
 * The wordperch.test-isolation convention gives every Gradle test task a fresh home under build/test-home. The live labs
 * themselves live in the `lab` source set (wordperch.lab convention), which the tests never compile or load (#168).
 */
class SealedTestHomeTest {
    private val home = Path.of(System.getProperty("user.home")).toAbsolutePath().normalize()

    /** The account's real home, as the password database gives it. Java reads the same entry when nothing overrides it. */
    private val real: Path? = run {
        val probe = Files.createTempFile("wordperch-owner", ".probe")
        val uid = try { Files.getAttribute(probe, "unix:uid").toString() } finally { Files.delete(probe) }
        File("/etc/passwd").takeIf { it.canRead() }?.readLines()?.map { it.split(':') }
            ?.firstOrNull { it.size >= 6 && it[2] == uid }?.get(5)?.let { Path.of(it).toAbsolutePath().normalize() }
    }

    @Test fun theTestRunsInItsOwnHomeUnderTheBuildDirectory() {
        assertEquals("true", System.getProperty("wordperch.test"))
        assertEquals("1", System.getenv("WORDPERCH_TEST"))
        assertEquals(home, Path.of(System.getProperty("wordperch.test.home")).normalize())
        assertEquals(home, Path.of(System.getenv("HOME")).normalize())
        assertTrue(home.toString().contains("/build/test-home/"), "Home is $home")
        for (variable in listOf("XDG_STATE_HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR")) {
            assertTrue(Path.of(System.getenv(variable)).normalize().startsWith(home), variable)
        }
    }

    @Test fun theRealLabProfilesAndProviderLoginsAreOutOfReach() {
        val env = System.getenv()
        val reachable = listOf(
            home.resolve(".claude"), home.resolve(".codex"), home.resolve(".gemini"), home.resolve(".config"),
            LiveLab.root(env, home), Path.of(env.getValue("XDG_STATE_HOME"), "wordperch/lab"), Path.of(env.getValue("XDG_CONFIG_HOME")),
        ).map { it.toAbsolutePath().normalize() }
        for (path in reachable) assertTrue(path.startsWith(home), "$path")
        val owner = real ?: return
        assertNotEquals(owner, home)
        for (path in listOf(".local/state/wordperch/lab", ".claude", ".codex", ".gemini", ".config").map(owner::resolve)) {
            assertTrue(!path.startsWith(home) && path !in reachable, "$path")
        }
    }

    @Test fun noProviderKeyProfileOverrideOrKeyringIsInherited() {
        for (name in listOf("CODEX_HOME", "CLAUDE_CONFIG_DIR", "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "OPENROUTER_API_KEY",
            "GEMINI_API_KEY", "GOOGLE_API_KEY", "DBUS_SESSION_BUS_ADDRESS")) assertNull(System.getenv(name), name)
        val keys = System.getenv().keys.filter { it.endsWith("_API_KEY") || it.endsWith("_AUTH_TOKEN") || it.endsWith("_OAUTH_TOKEN") }
        assertEquals(emptyList(), keys)
    }

    @Test fun noLiveLabIsOnTheTestClasspath() {
        val lab = Regex("""wordperch/(?!lab/).*Lab(Kt)?(\$[^/]*)?\.class""")
        val found = mutableListOf<String>()
        for (entry in System.getProperty("java.class.path").split(File.pathSeparator).map(::File)) {
            assertTrue("/classes/kotlin/lab" !in entry.invariantSeparatorsPath, "$entry")
            when {
                entry.isDirectory -> entry.walkTopDown().filter { it.isFile }
                    .map { it.relativeTo(entry).invariantSeparatorsPath }.filterTo(found) { lab.matches(it) }
                entry.isFile && entry.name.endsWith(".jar") && "/build/" in entry.invariantSeparatorsPath ->
                    ZipFile(entry).use { jar -> jar.entries().asSequence().map { it.name }.filterTo(found) { lab.matches(it) } }
            }
        }
        assertEquals(emptyList(), found)
    }

    @Test fun labsRefuseToStartAndTheKeptProfileLookupRefusesTheRealHome() {
        assertEquals(LiveLab.REFUSAL, assertFailsWith<IllegalStateException> { LiveLab.start() }.message)
        val owner = real ?: Path.of("/home/owner")
        assertFailsWith<IllegalStateException> { LiveLab.root(emptyMap(), owner) }
        assertFailsWith<IllegalStateException> { LiveLab.profile("codex", mapOf("XDG_STATE_HOME" to "$owner/.local/state"), home) }
        // A test's own sealed home and temporary folders stay usable for synthetic lab profiles.
        assertTrue(LiveLab.root(emptyMap(), home).startsWith(home))
        val scratch = Files.createTempDirectory("lab-state")
        assertEquals(scratch.resolve("wordperch/lab/openrouter"), LiveLab.profile("openrouter", mapOf("XDG_STATE_HOME" to "$scratch"), home))
        Files.delete(scratch)
    }
}
