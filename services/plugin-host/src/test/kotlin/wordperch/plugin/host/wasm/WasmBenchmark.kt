package wordperch.plugin.host.wasm

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugins.hellolibrary.HelloLibraryProvider
import java.lang.management.ManagementFactory
import kotlin.test.Test

/**
 * Speed and memory of the Wasm guest against the JVM sample, on the same stand-in (#94). Off in the normal suite; run
 * it with `WORDPERCH_WASM_BENCH=1 tools/dev/gradlew :services:plugin-host:test --tests '*WasmBenchmark' --rerun`.
 */
class WasmBenchmark {
    private val threads = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean
    private val reader = ReaderLink(ContractLibrary.reader.secret)
    private val owner = ReaderLink(ContractLibrary.owner.secret)
    private val book = ContractLibrary.visible(ContractLibrary.reader).first().books.first().id.toString()

    /** Bytes allocated so far by every live thread: the guest runs on its provider's own thread, not the caller's. */
    private fun allocated(): Long = threads.getThreadAllocatedBytes(threads.allThreadIds).filter { it > 0 }.sum()

    @Test fun compare() {
        if (System.getenv("WORDPERCH_WASM_BENCH") != "1") return
        val rows = mutableListOf<String>()
        fun start(name: String, make: () -> LibraryProvider): LibraryProvider {
            val before = System.nanoTime()
            val p = make()
            runBlocking { p.account(reader) }
            rows += "| $name | first call ready | %.1f ms |".format((System.nanoTime() - before) / 1e6)
            return p
        }
        val jvm = start("JVM") { HelloLibraryProvider(ContractUpstream()) }
        val compiled = start("Wasm compiled") { WasmLibraryProvider(helloLibraryWasm, JsonUpstream(ContractUpstream())) }
        val interpreted = start("Wasm interpreted") {
            WasmLibraryProvider(helloLibraryWasm, JsonUpstream(ContractUpstream()), WasmLibraryProvider.Engine.INTERPRETED)
        }
        val ops: List<Pair<String, suspend (LibraryProvider) -> Unit>> = listOf(
            "account" to { p -> p.account(reader) },
            "catalog page" to { p -> p.catalog(owner, PageRequest(1, 50)) },
            "books" to { p -> p.books(reader, "10") },
            "search" to { p -> p.search(owner, "lantern") },
            "content (one EPUB)" to { p -> var n = 0L; p.content(reader, book, Long.MAX_VALUE) { _, _, len -> n += len } },
        )
        for ((label, op) in ops) for ((name, p) in listOf("JVM" to jvm, "Wasm compiled" to compiled, "Wasm interpreted" to interpreted)) {
            runBlocking { repeat(WARMUP) { op(p) } }
            val bytes = allocated()
            val before = System.nanoTime()
            runBlocking { repeat(RUNS) { op(p) } }
            val micros = (System.nanoTime() - before) / 1e3 / RUNS
            val allocated = (allocated() - bytes) / RUNS
            rows += "| $name | $label | %.1f µs, %.1f KiB allocated |".format(micros, allocated / 1024.0)
        }
        rows += "| Wasm compiled | guest linear memory | ${compiled.let { (it as WasmLibraryProvider).memoryBytes / 1024 }} KiB |"
        rows += "| Wasm interpreted | guest linear memory | ${(interpreted as WasmLibraryProvider).memoryBytes / 1024} KiB |"
        rows += "| Guest | module size | ${helloLibraryWasm.size / 1024} KiB |"
        println(rows.joinToString("\n", prefix = "WASM-BENCH\n"))
        listOf(jvm, compiled, interpreted).forEach { it.close() }
    }

    private companion object {
        const val WARMUP = 300
        const val RUNS = 1000
    }
}
