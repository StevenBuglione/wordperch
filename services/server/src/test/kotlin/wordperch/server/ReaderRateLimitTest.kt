package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

class ReaderRateLimitTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun sustainedLoginRequestsAreBoundedAndIgnoreClaimedForwardedAddresses() = testApplication {
        val root = directory.root.toPath()
        val origin = "https://wordperch.example.test"
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "", root)) }
        suspend fun login(guess: Int) = client.post("/api/v2/auth/kavita") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.ContentType, "application/json")
            header("X-Forwarded-For", "192.0.2.$guess")
            setBody("""{"key":"fixture-key"}""")
        }
        repeat(15) { assertEquals(HttpStatusCode.ServiceUnavailable, login(it).status) }
        val refused = login(16)
        assertEquals(HttpStatusCode.TooManyRequests, refused.status)
        assertNotNull(refused.headers[HttpHeaders.RetryAfter])
        assertEquals("""{"code":"request_rate_limited"}""", refused.bodyAsText())
    }
}
