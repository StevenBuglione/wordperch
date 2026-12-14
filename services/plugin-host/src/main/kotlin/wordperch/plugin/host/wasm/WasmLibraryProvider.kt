package wordperch.plugin.host.wasm

import com.dylibso.chicory.compiler.MachineFactoryCompiler
import com.dylibso.chicory.runtime.HostFunction
import com.dylibso.chicory.runtime.ImportValues
import com.dylibso.chicory.runtime.Instance
import com.dylibso.chicory.wasm.Parser
import com.dylibso.chicory.wasm.WasmModule
import com.dylibso.chicory.wasm.types.FunctionType
import com.dylibso.chicory.wasm.types.ValType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.BookRef
import wordperch.plugin.api.library.CatalogPage
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.Cover
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryCollection
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryInstallation
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.LibrarySection
import wordperch.plugin.api.library.LinkedAccount
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.Person
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesMetadata
import wordperch.plugin.api.library.SeriesPage
import wordperch.plugin.api.library.SeriesRef
import java.io.IOException
import java.io.InputStream
import java.util.Base64
import com.dylibso.chicory.wasm.types.MemoryLimits
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.cancellation.CancellationException
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

/**
 * The library service a Wasm library guest may ask (#94): the only door out of its sandbox. In a real plugin this is
 * the `network:<host>` grant, narrowed to the one service; here it answers the operations `wit/library.wit` names.
 * Answers are JSON. Throw [IOException] when the service can't be reached.
 */
interface WasmUpstream : AutoCloseable {
    suspend fun call(op: String, input: JsonObject): JsonElement
    /** A book file's bytes, from the start; [call] "file" hands the guest its size and a handle for it. */
    fun open(account: JsonObject, book: String): InputStream?
    override fun close() {}
}

/**
 * A [LibraryProvider] whose logic runs in a WebAssembly guest on Chicory, a WebAssembly runtime written in Java (#94).
 * A spike behind [wordperch.plugin.host.PluginHost.Options.wasmPlugins]: the guest gets no WASI, no clock, no files and
 * no network, only the `wordperch` imports below. Calls are serialized: a Chicory instance runs one call at a time, on
 * the provider's own thread. A call that runs past [Limits.callTimeout], or whose caller is cancelled, is interrupted;
 * a call that traps or is interrupted leaves the instance in an unknown state, so the next call gets a fresh one.
 */
