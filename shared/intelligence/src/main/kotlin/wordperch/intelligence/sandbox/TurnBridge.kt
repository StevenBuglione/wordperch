package wordperch.intelligence.sandbox

import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/**
 * WordPerch's book tools for one chat turn (#215), as a harness in a sandbox reaches them: [url] on the provider's
 * internal network, which the harness reaches directly at [address], and the turn's own [token]. The token is the
 * server's `wpt_` token for this reader, book and turn alone, never one of the reader's own tokens.
 */
class TurnTools(val url: String, val token: String, val address: String) {
    init {
        require(URL.matches(url) && url == "http://$address:$PORT/mcp") { "the turn's tools are reached only at their internal address" }
        require(TOKEN.matches(token)) { "a turn token" }
    }

    val bearer get() = "Bearer $token"

    override fun toString() = "TurnTools($url)"

    companion object {
        const val PORT = 8090
        /** The MCP server's name in every harness's settings. */
        const val SERVER = "wordperch"
        /** The tools a turn token opens on the server's `/mcp`, in its order. A server test keeps the two in step. */
        val NAMES = listOf("list_chapters", "get_chapter", "search_book", "xray", "recap", "render_card", "list_notes")
        private val URL = Regex("http://[0-9]{1,3}(\\.[0-9]{1,3}){3}:$PORT/mcp")
        private val TOKEN = Regex("wpt_[A-Za-z0-9_-]{43}")
    }
}

/**
 * The bridge for one chat turn (#215): the tools image in its bridge mode, on [provider]'s internal network, so a harness
 * that can reach nothing else reaches WordPerch's `/mcp`. Each request comes out of the container with its bearer token
 * and goes to [handler], which is the server's own `/mcp` for turn tokens; the answer goes back in. The container holds
 * no book text and never dials out: it gets the egress proxy only because every networked agent must.
 */
class TurnBridge private constructor(
    private val process: ContainerProcess,
    val address: String,
    private val handlers: java.util.concurrent.ExecutorService,
) : AutoCloseable {
    private val closed = AtomicBoolean()

    /** The harness's settings for [token], a turn token the server minted. */
    fun tools(token: String) = TurnTools("http://$address:${TurnTools.PORT}/mcp", token, address)

    override fun close() {
        if (!closed.compareAndSet(false, true)) return
        runCatching { process.outputStream.close() }
        runCatching { process.destroy() }
        handlers.shutdownNow()
    }

    companion object {
        /** The bridge's container. Nothing here comes from a reader or the model. */
        fun run(runtime: AgentRuntime, image: String, provider: String, proxy: String) = SandboxRun(SandboxRole.AGENT, image,
            listOf("-bridge", "-listen", ":${TurnTools.PORT}"), entrypoint = listOf(BINARY),
            network = SandboxNetwork.Internal(runtime.internalNetwork(provider), proxy), memoryMiB = 64, processes = 32, provider = provider)

        const val BINARY = "/tools"
        private const val MAX_LINE = 256 * 1024
        private val IPV4 = Regex("[0-9]{1,3}(\\.[0-9]{1,3}){3}")

        /**
         * Starts the bridge from [image] (the tools image) and waits for it to listen. [handler] gets each request's
         * `Authorization` value and body, and gives the HTTP status and body to answer; it may be called on several
         * threads at once.
         */
        fun start(runtime: AgentRuntime, image: String, provider: String, proxy: String,
                  handler: (authorization: String, body: String) -> Pair<Int, String>): TurnBridge {
            val process = runtime.start(run(runtime, image, provider, proxy))
            val handlers = Executors.newFixedThreadPool(4) { r -> Thread(r, "turn-bridge").apply { isDaemon = true } }
            val ready = CountDownLatch(1)
            val input = process.outputStream
            fun answer(request: Long, status: Int, body: String) {
                val line = buildJsonObject { put("request", request); put("status", status); put("body", body) }.toString() + "\n"
                synchronized(input) { runCatching { input.write(line.encodeToByteArray()); input.flush() } }
            }
            thread(isDaemon = true, name = "turn-bridge-out") {
                runCatching {
                    process.inputStream.bufferedReader().lineSequence().forEach { text ->
                        if (text.length > MAX_LINE) return@forEach
                        // Never logged: a request line carries the turn's token and the agent's arguments.
                        val json = runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return@forEach
                        if (json["event"] == JsonPrimitive("start")) { ready.countDown(); return@forEach }
                        val request = json["request"]?.jsonPrimitive?.longOrNull ?: return@forEach
                        val authorization = json["authorization"]?.jsonPrimitive?.contentOrNull.orEmpty()
                        val body = json["body"]?.jsonPrimitive?.contentOrNull.orEmpty()
                        handlers.execute {
                            val (status, reply) = runCatching { handler(authorization, body) }.getOrElse { 502 to "" }
                            answer(request, status, reply)
                        }
                    }
                }
                ready.countDown()
            }
            thread(isDaemon = true, name = "turn-bridge-err") { runCatching { process.errorStream.readAllBytes() } }
            try {
                if (!ready.await(30, TimeUnit.SECONDS) || !process.isAlive) throw SandboxRefused("The turn's tools did not start")
                val address = runtime.addresses(process.container)[runtime.internalNetwork(provider)]?.takeIf { IPV4.matches(it) }
                    ?: throw SandboxRefused("The turn's tools have no internal address")
                return TurnBridge(process, address, handlers)
            } catch (failure: Exception) {
                runCatching { process.destroy() }
                handlers.shutdownNow()
                throw failure
            }
        }
    }
}
