package wordperch.client

import java.net.URLClassLoader
import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.study.ModelOption

/**
 * The capability rules hold whichever class the JVM loads first. `InferencePath`'s entries read a value from
 * `Capabilities.kt`, so loading the enum first initializes that file partway through the enum's own setup. In a test
 * run the order depends on which test touches which class first, so each order is checked in a fresh class loader.
 */
class CapabilitiesInitTest {
    private fun fresh() = URLClassLoader(
        listOf(ModelOption::class.java, Unit::class.java, kotlinx.serialization.KSerializer::class.java)
            .map { it.protectionDomain.codeSource.location }.distinct().toTypedArray(),
        ClassLoader.getPlatformClassLoader(),
    )

    private fun accountSupported(first: String): Boolean = fresh().use { loader ->
        Class.forName(first, true, loader)
        val option = Class.forName("wordperch.study.ModelOption", true, loader)
        val account = option.getConstructor(String::class.java, String::class.java, String::class.java, String::class.java,
            List::class.java, String::class.java, String::class.java)
            .newInstance("account:openrouter", "synthetic/reader-1", "OpenRouter", "openrouter", listOf("explain"), "ready", "personal-credits")
        Class.forName("wordperch.study.providers.CapabilitiesKt", true, loader)
            .getMethod("supportsAccount", option, String::class.java).invoke(null, account, "explain") as Boolean
    }

    @Test fun anAccountOptionIsSupportedWhicheverClassLoadsFirst() {
        assertEquals(true, accountSupported("wordperch.study.providers.InferencePath"), "the enum first")
        assertEquals(true, accountSupported("wordperch.study.providers.CapabilitiesKt"), "the rules first")
    }
}
