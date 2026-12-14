package wordperch.intelligence.sandbox

import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.StandardProtocolFamily
import java.net.UnixDomainSocketAddress
import java.nio.channels.Channels
import java.nio.channels.SocketChannel
import java.nio.file.Path
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull

/** One reply from the engine. */
class EngineReply(val status: Int, val body: ByteArray) {
    fun text() = body.decodeToString()
}

/** A connection the engine has switched to a raw stream, for attaching to a container's standard streams. */
class EngineStream(val input: InputStream, val output: OutputStream, private val closeOutput: () -> Unit, private val closeAll: () -> Unit) :
    AutoCloseable {
    /** Ends the container's standard input while still reading its output. */
    fun endInput() = closeOutput()
    override fun close() = closeAll()
}

/** How WordPerch reaches a container engine. Tests answer for the engine with their own transport. */
interface EngineTransport {
    fun exchange(method: String, path: String, body: ByteArray? = null, timeoutSeconds: Long = 60, contentType: String = JSON): EngineReply
    fun upgrade(path: String): EngineStream

    companion object {
        const val JSON = "application/json"
        const val TAR = "application/x-tar"
    }
}

/**
 * The Docker Engine API over the engine's Unix socket, which rootless and rootful Docker and Podman all serve.
 * HTTP/1.1 with one request per connection. Nothing here comes from a reader or a model.
 */
class UnixSocketTransport(val socket: Path) : EngineTransport {
    override fun toString() = "UnixSocketTransport"

    private fun open(): SocketChannel = SocketChannel.open(StandardProtocolFamily.UNIX).apply {
        connect(UnixDomainSocketAddress.of(socket))
    }

    private fun request(method: String, path: String, body: ByteArray?, upgrade: Boolean, contentType: String = EngineTransport.JSON): ByteArray = buildString {
        append("$method $path HTTP/1.1\r\nHost: engine\r\n")
        if (upgrade) append("Connection: Upgrade\r\nUpgrade: tcp\r\n") else append("Connection: close\r\n")
        if (body != null) append("Content-Type: $contentType\r\n")
        append("Content-Length: ${body?.size ?: 0}\r\n\r\n")
    }.encodeToByteArray() + (body ?: ByteArray(0))

