package wordperch.connector

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.net.URI
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.Json
import wordperch.intelligence.nonce
import wordperch.study.providers.*

/**
 * Local personal preview only. One launcher, one local Wasm tab, one reader. The short-lived
 * bootstrap is exchanged once for a tab-bound capability. Neither grants inference or vault access.
 * No cookies, caller-provided redirects, arbitrary providers, prompts or custom endpoints.
 */
internal class PersonalDesktop(
    private val origin: String, private val passages: PassageHost? = null,
    private val factory: (String) -> AccountHandler,
) : AutoCloseable {
    init {
        val uri = URI(origin)
        require(uri.port in 1..65535 && origin == "http://127.0.0.1:${uri.port}")
    }
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 4)
    private val workers = Executors.newFixedThreadPool(3)
    private val ticket = nonce()
    private val access = nonce()
    private val claimed = AtomicBoolean()
    private val start = System.nanoTime()
    @Volatile private var last = start
    private var owner: String? = null
    private var runtime: AccountHandler? = null
    private val authority = "127.0.0.1:${server.address.port}"
    val launch get() = URI("$origin/reader/#/settings/intelligence?personal=${server.address.port}.$ticket" +
        if (passages != null) ".reader" else "")

    init {
        server.executor = workers
        server.createContext("/") { exchange ->
            exchange.use { try { it.handle() } catch (_: Exception) { runCatching { it.sendResponseHeaders(403, -1) } } }
        }
        server.start()
    }

    @Synchronized private fun runtimeFor(reader: String): AccountHandler {
        require(owner == null || owner == reader)
        return runtime ?: factory(reader).also { runtime = it; owner = reader }
    }

    private fun HttpExchange.handle() {
        require(remoteAddress.address.isLoopbackAddress && requestHeaders["Host"] == listOf(authority))
        require(requestHeaders["Origin"] == listOf(origin) && !expired())
        val path = requestURI.toASCIIString()
        require(path == "/attach" || path == "/account" || path == "/passage" && passages != null)
        responseHeaders.set("Access-Control-Allow-Origin", origin)
        responseHeaders.set("Cache-Control", "no-store")
        responseHeaders.set("X-Content-Type-Options", "nosniff")
        if (requestMethod == "OPTIONS") {
            responseHeaders.set("Access-Control-Allow-Methods", "POST")
            responseHeaders.set("Access-Control-Allow-Headers", "Content-Type, X-WordPerch-Tab")
            sendResponseHeaders(204, -1)
            return
        }
        require(requestMethod == "POST" && requestHeaders["Content-Type"] == listOf("application/json"))
        val expected = if (path == "/attach") ticket else access
        require(requestHeaders["X-WordPerch-Tab"] == listOf(expected))
        require(requestHeaders["Transfer-Encoding"] == null)
        val length = requestHeaders["Content-Length"]?.single()?.toInt() ?: error("length")
        require(length in 1..512)
        val text = requestBody.readNBytes(length).decodeToString(throwOnInvalidSequence = true)
        val reply = if (path == "/attach") {
            require(text == "{}" && claimed.compareAndSet(false, true))
            access
        } else if (path == "/passage") {
            require(claimed.get())
            val request = Json.decodeFromString<PassageCommand>(text)
            synchronized(this@PersonalDesktop) { require(owner == request.reader) }
            last = System.nanoTime()
            Json.encodeToString(checkNotNull(passages).perform(request))
        } else {
            require(claimed.get())
            val request = Json.decodeFromString<AccountCommand>(text)
            require(request.provider in setOf(Provider.CHATGPT, Provider.OPENROUTER))
            last = System.nanoTime()
            Json.encodeToString(runtimeFor(request.reader).run(request))
        }
        val bytes = reply.encodeToByteArray()
        responseHeaders.set("Content-Type", if (path == "/attach") "text/plain" else "application/json")
        sendResponseHeaders(200, bytes.size.toLong())
        responseBody.use { it.write(bytes) }
    }

    fun expired(): Boolean {
        val now = System.nanoTime()
        return now - start > TimeUnit.HOURS.toNanos(4) ||
            now - last > TimeUnit.MINUTES.toNanos(if (claimed.get()) 20 else 2)
    }

    override fun close() {
        server.stop(0)
        workers.shutdownNow()
        passages?.close()
    }
}

private fun browse(target: URI) {
    // Only public authorization parameters and the one-time tab bootstrap reach the OS opener.
    val child = ProcessBuilder("xdg-open", target.toASCIIString())
        .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start()
    child.outputStream.close()
    if (child.waitFor(1, TimeUnit.SECONDS)) check(child.exitValue() == 0)
}

fun launchPersonal(port: Int, review: PassageReview? = null) {
    val origin = "http://127.0.0.1:$port"
    val browser = Browser { target ->
        require(target.scheme == "https" && target.host in setOf("auth.openai.com", "openrouter.ai"))
        browse(target)
    }
    val vault = SecretService()
    val passages = review?.let { PassageHost(origin, vault, it) }
    PersonalDesktop(origin, passages) { reader ->
        PersonalRuntime(origin, reader, vault, browser, ::AccountTransport)
    }.use {
        browse(it.launch)
        while (!it.expired()) Thread.sleep(1000)
    }
}
