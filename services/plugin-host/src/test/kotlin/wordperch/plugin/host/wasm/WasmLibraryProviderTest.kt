package wordperch.plugin.host.wasm

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.host.PluginHost
import wordperch.plugin.host.InMemoryPluginStateStore
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.LibraryProviderContract
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

/** The Rust guest of `plugins/wasm-samples/hello-library`, as its build script last wrote it. */
internal val helloLibraryWasm: ByteArray by lazy { File(System.getProperty("wasm.hello-library")).readBytes() }

/** Hello Library, compiled from Rust to WebAssembly, passes the same library contract as the JVM sample (#94). */
class WasmHelloLibraryContractTest : LibraryProviderContract() {
    override fun provider(): LibraryProvider = WasmLibraryProvider(helloLibraryWasm, JsonUpstream(ContractUpstream()))
}

/** The same guest under Chicory's interpreter, which needs no class generation at run time. */
class InterpretedWasmHelloLibraryContractTest : LibraryProviderContract() {
    override fun provider(): LibraryProvider =
        WasmLibraryProvider(helloLibraryWasm, JsonUpstream(ContractUpstream()), WasmLibraryProvider.Engine.INTERPRETED)
}

class WasmLibraryProviderTest {
    @Test fun anUnreachableServiceIsUnavailableAndRepeatsNoCredential() {
        val upstream = ContractUpstream().apply { offline = true }
        val provider = WasmLibraryProvider(helloLibraryWasm, JsonUpstream(upstream))
        val failure = assertFailsWith<LibraryFailure> { runBlocking { provider.account(ReaderLink(ContractLibrary.reader.secret)) } }
        assertEquals(LibraryFailure.UNAVAILABLE, failure.reason)
        assertFalse(ContractLibrary.reader.secret in failure.toString())
    }

    @Test fun theGuestImportsOnlyWhatTheHostGrants() {
        // A module that asks for WASI's fd_write, as a guest built for wasm32-wasip1 would.
        val wasi = "wasi_snapshot_preview1".encodeToByteArray()
        val module = byteArrayOf(0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x04, 0x01, 0x60, 0x00, 0x00) +
            byteArrayOf(0x02, (1 + 1 + wasi.size + 1 + 8 + 2).toByte(), 0x01, wasi.size.toByte()) + wasi +
            byteArrayOf(0x08) + "fd_write".encodeToByteArray() + byteArrayOf(0x00, 0x00)
        val refused = assertFailsWith<IllegalArgumentException> { WasmLibraryProvider(module, JsonUpstream(ContractUpstream())) }
        assertContains(refused.message!!, "wasi_snapshot_preview1.fd_write")
    }

    @Test fun theHelloGuestImportsExactlyTheGrantedFunctions() {
        val imports = com.dylibso.chicory.wasm.Parser.parse(helloLibraryWasm).importSection().stream().map { "${it.module()}.${it.name()}" }.toList()
        assertEquals(WasmLibraryProvider.GRANTED, imports.toSet())
    }

    @Test fun wasmPluginsAreOffUnlessTheHostIsToldOtherwise() {
        val directory = Files.createTempDirectory("wasm-flag")
        try {
            PluginHost(directory, InMemoryPluginStateStore()).use { host ->
                assertFailsWith<IllegalStateException> { host.wasmLibrary(helloLibraryWasm, JsonUpstream(ContractUpstream())) }
            }
            PluginHost(directory, InMemoryPluginStateStore(), options = PluginHost.Options(wasmPlugins = true)).use { host ->
                val provider = host.wasmLibrary(helloLibraryWasm, JsonUpstream(ContractUpstream()))
                assertEquals("ada", runBlocking { provider.account(ReaderLink(ContractLibrary.reader.secret)).name })
            }
        } finally {
            directory.toFile().deleteRecursively()
        }
    }
}
