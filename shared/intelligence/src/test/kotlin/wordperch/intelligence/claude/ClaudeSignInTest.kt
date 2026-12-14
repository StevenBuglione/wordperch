package wordperch.intelligence.claude

import java.io.ByteArrayInputStream
import java.io.InputStream
import java.io.OutputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.stream.Stream
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * #192: Claude's reason for a refusal is its last line, and it can still be on its way through the reading threads
 * when the process reports its exit. These processes deliver that line only after they have exited, so a failure that
 * reads what Claude said too early loses the reason every time.
 */
class ClaudeSignInTest {
    private val url = "https://claude.ai/oauth/authorize?late=1"

    /** Prints [url], then exits once a code arrives (or at once, with [exitAtOnce]); its last error line comes 300 ms later. */
    private class LateProcess(url: String, reason: String, exitAtOnce: Boolean = false) : Process() {
        private val exit = CompletableFuture<Int>()
        private val errors = PipedInputStream()
        private val errorWriter = PipedOutputStream(errors)
        private val stdin = object : OutputStream() {
            override fun write(b: Int) {}
            override fun close() { exit.complete(1) }
        }
        private val stdout = ByteArrayInputStream("$url\n".toByteArray())

        init {
            if (exitAtOnce) exit.complete(1)
            thread(isDaemon = true) {
                exit.join()
                Thread.sleep(300)
                errorWriter.write("$reason\n".toByteArray())
                errorWriter.close()
            }
        }

        override fun getOutputStream(): OutputStream = stdin
        override fun getInputStream(): InputStream = stdout
        override fun getErrorStream(): InputStream = errors
        override fun waitFor(): Int = exit.get()
        override fun waitFor(timeout: Long, unit: TimeUnit) = runCatching { exit.get(timeout, unit) }.isSuccess
        override fun exitValue(): Int = exit.getNow(null) ?: throw IllegalThreadStateException()
        override fun isAlive() = !exit.isDone
        override fun destroy() { exit.complete(137) }
        override fun descendants(): Stream<ProcessHandle> = Stream.empty()
    }

    private fun session(process: () -> Process) = ClaudeSession(object : ClaudeRuntime {
        override val version = "9.9.9"
        override fun start(arguments: List<String>) = process().let { ClaudeRun(it, "/work") { it.destroy() } }
    })

    @Test fun aRefusalPrintedAsClaudeExitsIsInTheFailure() {
        val flow = session { LateProcess(url, "Couldn't log in: That code wasn't accepted.") }.beginSignIn(5)
        val refused = assertFailsWith<ClaudeFailure> { flow.submit("abcdefgh123") }
        assertTrue(refused.detail!!.endsWith("Couldn't log in: That code wasn't accepted."), refused.detail)
    }

    @Test fun claudeStoppingBeforeTheCodeSaysWhy() {
        val flow = session { LateProcess(url, "Claude was updated; start the sign-in again", exitAtOnce = true) }.beginSignIn(5)
        val stopped = assertFailsWith<ClaudeFailure> { flow.submit("abcdefgh123") }
        assertTrue(stopped.detail!!.endsWith("Claude was updated; start the sign-in again"), stopped.detail)
    }

    @Test fun noAddressSaysWhatClaudePrinted() {
        val none = assertFailsWith<ClaudeFailure> { session { LateProcess("", "Unable to start: no TTY", exitAtOnce = true) }.beginSignIn(0) }
        assertTrue(none.detail!!.endsWith("Unable to start: no TTY"), none.detail)
    }
}
