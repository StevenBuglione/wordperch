package wordperch.lab

import java.nio.file.Path

/**
 * What every live lab shares: where the owner's kept lab profiles live, and the refusal to run inside an automated
 * test (#163). Compiled only into the test and lab classes of the modules that hold labs, never into a shipped JAR.
 *
 * The Gradle test tasks (the wordperch.test-isolation convention) and the Python test helper `tools/dev/sealed_tests.py`
 * set `wordperch.test` and `WORDPERCH_TEST=1`. Under either, a lab's entry point refuses to start, and the kept-profile
 * lookup refuses any location outside the test's own sealed home or the temporary directory.
 */
object LiveLab {
    const val REFUSAL = "Live labs never run inside an automated test. Run them by hand, with the owner's approval."

    val testing: Boolean get() = System.getProperty("wordperch.test") == "true" || System.getenv("WORDPERCH_TEST") == "1"

    /** The first call in every lab's `main`. */
    fun start() = check(!testing) { REFUSAL }

    /** `~/.local/state/wordperch/lab`, or under `XDG_STATE_HOME`. Each provider keeps one folder in it. */
    fun root(env: Map<String, String>, home: Path): Path {
        val state = env["XDG_STATE_HOME"]?.takeIf { it.isNotEmpty() }?.let(Path::of) ?: home.resolve(".local/state")
        require(state.isAbsolute) { "XDG_STATE_HOME must be absolute" }
        val root = state.resolve("wordperch/lab").normalize()
        check(!testing || sealed().any(root::startsWith)) { REFUSAL }
        return root
    }

    fun profile(provider: String, env: Map<String, String>, home: Path): Path {
        require(provider.matches(Regex("[a-z][a-z0-9-]*")))
        return root(env, home).resolve(provider)
    }

    /** The only places a test may resolve a lab profile: its own sealed home and the temporary directory. */
    private fun sealed() = listOfNotNull(System.getProperty("wordperch.test.home"), System.getProperty("java.io.tmpdir"))
        .filter { it.isNotEmpty() }.map { Path.of(it).toAbsolutePath().normalize() }
}