    override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String): EngineReply {
        val channel = open()
        // A blocking Unix channel has no read timeout of its own, so a watchdog closes it at the deadline.
        val watchdog = timer.schedule({ runCatching { channel.close() } }, timeoutSeconds, TimeUnit.SECONDS)
        try {
            val output = Channels.newOutputStream(channel)
            output.write(request(method, path, body, upgrade = false, contentType = contentType))
            output.flush()
            val input = Channels.newInputStream(channel).buffered()
            val (status, headers) = readHead(input)
            val payload = when {
                headers["transfer-encoding"]?.contains("chunked") == true -> readChunked(input)
                headers["content-length"] != null -> readExactly(input, headers.getValue("content-length").toInt())
                else -> readLimited(input)
            }
            return EngineReply(status, payload)
        } catch (failure: java.io.IOException) {
            throw EngineFailure("The container engine did not answer", failure)
        } finally {
            watchdog.cancel(false)
            runCatching { channel.close() }
        }
    }

    override fun upgrade(path: String): EngineStream {
        val channel = open()
        try {
            val (raw, output) = duplex(channel)
            output.write(request("POST", path, null, upgrade = true))
            output.flush()
            val input = raw.buffered()
            val (status, _) = readHead(input)
            if (status != 101 && status != 200) throw EngineFailure("The engine refused to attach ($status)")
            return EngineStream(input, output, { runCatching { channel.shutdownOutput() } }, { runCatching { channel.close() } })
        } catch (failure: Exception) {
            runCatching { channel.close() }
            throw failure as? EngineFailure ?: EngineFailure("The container engine did not answer", failure)
        }
    }

    companion object {
        private const val LIMIT = 16 shl 20

        /**
         * Streams over [channel] that read and write at the same time. `Channels.newInputStream` and
         * `newOutputStream` share the channel's blocking lock, so a write waits for a read in progress: a program
         * that waits for its input before printing anything, such as Claude's sign-in waiting for its code, would
         * never receive it (#175). A socket channel reads and writes under separate locks of its own.
         */
        internal fun duplex(channel: SocketChannel): Pair<InputStream, OutputStream> = object : InputStream() {
            override fun read(): Int {
                val one = ByteArray(1)
                while (true) {
                    val n = read(one, 0, 1)
                    if (n < 0) return -1
                    if (n == 1) return one[0].toInt() and 0xff
                }
            }
            override fun read(b: ByteArray, off: Int, len: Int): Int {
                java.util.Objects.checkFromIndexSize(off, len, b.size)
                return if (len == 0) 0 else channel.read(java.nio.ByteBuffer.wrap(b, off, len))
            }
            override fun close() = channel.close()
        } to object : OutputStream() {
            override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)
            override fun write(b: ByteArray, off: Int, len: Int) {
                val buffer = java.nio.ByteBuffer.wrap(b, off, len)
                while (buffer.hasRemaining()) channel.write(buffer)
            }
        }
        private val timer = Executors.newSingleThreadScheduledExecutor { Thread(it, "engine-timeout").apply { isDaemon = true } }

        private fun readLine(input: InputStream): String {
            val line = ByteArrayOutputStream()
            while (true) {
                val b = input.read()
                if (b == -1) throw java.io.EOFException()
                if (b == '\n'.code) break
                if (b != '\r'.code) line.write(b)
                if (line.size() > 16_384) throw java.io.IOException("header line too long")
            }
            return line.toString(Charsets.ISO_8859_1)
        }

        fun readHead(input: InputStream): Pair<Int, Map<String, String>> {
            val status = readLine(input).split(' ').getOrNull(1)?.toIntOrNull() ?: throw java.io.IOException("bad status line")
            val headers = mutableMapOf<String, String>()
            while (true) {
                val line = readLine(input)
                if (line.isEmpty()) break
                val colon = line.indexOf(':')
                if (colon > 0) headers[line.substring(0, colon).trim().lowercase()] = line.substring(colon + 1).trim()
            }
            return status to headers
        }

        internal fun readExactly(input: InputStream, size: Int): ByteArray {
            if (size !in 0..LIMIT) throw java.io.IOException("reply too large")
            return input.readNBytes(size).also { if (it.size != size) throw java.io.EOFException() }
        }

        internal fun readLimited(input: InputStream): ByteArray {
            val bytes = input.readNBytes(LIMIT + 1)
            if (bytes.size > LIMIT) throw java.io.IOException("reply too large")
            return bytes
        }

        internal fun readChunked(input: InputStream): ByteArray {
            val out = ByteArrayOutputStream()
            while (true) {
                val size = readLine(input).substringBefore(';').trim().toInt(16)
                if (size == 0) { runCatching { readLine(input) }; break }
                if (out.size() + size > LIMIT) throw java.io.IOException("reply too large")
                out.write(readExactly(input, size))
                readLine(input)
            }
            return out.toByteArray()
        }
    }
}

/** The engine could not be reached or refused a request. The message is safe to show an operator. */
class EngineFailure(message: String, cause: Throwable? = null) : Exception(message, cause)

/** JSON calls on the compatible API. Version 1.41 is served by Docker 20.10 and later and by Podman's compatible API. */
class EngineApi(private val transport: EngineTransport, private val version: String = "/v1.41") {
    override fun toString() = "EngineApi"

    fun call(method: String, path: String, body: JsonElement? = null, ok: Set<Int> = OK, timeoutSeconds: Long = 60): EngineReply {
        val reply = transport.exchange(method, version + path, body?.let { Json.encodeToString(JsonElement.serializer(), it).encodeToByteArray() }, timeoutSeconds)
        if (reply.status !in ok) throw EngineFailure("$method ${path.substringBefore('?')} returned ${reply.status}: ${reply.text().take(300)}")
        return reply
    }

    fun json(method: String, path: String, body: JsonElement? = null, ok: Set<Int> = OK, timeoutSeconds: Long = 60): JsonElement {
        val reply = call(method, path, body, ok, timeoutSeconds)
        val text = reply.text().trim()
        return if (text.isEmpty()) JsonNull else Json.parseToJsonElement(text)
    }

    /** Podman's own API, for the facts its compatible API leaves out. */
    fun raw(method: String, path: String): EngineReply = transport.exchange(method, path, null, 30)

    /** A request whose body is a tar archive: an image build context or files for a volume. */
    fun tar(method: String, path: String, archive: ByteArray, ok: Set<Int> = OK, timeoutSeconds: Long = 600): EngineReply {
        val reply = transport.exchange(method, version + path, archive, timeoutSeconds, EngineTransport.TAR)
        if (reply.status !in ok) throw EngineFailure("$method ${path.substringBefore('?')} returned ${reply.status}: ${reply.text().take(300)}")
        return reply
    }

    fun attach(container: String): EngineStream =
        transport.upgrade("$version/containers/$container/attach?stream=1&stdin=1&stdout=1&stderr=1")

    companion object {
        val OK = setOf(200, 201, 204, 304)
    }
}
