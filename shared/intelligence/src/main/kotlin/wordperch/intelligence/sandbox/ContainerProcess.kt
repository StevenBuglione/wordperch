package wordperch.intelligence.sandbox

import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.locks.ReentrantLock
import java.util.stream.Stream
import kotlin.concurrent.thread
import kotlin.concurrent.withLock
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * A bounded in-memory pipe. The writer blocks while [capacity] bytes wait to be read, as with an operating-system
 * pipe, so a reader that stops reading holds the container back instead of filling the server's memory.
 */
internal class Pipe(private val capacity: Int = 1 shl 20) {
    private val lock = ReentrantLock()
    private val changed = lock.newCondition()
    private val chunks = ArrayDeque<ByteArray>()
    private var head = 0
    private var size = 0
    private var finished = false
    private var abandoned = false

    fun write(bytes: ByteArray) = lock.withLock {
        while (size >= capacity && !abandoned) changed.await()
        if (abandoned || bytes.isEmpty()) return
        chunks.addLast(bytes)
        size += bytes.size
        changed.signalAll()
    }

    fun finish() = lock.withLock { finished = true; changed.signalAll() }

    val input: InputStream = object : InputStream() {
        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) == -1) -1 else one[0].toInt() and 0xff
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int = lock.withLock {
            if (len == 0) return 0
            while (chunks.isEmpty() && !finished && !abandoned) changed.await()
            if (chunks.isEmpty()) return -1
            val first = chunks.first()
            val n = minOf(len, first.size - head)
            System.arraycopy(first, head, b, off, n)
            head += n
            size -= n
            if (head == first.size) { chunks.removeFirst(); head = 0 }
            changed.signalAll()
            n
        }

        override fun available() = lock.withLock { size }

        override fun close() = lock.withLock {
            abandoned = true
            chunks.clear()
            size = 0
            changed.signalAll()
        }
    }
}

/**
 * A started sandbox container seen as a [Process], so code written for a local process (such as `ClaudeRun`) runs
 * unchanged. Standard input goes to the container. The engine's multiplexed output is split back into standard output
 * and standard error. When the container stops, its exit code is read and the container is removed; [destroy] kills
 * and removes it at once, and [stop] lets its program end on its own first. The reader's volume is never removed here.
 * Made only by [AgentRuntime].
 */
class ContainerProcess internal constructor(
    private val api: EngineApi,
    val container: String,
    private val stream: EngineStream,
    private val removed: () -> Unit = {},
) : Process() {
    private val stdout = Pipe()
    private val stderr = Pipe()
    private val exit = CompletableFuture<Int>()
    private val gone = AtomicBoolean()

    private val stdin = object : OutputStream() {
        override fun write(b: Int) = stream.output.write(b)
        override fun write(b: ByteArray, off: Int, len: Int) = stream.output.write(b, off, len)
        override fun flush() = stream.output.flush()
        override fun close() { runCatching { stream.output.flush() }; stream.endInput() }
    }

    init {
        thread(isDaemon = true, name = "container-output") { demux() }
    }

    override fun toString() = "ContainerProcess"

    private fun demux() {
        try {
            val header = ByteArray(8)
            while (true) {
                if (stream.input.readNBytes(header, 0, 8) != 8) break
                val size = (header[4].toInt() and 0xff shl 24) or (header[5].toInt() and 0xff shl 16) or
                    (header[6].toInt() and 0xff shl 8) or (header[7].toInt() and 0xff)
                if (size !in 0..FRAME_LIMIT) break
                val payload = stream.input.readNBytes(size)
                if (payload.size != size) break
                when (header[0].toInt()) {
                    1 -> stdout.write(payload)
                    2 -> stderr.write(payload)
                }
            }
        } catch (_: IOException) {
        } finally {
            stdout.finish()
            stderr.finish()
            val code = runCatching {
                api.json("POST", "/containers/$container/wait", timeoutSeconds = 30).jsonObject["StatusCode"]!!.jsonPrimitive.int
            }.getOrDefault(KILLED)
            remove()
            exit.complete(code)
        }
    }

    private fun remove() {
        if (!gone.compareAndSet(false, true)) return
        runCatching { stream.close() }
        runCatching { api.call("DELETE", "/containers/$container?force=1&v=1", ok = setOf(200, 204, 404, 409)) }
        removed()
    }

    override fun getOutputStream(): OutputStream = stdin
    override fun getInputStream(): InputStream = stdout.input
    override fun getErrorStream(): InputStream = stderr.input
    override fun waitFor(): Int = exit.get()

    override fun waitFor(timeout: Long, unit: TimeUnit): Boolean = try {
        exit.get(timeout, unit)
        true
    } catch (_: TimeoutException) {
        false
    }

    override fun exitValue(): Int = exit.getNow(null) ?: throw IllegalThreadStateException("The container is still running")
    override fun isAlive() = !exit.isDone

    override fun destroy() {
        runCatching { api.call("POST", "/containers/$container/kill", ok = setOf(204, 404, 409)) }
        remove()
    }

    /**
     * Stops the container as Podman and Docker stop one (`POST /containers/{id}/stop?t=`): its stop signal (SIGTERM),
     * then a kill once [graceSeconds] (at least one) have passed. Its output runs to its end before it is removed. The
     * exit code, or null when it didn't end in time; it is then killed and removed.
     */
    fun stop(graceSeconds: Long): Int? {
        val seconds = graceSeconds.coerceAtLeast(1)
        runCatching {
            api.call("POST", "/containers/$container/stop?t=$seconds", ok = setOf(204, 304, 404, 409), timeoutSeconds = seconds + 30)
        }
        if (waitFor(5, TimeUnit.SECONDS)) return exitValue()
        destroy()
        return null
    }

    override fun destroyForcibly(): Process = apply { destroy() }
    override fun supportsNormalTermination() = false
    override fun descendants(): Stream<ProcessHandle> = Stream.empty()
    override fun children(): Stream<ProcessHandle> = Stream.empty()
    override fun onExit(): CompletableFuture<Process> = exit.thenApply { this }

    companion object {
        private const val FRAME_LIMIT = 16 shl 20
        const val KILLED = 137
    }
}
