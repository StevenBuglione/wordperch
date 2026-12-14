package wordperch.intelligence.sandbox

import java.net.StandardProtocolFamily
import java.net.UnixDomainSocketAddress
import java.nio.ByteBuffer
import java.nio.channels.ServerSocketChannel
import java.nio.file.Files
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals

/** The engine socket's attach stream (#175), against a stand-in engine on a Unix socket. */
class UnixSocketTransportTest {
    /**
     * A program that waits for its input before printing anything, as Claude's sign-in waits for its code, gets that
     * input while WordPerch is already waiting to read its output.
     */
    @Test fun anAttachedProgramReceivesInputWhileItsOutputIsAwaited() {
        val folder = Files.createTempDirectory("wp-engine")
        val socket = folder.resolve("e.sock")
        val server = ServerSocketChannel.open(StandardProtocolFamily.UNIX).apply { bind(UnixDomainSocketAddress.of(socket)) }
        val engine = thread(isDaemon = true) {
            server.accept().use { peer ->
                val request = StringBuilder()
                val one = ByteBuffer.allocate(1)
                while (!request.endsWith("\r\n\r\n")) { one.clear(); if (peer.read(one) < 0) return@thread; request.append(one.array()[0].toInt().toChar()) }
                peer.write(ByteBuffer.wrap("HTTP/1.1 101 UPGRADED\r\nConnection: Upgrade\r\nUpgrade: tcp\r\n\r\n".encodeToByteArray()))
                // The program prints nothing until its input arrives, then echoes it.
                val line = StringBuilder()
                while (!line.endsWith("\n")) { one.clear(); if (peer.read(one) < 0) return@thread; line.append(one.array()[0].toInt().toChar()) }
                peer.write(ByteBuffer.wrap("got $line".encodeToByteArray()))
            }
        }
        try {
            val stream = UnixSocketTransport(socket).upgrade("/containers/x/attach")
            val reply = CompletableFuture<String>()
            thread(isDaemon = true) { reply.complete(stream.input.bufferedReader().readLine()) }
            Thread.sleep(300)
            val written = CompletableFuture.runAsync { stream.output.write("code-123\n".encodeToByteArray()); stream.output.flush() }
            written.get(5, TimeUnit.SECONDS)
            assertEquals("got code-123", reply.get(5, TimeUnit.SECONDS))
            stream.close()
        } finally {
            server.close()
            engine.join(5_000)
            folder.toFile().deleteRecursively()
        }
    }
}
