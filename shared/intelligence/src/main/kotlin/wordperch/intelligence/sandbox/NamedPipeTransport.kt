package wordperch.intelligence.sandbox

import java.io.InputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.nio.channels.AsynchronousFileChannel
import java.nio.file.Path
import java.nio.file.StandardOpenOption
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** One open connection to a named pipe: a byte stream each way. */
interface PipeConnection : AutoCloseable {
    val input: InputStream
    val output: OutputStream

    /** Signals the end of input to the engine, which reads it as standard input closing. */
    fun endInput()
}

/**
 * The Docker Engine API over a Windows named pipe (#179), which Docker Desktop (`\\.\pipe\docker_engine`) and
 * Podman machine (`\\.\pipe\podman-machine-default`) serve. Like [UnixSocketTransport] it sends one HTTP/1.1 request
 * per connection. [open] connects to the pipe; tests replace it.
 *
 * Designed and tested with a fake pipe only: it has not yet run on Windows. The pipe is opened for overlapped I/O
 * (through [AsynchronousFileChannel]) so that reading a container's output does not block writing its input, which
 * a plain synchronous pipe handle would. Standard input ends with a zero-length message, which is how the engines'
 * pipe servers read a closed write side.
 */
class NamedPipeTransport(val pipe: String, private val open: (String) -> PipeConnection = ::openPipe) : EngineTransport {
    init {
        require(pipe.startsWith(EngineDiscovery.PIPE_PREFIX)) { "Not a named pipe" }
    }

    override fun toString() = "NamedPipeTransport"

    private fun request(method: String, path: String, body: ByteArray?, upgrade: Boolean, contentType: String = EngineTransport.JSON): ByteArray = buildString {
        append("$method $path HTTP/1.1\r\nHost: engine\r\n")
        if (upgrade) append("Connection: Upgrade\r\nUpgrade: tcp\r\n") else append("Connection: close\r\n")
        if (body != null) append("Content-Type: $contentType\r\n")
        append("Content-Length: ${body?.size ?: 0}\r\n\r\n")
    }.encodeToByteArray() + (body ?: ByteArray(0))

    override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String): EngineReply {
        val connection = try { open(pipe) } catch (failure: java.io.IOException) { throw EngineFailure("The container engine did not answer", failure) }
        val watchdog = timer.schedule({ runCatching { connection.close() } }, timeoutSeconds, TimeUnit.SECONDS)
        try {
            connection.output.write(request(method, path, body, upgrade = false, contentType = contentType))
            connection.output.flush()
            val input = connection.input.buffered()
            val (status, headers) = UnixSocketTransport.readHead(input)
            val payload = when {
                headers["transfer-encoding"]?.contains("chunked") == true -> UnixSocketTransport.readChunked(input)
                headers["content-length"] != null -> UnixSocketTransport.readExactly(input, headers.getValue("content-length").toInt())
                else -> UnixSocketTransport.readLimited(input)
            }
            return EngineReply(status, payload)
        } catch (failure: java.io.IOException) {
            throw EngineFailure("The container engine did not answer", failure)
        } finally {
            watchdog.cancel(false)
            runCatching { connection.close() }
        }
    }

    override fun upgrade(path: String): EngineStream {
        val connection = try { open(pipe) } catch (failure: java.io.IOException) { throw EngineFailure("The container engine did not answer", failure) }
        try {
            connection.output.write(request("POST", path, null, upgrade = true))
            connection.output.flush()
            val input = connection.input.buffered()
            val (status, _) = UnixSocketTransport.readHead(input)
            if (status != 101 && status != 200) throw EngineFailure("The engine refused to attach ($status)")
            return EngineStream(input, connection.output, { runCatching { connection.endInput() } }, { runCatching { connection.close() } })
        } catch (failure: Exception) {
            runCatching { connection.close() }
            throw failure as? EngineFailure ?: EngineFailure("The container engine did not answer", failure)
        }
    }

    private companion object {
        val timer = Executors.newSingleThreadScheduledExecutor { Thread(it, "pipe-timeout").apply { isDaemon = true } }

        /** Opens the pipe for overlapped I/O. A pipe ignores the file position, so every read and write uses 0. */
        fun openPipe(pipe: String): PipeConnection {
            val channel = AsynchronousFileChannel.open(Path.of(pipe), StandardOpenOption.READ, StandardOpenOption.WRITE)
            return object : PipeConnection {
                override val input = object : InputStream() {
                    override fun read(): Int {
                        val one = ByteArray(1)
                        return if (read(one, 0, 1) == -1) -1 else one[0].toInt() and 0xff
                    }

                    override fun read(b: ByteArray, off: Int, len: Int): Int {
                        if (len == 0) return 0
                        val count = try { channel.read(ByteBuffer.wrap(b, off, len), 0).get() } catch (failure: Exception) { throw java.io.IOException(failure) }
                        return if (count <= 0) -1 else count
                    }
                }
                override val output = object : OutputStream() {
                    override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)

                    override fun write(b: ByteArray, off: Int, len: Int) {
                        val buffer = ByteBuffer.wrap(b, off, len)
                        try { while (buffer.hasRemaining()) channel.write(buffer, 0).get() } catch (failure: Exception) { throw java.io.IOException(failure) }
                    }
                }

                override fun endInput() { channel.write(ByteBuffer.allocate(0), 0).get(10, TimeUnit.SECONDS) }

                override fun close() = channel.close()
            }
        }
    }
}
