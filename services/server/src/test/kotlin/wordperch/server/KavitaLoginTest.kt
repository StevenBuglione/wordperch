package wordperch.server

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import wordperch.server.library.Kavita
import wordperch.server.library.KavitaFailure
import java.net.InetSocketAddress
import java.net.URI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Signing in with a username and password trades them for the account's key, and nothing else. */
class KavitaLoginTest {
    private fun withKavita(block: (URI, MutableList<String>) -> Unit) {
        val bodies = mutableListOf<String>()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/api/Account/login") { exchange ->
            val body = exchange.requestBody.readBytes().decodeToString()
            bodies += body
            val (status, reply) = when {
                exchange.requestMethod != "POST" -> 405 to ""
                body.contains("\"password\":\"right horse\"") -> 200 to """{"username":"mara","token":"t","apiKey":"kv-key-0001","roles":["Pleb"]}"""
                body.contains("\"password\":\"no key\"") -> 200 to """{"username":"mara"}"""
                else -> 401 to "\"Your credentials are not correct\""
            }
            val bytes = reply.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(status, if (bytes.isEmpty()) -1 else bytes.size.toLong())
            if (bytes.isNotEmpty()) exchange.responseBody.use { it.write(bytes) } else exchange.close()
        }
        server.start()
        try {
            block(URI("http://127.0.0.1:${server.address.port}/"), bodies)
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun rightPasswordGivesTheAccountKey() = withKavita { base, bodies ->
        Kavita(base).use { kavita ->
            assertEquals("kv-key-0001", runBlocking { kavita.login("mara", "right horse") })
        }
        assertEquals("""{"username":"mara","password":"right horse"}""", bodies.single())
    }

    @Test
    fun wrongPasswordIsRejectedAsCredentials() = withKavita { base, _ ->
        Kavita(base).use { kavita ->
            val failure = assertFailsWith<KavitaFailure> { runBlocking { kavita.login("mara", "wrong") } }
            assertEquals("upstream_credentials_rejected", failure.reason)
        }
    }

    @Test
    fun answerWithoutAKeyIsAContractFailure() = withKavita { base, _ ->
        Kavita(base).use { kavita ->
            val failure = assertFailsWith<KavitaFailure> { runBlocking { kavita.login("mara", "no key") } }
            assertEquals("upstream_contract", failure.reason)
        }
    }
}
