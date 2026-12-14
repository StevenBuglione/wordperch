package wordperch.plugins.protocol

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.plugin.testing.library.LibraryProtocolServer
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.URI
import java.util.Collections
import kotlin.concurrent.thread
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** What the client does when a server misbehaves, or answers in ways the contract library never does. */
class ProtocolFaultsTest {
    private val reader = ReaderLink(ContractLibrary.reader.secret)
    private val book = ContractLibrary.book(101)!!.second.content
    private val opened = ArrayList<AutoCloseable>()

    @AfterTest fun shut() = opened.reversed().forEach { it.close() }

    /** A server that answers discovery as told and everything else with [respond]; it records each other request. */
    private inner class Faulty(protocol: String = "1.1", capabilities: List<String> = emptyList(), val respond: (HttpExchange) -> Unit = {}) : AutoCloseable {
        val requests: MutableList<String> = Collections.synchronizedList(ArrayList())
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        val base = URI("http://127.0.0.1:${server.address.port}/wordperch-library")

        init {
            val discovery = """{"protocol":"$protocol","kind":"faulty","capabilities":[${capabilities.joinToString(",") { "\"$it\"" }}]}"""
            server.createContext("/wordperch-library") { exchange ->
                try {
                    if (exchange.requestURI.path.endsWith("/.well-known/wordperch-library")) {
                        send(exchange, 200, "application/json", discovery.encodeToByteArray())
                    } else {
                        requests += "${exchange.requestMethod} ${exchange.requestURI.rawPath}"
                        respond(exchange)
                    }
                } catch (_: Exception) {
                } finally {
                    exchange.close()
                }
            }
            server.start()
            opened += this
        }

        fun connect() = runBlocking { ProtocolLibraryProvider.connect(base) }.also { opened += it }

        override fun close() = server.stop(0)
    }

    private fun send(exchange: HttpExchange, status: Int, type: String?, body: ByteArray, length: Long = body.size.toLong(), headers: Map<String, String> = emptyMap()) {
        if (type != null) exchange.responseHeaders.set("Content-Type", type)
        headers.forEach { (k, v) -> exchange.responseHeaders.set(k, v) }
        exchange.sendResponseHeaders(status, if (length == 0L) -1 else length)
        if (body.isNotEmpty()) exchange.responseBody.write(body)
        exchange.responseBody.close()
    }

    private fun fails(code: String, block: suspend () -> Unit) {
        assertEquals(code, assertFailsWith<LibraryFailure> { runBlocking { block() } }.reason)
    }

    private fun download(library: ProtocolLibraryProvider, limit: Long = Long.MAX_VALUE): ByteArray {
        val out = ByteArrayOutputStream()
        runBlocking { library.content(reader, "101", limit) { b, o, l -> out.write(b, o, l) } }
        return out.toByteArray()
    }

    @Test fun aWholeBookWithItsDigestArrives() {
        val library = Faulty { send(it, 200, "application/epub+zip", book, headers = mapOf("Repr-Digest" to LibraryProtocolServer.digest(book))) }.connect()
        assertTrue(download(library).contentEquals(book))
    }

    @Test fun aDigestThatDoesNotMatchIsAnIncompleteBook() {
        val other = book.copyOf().also { it[it.size / 2] = (it[it.size / 2] + 1).toByte() }
        val library = Faulty { send(it, 200, "application/epub+zip", book, headers = mapOf("Repr-Digest" to LibraryProtocolServer.digest(other))) }.connect()
        fails(LibraryFailure.INCOMPLETE) { download(library) }
    }

    @Test fun aBodyShorterThanItsLengthIsAnIncompleteBook() {
        // A raw socket, since the JDK's server holds a connection open after a short write: this one promises the
        // whole book, sends half and hangs up.
        val socket = ServerSocket(0, 0, InetAddress.getLoopbackAddress()).also { opened += it }
        thread(isDaemon = true) {
            while (!socket.isClosed) {
                val client = try { socket.accept() } catch (_: Exception) { break }
                client.use { c ->
                    val head = c.getInputStream().bufferedReader().let { r -> generateSequence { r.readLine() }.takeWhile { it.isNotEmpty() }.toList() }
                    val discovery = head.first().contains("/.well-known/")
                    val body = if (discovery) "{\"protocol\":\"1.1\",\"kind\":\"faulty\",\"capabilities\":[]}".encodeToByteArray() else book
                    val headers = if (discovery) "Content-Type: application/json\r\n"
                        else "Content-Type: application/epub+zip\r\nRepr-Digest: ${LibraryProtocolServer.digest(book)}\r\n"
                    val out = c.getOutputStream()
                    out.write("HTTP/1.1 200 OK\r\n${headers}Content-Length: ${body.size}\r\nConnection: close\r\n\r\n".encodeToByteArray())
                    out.write(if (discovery) body else body.copyOf(body.size / 2))
                    out.flush()
                    // Hang up cleanly: finish sending, then read until the client is done, so closing sends no reset.
                    c.shutdownOutput()
                    c.soTimeout = 5_000
                    try { c.getInputStream().readAllBytes() } catch (_: Exception) {}
                }
            }
        }
        val library = runBlocking { ProtocolLibraryProvider.connect(URI("http://127.0.0.1:${socket.localPort}/wordperch-library")) }.also { opened += it }
        fails(LibraryFailure.INCOMPLETE) { download(library) }
    }

    @Test fun aLengthPastTheLimitIsRefusedBeforeAnyByteIsKept() {
        var written = 0
        val library = Faulty { send(it, 200, "application/epub+zip", book, headers = mapOf("Repr-Digest" to LibraryProtocolServer.digest(book))) }.connect()
        fails(LibraryFailure.TOO_LARGE) { library.content(reader, "101", book.size - 1L) { _, _, l -> written += l } }
        assertEquals(0, written)
    }

