package wordperch.intelligence.sandbox

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import org.junit.Assume.assumeTrue

/**
 * Detection on this computer's standard places (#179), with no socket named. Tests run in a sealed home, so the
 * real home and temporary folder are passed in by the build as `wordperch.test.realHome` and `wordperch.test.realTmp`
 * only for this check. Skipped unless `-Pwordperch.test.detect` says what to expect: `ready`, `none` or `not-running`.
 * It only asks the engine for its version and settings; it starts nothing.
 */
class LiveDetectionTest {
    @Test
    fun detectionOnThisComputerFindsWhatIsExpected() {
        val expected = System.getProperty("wordperch.test.detect").orEmpty()
        assumeTrue("set -Pwordperch.test.detect to check detection on this computer", expected.isNotBlank())
        val system = HostSystem.current()
        val home = System.getProperty("wordperch.test.realHome")
        val tmp = System.getProperty("wordperch.test.realTmp")
        val runtime = System.getProperty("wordperch.test.realRuntime")
        val candidates = EngineDiscovery.standard(system, env = { if (it == "TMPDIR") tmp else if (it == "XDG_RUNTIME_DIR") runtime else null }, home = home)
        val status = EngineDiscovery.detect(candidates, allowRootful = false)
        println("live detection on $system: $status ${(status as? EngineStatus.Ready)?.facts ?: ""}")
        when (expected) {
            "ready" -> assertIs<EngineStatus.Ready>(status)
            "none" -> assertEquals(EngineStatus.Unavailable(EngineDiscovery.NONE), status)
            "not-running" -> assertEquals(EngineStatus.Unavailable(EngineDiscovery.NOT_RUNNING), status)
            else -> error("expected ready, none or not-running")
        }
    }
}
