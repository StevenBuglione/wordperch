package wordperch.plugins.protocol

import kotlinx.coroutines.runBlocking
import org.junit.Assume.assumeTrue
import org.junit.BeforeClass
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.testing.library.LibraryProviderContract
import java.net.URI

/**
 * The conformance suite against a library server of your own, seeded with the contract library. It runs only when
 * Gradle is given the server's base URL:
 *
 *     tools/dev/gradlew :plugins:library-protocol:test --tests '*ExternalServerConformanceTest' -PlibraryUrl=http://127.0.0.1:8080/wordperch-library
 *
 * See docs/v2.0/platform/library-protocol.md#conformance for what the server must hold.
 */
class ExternalServerConformanceTest : LibraryProviderContract() {
    override fun provider(): LibraryProvider = runBlocking { ProtocolLibraryProvider.connect(URI(url!!)) }

    companion object {
        private val url: String? = System.getProperty("wordperch.library.url")?.takeIf { it.isNotBlank() }

        @JvmStatic @BeforeClass fun needsAServer() = assumeTrue("set -PlibraryUrl to run the suite against your server", url != null)
    }
}