class WasmLibraryProvider(
    module: ByteArray,
    private val upstream: WasmUpstream,
    private val engine: Engine = Engine.COMPILED,
    private val limits: Limits = Limits(),
) : LibraryProvider {
    enum class Engine { INTERPRETED, COMPILED }

    /** What one guest may use. 64 KiB pages: 256 is 16 MiB of linear memory. */
    data class Limits(val maxMemoryPages: Int = 256, val callTimeout: Duration = 10.seconds)

    override val kind = "hello-library-wasm"
    override val capabilities: Set<LibraryCapability> = emptySet()

    private val lock = Mutex()
    private var pending: ByteArray = ByteArray(0)
    private val files = ConcurrentHashMap<Int, InputStream>()
    private val nextFile = AtomicInteger()
    @Volatile private var sink: ContentSink? = null
    private val parsed = parse(module)
    private val runner = Executors.newSingleThreadExecutor { Thread(it, "wasm-$kind").apply { isDaemon = true } }
    @Volatile private var instance: Instance = instantiate()
    @Volatile private var poisoned = false

    private fun instantiate(): Instance = builder(parsed, engine, limits.maxMemoryPages).withImportValues(imports()).build()

    /** The guest's linear memory now, in bytes. */
    val memoryBytes: Int get() = instance.memory().pages() * 65_536

    private fun parse(bytes: ByteArray): WasmModule {
        val module = Parser.parse(bytes)
        // Only the host's own functions may be imported: no WASI, no other module.
        val imported = module.importSection().stream().map { "${it.module()}.${it.name()}" }.toList()
        require(imported.all { it in GRANTED }) { "The guest imports ${imported - GRANTED}." }
        return module
    }

    private fun imports(): ImportValues {
        val i32 = ValType.I32
        val upstreamCall = HostFunction("wordperch", "upstream", FunctionType.of(listOf(i32, i32, i32, i32), listOf(i32))) { inst, args ->
            val op = inst.memory().readString(args[0].toInt(), args[1].toInt())
            val input = inst.memory().readString(args[2].toInt(), args[3].toInt())
            val answer = runBlocking { ask(op, input) }
            pending = answer.toString().encodeToByteArray()
            longArrayOf(pending.size.toLong())
        }
        val take = HostFunction("wordperch", "upstream_take", FunctionType.of(listOf(i32), listOf())) { inst, args ->
            inst.memory().write(args[0].toInt(), pending)
            pending = ByteArray(0)
            null
        }
        val read = HostFunction("wordperch", "read", FunctionType.of(listOf(i32, i32, i32), listOf(i32))) { inst, args ->
            val stream = files[args[0].toInt()] ?: return@HostFunction longArrayOf(-1)
            val buffer = ByteArray(args[2].toInt())
            val got = try { stream.read(buffer) } catch (_: IOException) { return@HostFunction longArrayOf(-1) }
            if (got > 0) inst.memory().write(args[1].toInt(), buffer.copyOf(got))
            longArrayOf(maxOf(got, 0).toLong())
        }
        val write = HostFunction("wordperch", "sink", FunctionType.of(listOf(i32, i32), listOf(i32))) { inst, args ->
            val bytes = inst.memory().readBytes(args[0].toInt(), args[1].toInt())
            val ok = runCatching { runBlocking { sink!!.write(bytes, 0, bytes.size) } }.isSuccess
            longArrayOf(if (ok) 0 else -1)
        }
        return ImportValues.builder().addFunction(upstreamCall, take, read, write).build()
    }

    /** One upstream call for the guest, as JSON; files are opened here and handed over by number. */
    private suspend fun ask(op: String, input: String): JsonObject = try {
        val args = Json.parseToJsonElement(input).jsonObject
        val answer = if (op == "file") {
            val account = args["account"]!!.jsonObject
            val book = args["book"]!!.jsonPrimitive.content
            val described = upstream.call("file", args)
            if (described is JsonNull) JsonNull
            else {
                val stream = upstream.open(account, book) ?: throw IOException("file vanished")
                val handle = nextFile.incrementAndGet().also { files[it] = stream }
                buildJsonObject { put("size", described.jsonObject["size"]!!); put("handle", handle) }
            }
        } else upstream.call(op, args)
        buildJsonObject { put("ok", answer) }
    } catch (_: IOException) {
        buildJsonObject { put("error", "unavailable") }
    } catch (_: RuntimeException) {
        buildJsonObject { put("error", "contract") }
    }

    /**
     * Runs [op] in the guest. Its failure codes become [LibraryFailure]s; a trap is the contract's `upstream_contract`,
     * and a call past the time limit is `upstream_unavailable`.
     */
    private suspend fun call(op: String, input: JsonObject, into: ContentSink? = null): JsonElement = lock.withLock {
        if (poisoned) { instance = instantiate(); poisoned = false }
        val target = instance
        val future = runner.submit<JsonElement> { run(target, op, input, into) }
        // Waits off the caller's thread; a cancelled caller interrupts the wait. The outcome comes back as a value, so
        // coroutines' stack-trace recovery can't rewrap the guest's failure on the way.
        val outcome = try {
            runInterruptible(Dispatchers.IO) {
                try {
                    Result.success(future.get(limits.callTimeout.inWholeMilliseconds, TimeUnit.MILLISECONDS))
                } catch (failed: ExecutionException) {
                    Result.failure(failed.cause ?: failed)
                } catch (late: TimeoutException) {
                    Result.failure(late)
                }
            }
        } catch (cancelled: CancellationException) {
            future.cancel(true)
            poisoned = true
            throw cancelled
        }
        outcome.getOrElse { cause ->
            when {
                cause is TimeoutException -> { future.cancel(true); poisoned = true; throw LibraryFailure(LibraryFailure.UNAVAILABLE) }
                cause is LibraryFailure && cause !is Trapped -> throw cause
                else -> { poisoned = true; throw LibraryFailure(LibraryFailure.CONTRACT) }
            }
        }
    }

    /** A guest that trapped or was interrupted: its instance can't be trusted again. */
    private class Trapped : LibraryFailure(CONTRACT)

    private fun run(instance: Instance, op: String, input: JsonObject, into: ContentSink?): JsonElement {
        sink = into
        return try {
            val memory = instance.memory()
            val alloc = instance.export("wp_alloc")
            val free = instance.export("wp_free")
            val opBytes = op.encodeToByteArray()
            val inBytes = input.toString().encodeToByteArray()
            val opPtr = alloc.apply(opBytes.size.toLong())[0].toInt().also { memory.write(it, opBytes) }
            val inPtr = alloc.apply(inBytes.size.toLong())[0].toInt().also { memory.write(it, inBytes) }
            val packed = try {
                instance.export("wp_call").apply(opPtr.toLong(), opBytes.size.toLong(), inPtr.toLong(), inBytes.size.toLong())[0]
            } catch (trap: RuntimeException) {
                throw Trapped()
            }
            free.apply(opPtr.toLong(), opBytes.size.toLong())
            free.apply(inPtr.toLong(), inBytes.size.toLong())
            val outPtr = (packed ushr 32).toInt()
            val outLen = (packed and 0xffffffffL).toInt()
            val answer = Json.parseToJsonElement(memory.readString(outPtr, outLen)).jsonObject
            free.apply(outPtr.toLong(), outLen.toLong())
            answer["error"]?.let { throw LibraryFailure(it.jsonPrimitive.content) }
            answer["ok"] ?: JsonNull
        } finally {
            sink = null
            files.values.forEach { runCatching { it.close() } }
            files.clear()
        }
    }

    private fun args(link: ReaderLink, vararg pairs: Pair<String, Any?>) = buildJsonObject {
        put("link", link.secret)
        for ((k, v) in pairs) when (v) {
            null -> put(k, JsonNull)
            is String -> put(k, v)
            is Number -> put(k, v)
            is JsonElement -> put(k, v)
            else -> error("unsupported argument")
        }
    }

    override suspend fun installation(owner: ReaderLink) = call("installation", args(owner)).jsonObject.let {
        LibraryInstallation(it.str("installId"), it.str("version")!!, it.bool("administrator"))
    }

    override suspend fun account(link: ReaderLink) = call("account", args(link)).jsonObject.let {
        LinkedAccount(it.str("id")!!, it.str("name")!!, it.str("createdAt")!!, it.bool("canDownload"),
            (it["ageLimit"] as? JsonObject)?.let { a -> AgeLimit(a.int("rating")!!, a.bool("includeUnrated")) })
    }

    override suspend fun libraries(link: ReaderLink) = call("libraries", args(link)).jsonArray.map {
        it.jsonObject.let { o -> LibrarySection(o.str("id")!!, o.str("name")!!) }
    }

    override suspend fun catalog(link: ReaderLink, page: PageRequest) = call("catalog", args(link, "page" to page.page, "size" to page.size)).jsonObject.let {
        CatalogPage(it["rows"]!!.jsonArray.map { r -> r.jsonObject.listing() }, it.bool("hasMore"))
    }

    override suspend fun books(link: ReaderLink, series: String) = call("books", args(link, "series" to series)).jsonArray.map { it.jsonObject.book() }

    override suspend fun readingOrder(link: ReaderLink, series: String) = call("reading-order", args(link, "series" to series)).jsonArray.map {
        it.jsonObject.let { o -> BookRef(o.str("id")!!, o.str("title")) }
    }

    override suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter?): SeriesPage {
        val f = when (filter) {
            null -> JsonNull
            is SeriesFilter.Author -> buildJsonObject { put("kind", "author"); put("id", filter.person) }
            is SeriesFilter.Collection -> buildJsonObject { put("kind", "collection"); put("id", filter.collection) }
        }
        return call("series", args(link, "page" to page.page, "size" to page.size, "filter" to f)).jsonObject.let {
            SeriesPage(it["rows"]!!.jsonArray.map { r -> r.jsonObject.ref() }, it.bool("hasMore"), it.int("total"))
        }
    }

    override suspend fun seriesDetail(link: ReaderLink, series: String) = call("series-detail", args(link, "series" to series)).jsonObject.ref()

    override suspend fun seriesMetadata(link: ReaderLink, series: String) = call("series-metadata", args(link, "series" to series)).jsonObject.let {
        SeriesMetadata(it.str("summary"), it.strings("genres"), it.int("releaseYear"), it.strings("writers"))
    }

    override suspend fun search(link: ReaderLink, query: String) = call("search", args(link, "query" to query)).jsonArray.map { it.jsonObject.ref() }

    override suspend fun authors(link: ReaderLink) = call("authors", args(link)).jsonArray.map { it.jsonObject.let { o -> Person(o.str("id")!!, o.str("name")) } }

    override suspend fun collections(link: ReaderLink) = call("collections", args(link)).jsonArray.map {
        it.jsonObject.let { o -> LibraryCollection(o.str("id")!!, o.str("title"), o.int("itemCount")) }
    }

    override suspend fun cover(link: ReaderLink, series: String, book: String?) = call("cover", args(link, "series" to series, "book" to book)).jsonObject.let {
        Cover(it.str("type")!!, Base64.getDecoder().decode(it.str("bytes")!!))
    }

    override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink) =
        call("content", args(link, "book" to book, "limit" to limit), sink).jsonObject.let {
            ContentReceipt(it.long("bytes")!!, it.str("sha256")!!, it.long("declaredBytes"))
        }

    override suspend fun progress(link: ReaderLink, book: String) = (call("progress", args(link, "book" to book)) as? JsonObject)?.let {
        ProgressLocator(it.str("book")!!, it.int("section"), it.str("anchor"), updatedAt = it.str("updatedAt"))
    }

    override fun close() {
        runner.shutdownNow()
        upstream.close()
    }

    private fun JsonObject.str(key: String) = (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content
    private fun JsonObject.bool(key: String) = (this[key] as? JsonPrimitive)?.booleanOrNull ?: false
    private fun JsonObject.int(key: String) = (this[key] as? JsonPrimitive)?.intOrNull
    private fun JsonObject.long(key: String) = (this[key] as? JsonPrimitive)?.longOrNull
    private fun JsonObject.strings(key: String) = (this[key] as? kotlinx.serialization.json.JsonArray)?.map { it.jsonPrimitive.content } ?: emptyList()

    private fun JsonObject.ref() = SeriesRef(str("id")!!, str("section")!!, str("name")!!)

    private fun JsonObject.listing() = SeriesListing(
        str("id")!!, str("section")!!, str("name")!!, str("sortName"), str("createdAt")!!, str("revision")!!,
        long("wordCount")!!, int("pages")!!, int("pagesRead")!!, str("lastReadAt"),
    )

    private fun JsonObject.book() = BookListing(
        id = str("id")!!, number = (this["number"] as? JsonPrimitive)?.doubleOrNull, volumeName = str("volumeName"), title = str("title"),
        titleName = str("titleName"), range = str("range"), special = bool("special"), pages = int("pages")!!, pagesRead = int("pagesRead")!!,
        lastReadAt = str("lastReadAt"), summary = str("summary"),
        writers = this["writers"]!!.jsonArray.map { w -> w.jsonObject.let { Person(it.str("id")!!, it.str("name")) } },
        genres = strings("genres"), ageRating = int("ageRating")!!, releaseDate = str("releaseDate"), language = str("language"),
        isbn = str("isbn"), wordCount = long("wordCount")!!, formats = strings("formats"), createdAt = str("createdAt"),
    )

    companion object {
        /**
         * A Chicory instance builder for [module] on [engine], its linear memory capped at [maxMemoryPages] whatever the
         * module declares.
         */
        internal fun builder(module: WasmModule, engine: Engine, maxMemoryPages: Int): Instance.Builder {
            val declared = module.memorySection().map { it.getMemory(0).limits() }.orElse(null)
            return Instance.builder(module)
                .apply {
                    if (declared != null) {
                        require(declared.initialPages() <= maxMemoryPages) { "The guest starts with more memory than it may use." }
                        withMemoryLimits(MemoryLimits(declared.initialPages(), minOf(declared.maximumPages(), maxMemoryPages)))
                    }
                }
                .apply { if (engine == Engine.COMPILED) withMachineFactory(MachineFactoryCompiler::compile) }
        }

        /** The host functions a library guest may import, and nothing else. */
        val GRANTED = setOf("wordperch.upstream", "wordperch.upstream_take", "wordperch.read", "wordperch.sink")
        /** The operations the guest exports through `wp_call`, as `wit/library.wit` names them. */
        val OPERATIONS = listOf(
            "installation", "account", "libraries", "catalog", "books", "reading-order", "series", "series-detail",
            "series-metadata", "search", "authors", "collections", "cover", "content", "progress",
        )
    }
}
