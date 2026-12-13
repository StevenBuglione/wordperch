package wordperch.connector

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.Json
import kotlin.test.*
import wordperch.study.providers.*

class PersonalDesktopTest {
    @Test fun oneTabOneReaderNoCrossOriginOrArbitraryCommands() {
        val origin = "http://127.0.0.1:18792"
        val fixture = ProviderTest()
        assertFails { PersonalDesktop("https://other.test") { error("external origin") } }
        PersonalDesktop(origin) { fixture.personal(origin, it) }.use { desktop ->
            val bootstrap = desktop.launch.fragment.substringAfter("personal=")
            val port = bootstrap.substringBefore(".")
            val ticket = bootstrap.substringAfter(".")
            val client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY).build()
            fun send(path: String, tab: String, body: String, from: String = origin, status: Int = 200): String {
                val request = HttpRequest.newBuilder(URI("http://127.0.0.1:$port/$path"))
                    .header("Origin", from).header("X-WordPerch-Tab", tab).header("Content-Type", "application/json")
                    .POST(HttpRequest.BodyPublishers.ofString(body)).build()
                val response = client.send(request, HttpResponse.BodyHandlers.ofString())
                assertEquals(status, response.statusCode())
                if (status == 200) assertEquals("no-store", response.headers().firstValue("Cache-Control").get())
                return response.body().also { assertFalse("fixture-secret" in it) }
            }
            send("attach", ticket, "{}", "http://127.0.0.1:20000", 403)
            send("attach", "other", "{}", status = 403)
            val access = send("attach", ticket, "{}")
            assertNotEquals(ticket, access)
            send("attach", ticket, "{}", status = 403)
            val connect = AccountCommand("reader", Provider.CHATGPT, AccountAction.CONNECT)
            val body = Json.encodeToString(connect)
            send("account", ticket, body, status = 403)
            send("account", access, body, "https://other.test", 403)
            send("account", access, body.dropLast(1) + ""","prompt":"no"}""", status = 403)
            assertEquals(AccountState.PLAN, Json.decodeFromString<AccountResult>(send("account", access, body)).state)
            send("account", access, Json.encodeToString(connect.copy(reader = "other")), status = 403)
            val revoke = Json.encodeToString(connect.copy(action = AccountAction.REVOKE))
            assertEquals(Notice.REVOKED, Json.decodeFromString<AccountResult>(send("account", access, revoke)).notice)
        }
    }

    @Test fun cancelCanStopPendingBrowserAndDoesNotAuthorizeASubsequentCallback() {
        val opened = CountDownLatch(1)
        val runtime = PersonalRuntime("https://reader.test", "reader", TestVault(), Browser { opened.countDown() }) {
            Transport { error("no provider requests") }
        }
        val command = AccountCommand("reader", Provider.CHATGPT, AccountAction.CONNECT)
        val executor = Executors.newSingleThreadExecutor()
        try {
            val pending = executor.submit<AccountResult> { runtime.run(command) }
            assertTrue(opened.await(3, TimeUnit.SECONDS))
            assertEquals(Notice.BUSY, runtime.run(command).notice)
            runtime.run(command.copy(action = AccountAction.CANCEL))
            assertEquals(AccountResult(AccountState.SIGNED_OUT, Notice.CANCELLED), pending.get(3, TimeUnit.SECONDS))
        } finally { executor.shutdownNow() }
    }
}