    @Test fun aBookWithoutItsLengthOrDigestBreaksTheContract() {
        val chunked = Faulty {
            it.responseHeaders.set("Content-Type", "application/epub+zip")
            it.responseHeaders.set("Repr-Digest", LibraryProtocolServer.digest(book))
            it.sendResponseHeaders(200, 0)
            it.responseBody.use { out -> out.write(book) }
        }.connect()
        fails(LibraryFailure.CONTRACT) { download(chunked) }
        val undigested = Faulty { send(it, 200, "application/epub+zip", book) }.connect()
        fails(LibraryFailure.CONTRACT) { download(undigested) }
    }

    @Test fun anotherMajorVersionIsRefused() {
        fails(LibraryFailure.VERSION) { ProtocolLibraryProvider.connect(Faulty(protocol = "2.0").base) }
        fails(LibraryFailure.CONTRACT) { ProtocolLibraryProvider.connect(Faulty(protocol = "one").base) }
        // A later minor only adds optional things; capabilities this client doesn't know are ignored.
        val later = Faulty(protocol = "1.9", capabilities = listOf("READING_LISTS", "TELEPORTATION")).connect()
        assertEquals("1.9", later.protocol)
        assertEquals(setOf(LibraryCapability.READING_LISTS), later.capabilities)
    }

    @Test fun anUnlistedOptionalOperationIsNeverRequested() {
        val faulty = Faulty { send(it, 500, null, ByteArray(0)) }
        val library = faulty.connect()
        fails(LibraryFailure.UNSUPPORTED) { library.exchange("owner", "owner-password") }
        fails(LibraryFailure.UNSUPPORTED) { library.writeProgress(reader, "101", ProgressLocator("101", section = 1)) }
        fails(LibraryFailure.UNSUPPORTED) { library.changes(reader, null) }
        fails(LibraryFailure.UNSUPPORTED) { library.readingLists(reader) }
        fails(LibraryFailure.UNSUPPORTED) { library.addToReadingList(reader, "5", "10", null) }
        assertEquals(emptyList(), faulty.requests)
    }

    @Test fun aListedOperationTheServerLacksIsUnsupported() {
        val notImplemented = Faulty(capabilities = listOf("READING_LISTS")) { send(it, 501, "application/json", """{"code":"upstream_unsupported"}""".encodeToByteArray()) }
        fails(LibraryFailure.UNSUPPORTED) { notImplemented.connect().readingLists(reader) }
        val bare = Faulty(capabilities = listOf("READING_LISTS")) { send(it, 501, null, ByteArray(0)) }
        fails(LibraryFailure.UNSUPPORTED) { bare.connect().readingLists(reader) }
    }

    @Test fun statusesAndCodesBecomeTheContractsFailures() {
        fun answering(status: Int, body: String?) = Faulty { send(it, status, body?.let { "application/json" }, body?.encodeToByteArray() ?: ByteArray(0)) }.connect()
        // The body's code wins when it is one of the contract's...
        fails(LibraryFailure.DOWNLOAD_DENIED) { download(answering(403, """{"code":"download_denied"}""")) }
        fails(LibraryFailure.NOT_FOUND) { answering(404, """{"code":"upstream_not_found"}""").seriesDetail(reader, "10") }
        // ...and the status decides when it isn't.
        fails(LibraryFailure.KEY_REJECTED) { answering(401, null).account(reader) }
        fails(LibraryFailure.ACCESS_DENIED) { answering(403, """{"code":"teapot"}""").libraries(reader) }
        fails(LibraryFailure.BOOK_NOT_FOUND) { download(answering(404, null)) }
        fails(LibraryFailure.UNAVAILABLE) { answering(503, null).catalog(reader, wordperch.plugin.api.library.PageRequest(1, 10)) }
        fails(LibraryFailure.REDIRECT_DENIED) {
            Faulty { it.responseHeaders.set("Location", "http://127.0.0.1:1/"); send(it, 302, null, ByteArray(0)) }.connect().account(reader)
        }
        // An answer that isn't the schema's shape breaks the contract.
        fails(LibraryFailure.CONTRACT) { answering(200, """{"id":"2"}""").account(reader) }
        fails(LibraryFailure.CONTRACT) {
            answering(200, """{"book":"101","fraction":1.5}""").progress(reader, "101")
        }
    }

    @Test fun aNewerPositionInTheLibraryIsKept() {
        val server = LibraryProtocolServer(InMemoryLibraryProvider()).also { opened += it }
        val library = runBlocking { ProtocolLibraryProvider.connect(server.base) }.also { opened += it }
        runBlocking {
            library.writeProgress(reader, "102", ProgressLocator("102", section = 3, updatedAt = "2026-06-02T00:00:00Z"))
            // An older position is answered 409 and kept out; the client treats it as done.
            library.writeProgress(reader, "102", ProgressLocator("102", section = 1, updatedAt = "2026-06-01T00:00:00Z"))
            assertEquals(3, assertNotNull(library.progress(reader, "102")).section)
        }
        assertEquals(emptyList(), server.violations)
    }

    @Test fun identifiersTravelAsOnePathSegment() {
        val faulty = Faulty { send(it, 200, "application/json", """{"id":"a/b c","section":"1","name":"Odd"}""".encodeToByteArray()) }
        runBlocking { faulty.connect().seriesDetail(reader, "a/b c") }
        assertEquals(listOf("GET /wordperch-library/v1/series/a%2Fb%20c"), faulty.requests)
    }
}
