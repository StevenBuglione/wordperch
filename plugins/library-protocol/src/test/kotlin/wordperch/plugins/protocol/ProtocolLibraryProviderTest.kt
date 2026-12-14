package wordperch.plugins.protocol

import kotlinx.coroutines.runBlocking
import org.junit.AfterClass
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.plugin.testing.library.LibraryProtocolSchema
import wordperch.plugin.testing.library.LibraryProtocolServer
import wordperch.plugin.testing.library.LibraryProviderContract
import java.util.Collections
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The protocol client against the reference server over HTTP, which serves the contract library through
 * [InMemoryLibraryProvider]. The server checks every request and response against the OpenAPI document; a test
 * that causes a violation fails when its provider closes.
 */
private fun overHttp(capabilities: Set<LibraryCapability>, seen: MutableSet<String>): LibraryProvider {
    val server = LibraryProtocolServer(InMemoryLibraryProvider(capabilities))
    val client = try {
        runBlocking { ProtocolLibraryProvider.connect(server.base) }
    } catch (error: Throwable) {
        server.close()
        throw error
    }
    assertEquals(capabilities, client.capabilities, "the client declares exactly what the server lists")
    return object : LibraryProvider by client {
        override fun close() {
            client.close()
            server.close()
            seen += server.operations
            assertTrue(server.violations.isEmpty(), "the exchange broke the protocol:\n" + server.violations.joinToString("\n"))
        }
    }
}

/** With every capability the server can offer... */
class ProtocolLibraryProviderTest : LibraryProviderContract() {
    override fun provider() = overHttp(InMemoryLibraryProvider().capabilities, seen)

    companion object {
        private val seen: MutableSet<String> = Collections.synchronizedSet(HashSet())

        /** The suite reaches every operation the protocol defines, so each one's traffic was checked. */
        @JvmStatic @AfterClass fun everyOperationWasExercised() {
            assertEquals(LibraryProtocolSchema().operations.map { it.id }.sorted(), seen.sorted())
        }
    }
}

/** ...and with none, when every optional operation fails as unsupported without a request. */
class MinimalProtocolLibraryProviderTest : LibraryProviderContract() {
    override fun provider() = overHttp(emptySet(), Collections.synchronizedSet(HashSet()))
}
