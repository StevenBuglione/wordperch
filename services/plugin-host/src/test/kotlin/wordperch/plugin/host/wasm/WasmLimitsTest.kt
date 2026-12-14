package wordperch.plugin.host.wasm

import com.dylibso.chicory.runtime.ChicoryInterruptedException
import com.dylibso.chicory.wasm.Parser
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractLibrary
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds

/** The limits a guest runs under (#94): memory, time and cancellation, on both of Chicory's engines. */
class WasmLimitsTest {
    private val header = byteArrayOf(0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00)

    /** `(func (export "spin") (loop (br 0)))`: a guest that never returns. */
    private val spin = header + byteArrayOf(
        0x01, 0x04, 0x01, 0x60, 0x00, 0x00,
        0x03, 0x02, 0x01, 0x00,
        0x07, 0x08, 0x01, 0x04, 's'.code.toByte(), 'p'.code.toByte(), 'i'.code.toByte(), 'n'.code.toByte(), 0x00, 0x00,
        0x0a, 0x09, 0x01, 0x07, 0x00, 0x03, 0x40, 0x0c, 0x00, 0x0b, 0x0b,
    )

    /** `(memory 1) (func (export "grow") (result i32) (memory.grow (i32.const 10)))`, with no maximum of its own. */
    private val grow = header + byteArrayOf(
        0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f,
        0x03, 0x02, 0x01, 0x00,
        0x05, 0x03, 0x01, 0x00, 0x01,
        0x07, 0x08, 0x01, 0x04, 'g'.code.toByte(), 'r'.code.toByte(), 'o'.code.toByte(), 'w'.code.toByte(), 0x00, 0x00,
        0x0a, 0x08, 0x01, 0x06, 0x00, 0x41, 0x0a, 0x40, 0x00, 0x0b,
    )

    @Test fun memoryStopsAtTheHostsCapWhateverTheGuestDeclares() {
        for (engine in WasmLibraryProvider.Engine.entries) {
            val capped = WasmLibraryProvider.builder(Parser.parse(grow), engine, maxMemoryPages = 4).build()
            assertEquals(-1, capped.export("grow").apply()[0].toInt(), "$engine")
            val roomy = WasmLibraryProvider.builder(Parser.parse(grow), engine, maxMemoryPages = 64).build()
            assertEquals(1, roomy.export("grow").apply()[0].toInt(), "$engine")
        }
    }

    @Test fun aGuestThatNeverReturnsStopsWhenItsThreadIsInterrupted() {
        for (engine in WasmLibraryProvider.Engine.entries) {
            val instance = WasmLibraryProvider.builder(Parser.parse(spin), engine, maxMemoryPages = 1).build()
            val runner = Executors.newSingleThreadExecutor()
            val running = runner.submit { instance.export("spin").apply() }
            Thread.sleep(100)
            running.cancel(true)
            runner.shutdown()
            assertTrue(runner.awaitTermination(5, TimeUnit.SECONDS), "$engine kept running after the interrupt")
        }
        assertTrue(ChicoryInterruptedException::class.java.name.isNotEmpty())
    }

    @Test fun aCallPastItsTimeIsUnavailableAndTheNextCallGetsAFreshGuest() {
        val slow = object : WasmUpstream {
            val inner = JsonUpstream(ContractUpstream())
            @Volatile var stall = true
            override suspend fun call(op: String, input: JsonObject): JsonElement {
                if (stall && op == "series") delay(10_000)
                return inner.call(op, input)
            }
            override fun open(account: JsonObject, book: String) = inner.open(account, book)
        }
        val provider = WasmLibraryProvider(helloLibraryWasm, slow, limits = WasmLibraryProvider.Limits(callTimeout = 300.milliseconds))
        val reader = ReaderLink(ContractLibrary.reader.secret)
        val started = System.nanoTime()
        val failure = assertFailsWith<LibraryFailure> { runBlocking { provider.search(reader, "lantern") } }
        assertEquals(LibraryFailure.UNAVAILABLE, failure.reason)
        assertTrue((System.nanoTime() - started) / 1_000_000 < 3_000)
        slow.stall = false
        assertEquals("ada", runBlocking { provider.account(reader).name })
        assertTrue(runBlocking { provider.search(reader, "lantern") }.isNotEmpty())
        provider.close()
    }
}
