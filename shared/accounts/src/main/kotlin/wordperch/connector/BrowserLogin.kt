package wordperch.connector

import com.nimbusds.oauth2.sdk.pkce.CodeChallenge
import com.nimbusds.oauth2.sdk.pkce.CodeChallengeMethod
import com.nimbusds.oauth2.sdk.pkce.CodeVerifier
import java.net.ServerSocket
import java.net.Socket
import java.math.BigDecimal
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.net.URLEncoder
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import wordperch.intelligence.nonce

internal const val ISSUER = "https://auth.openai.com"
internal const val RESOURCE = "https://api.openai.com/v1"
private const val NEW_CLIENT = "dynamic_agent_client"
private const val SCOPES = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct"

internal fun form(vararg fields: Pair<String, String>) = fields.joinToString("&") {
    URLEncoder.encode(it.first, "UTF-8") + "=" + URLEncoder.encode(it.second, "UTF-8")
}

internal fun String.opaque(max: Int = 4096) = also { s ->
    require(s.length in 1..max && s.all { it.code in 33..126 })
}

internal class Authorization(
    val code: String,
    val verifier: String,
    val nonce: String,
    val redirect: String,
    val client: String?,
) {
    override fun toString() = "Authorization(redacted)"
}

internal fun interface Browser {
    fun open(url: URI)
}

/** One short-lived IPv4 listener. No forwarded headers, remote redirect target or caller-specified port. */
internal class BrowserLogin(
    private val browser: Browser,
    private val timeoutSeconds: Long = 180,
    private val keyLabel: String = "WordPerch test",
) : AutoCloseable {
    private val result = CompletableFuture<Authorization>()
    private val started = AtomicBoolean()
    private val state = nonce()
    private val oidcNonce = nonce()
    private val verifier = CodeVerifier()

    fun chatGPT(hostId: String, registration: Registration?): Authorization =
        start("127.0.0.1", "/auth/callback", registration?.client) { callback, challenge ->
            val fields = mutableListOf(
                "client_id" to (registration?.client ?: NEW_CLIENT), "ext_agent_host_id" to hostId,
                "response_type" to "code", "redirect_uri" to callback, "scope" to SCOPES,
                "resource" to RESOURCE, "state" to state, "nonce" to oidcNonce,
                "code_challenge" to challenge, "code_challenge_method" to "S256",
            )
            if (registration == null) fields += "agent_name_hint" to "WordPerch"
            URI(ISSUER + "/api/accounts/authorize?" + form(*fields.toTypedArray()))
        }

    fun openRouter(limitCents: Long): Authorization {
        require(limitCents in 1..99_999_999)
        return start("localhost", "/callback", null) { callback, challenge ->
            URI("https://openrouter.ai/auth?" + form(
                "callback_url" to callback, "code_challenge" to challenge, "code_challenge_method" to "S256",
                "state" to state, "limit" to BigDecimal.valueOf(limitCents, 2).toPlainString(),
                "key_label" to keyLabel,
            ))
        }
    }

    private fun start(
        host: String, path: String, saved: String?, target: (String, String) -> URI,
    ): Authorization {
        check(started.compareAndSet(false, true) && !result.isDone)
        val server = ServerSocket()
        server.bind(InetSocketAddress("127.0.0.1", 0), 4)
        val authority = "$host:${server.localPort}"
        val redirect = "http://$authority$path"
        fun authorize(uri: URI): Authorization {
            require(!uri.isAbsolute && uri.rawAuthority == null && uri.rawPath == path && uri.rawFragment == null)
            val query = requireNotNull(uri.rawQuery)
            require(query.length in 1..8192)
            val fields = mutableMapOf<String, String>()
            for (item in query.split('&')) {
                require('=' in item)
                val name = URLDecoder.decode(item.substringBefore('='), "UTF-8")
                val value = URLDecoder.decode(item.substringAfter('='), "UTF-8")
                require(fields.put(name, value) == null)
            }
            require(fields["state"] == state && "error" !in fields && !result.isDone)
            val client = if (host == "127.0.0.1") {
                require(fields["iss"] == null || fields["iss"] == ISSUER)
                val issued = requireNotNull(fields["client_id"] ?: saved)
                require(issued != NEW_CLIENT && (saved == null || saved == issued))
                require(issued.matches(Regex("[A-Za-z0-9._-]{1,256}")))
                issued
            } else null
            return Authorization(requireNotNull(fields["code"]).opaque(), verifier.value, oidcNonce, redirect, client)
        }

        // The same bounded HTTP loopback receiver on Android and desktop. A request can
        // only finish the one pending exchange. No cookies, redirects, bodies or logging.
        val worker = kotlin.concurrent.thread(isDaemon = true, name = "WordPerch sign-in") {
            try {
                server.accept().use { socket ->
                    socket.soTimeout = 3000
                    val auth = try { authorize(socket.request(authority)) } catch (_: Exception) { null }
                    val status = if (auth == null) "400 Bad Request" else "200 OK"
                    val message = if (auth == null) "Sign-in cancelled. Return to WordPerch."
                        else "Return to WordPerch to check the result. You can close this tab."
                    // Replace this one history entry before drawing the result. Never interpolate
                    // request fields or callback data into the document, even for denial.
                    val proof = nonce()
                    val html = """<!doctype html><html lang="en"><head><meta charset="utf-8">
                        <meta name="viewport" content="width=device-width,initial-scale=1">
                        <meta name="color-scheme" content="dark light">
                        <title>WordPerch</title>
                        <script nonce="$proof">history.replaceState(null, '', location.pathname)</script>
                        </head><body><main><h1>WordPerch</h1><p>$message</p></main></body></html>""".trimIndent()
                    val reply = listOf("HTTP/1.1 $status", "Cache-Control: no-store", "Connection: close",
                        "Content-Type: text/html; charset=utf-8", "Referrer-Policy: no-referrer",
                        "X-Content-Type-Options: nosniff",
                        "Content-Security-Policy: default-src 'none'; script-src 'nonce-$proof'; " +
                            "base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
                        "Content-Length: ${html.encodeToByteArray().size}", "", html).joinToString("\r\n")
                    socket.getOutputStream().write(reply.encodeToByteArray())
                    if (auth != null) result.complete(auth)
                }
            } catch (_: Exception) {
                // Timeout, cancelled listener or malformed request. No callback data leaves the process.
            } finally { result.completeExceptionally(ProviderFailure(Problem.CALLBACK)) }
        }
        try {
            browser.open(target(redirect, CodeChallenge.compute(CodeChallengeMethod.S256, verifier).value))
            return result.get(timeoutSeconds, TimeUnit.SECONDS)
        } catch (_: Exception) {
            throw ProviderFailure(Problem.CALLBACK)
        } finally {
            close()
            server.close()
            worker.interrupt()
        }
    }

    private fun Socket.request(authority: String): URI {
        require(inetAddress.isLoopbackAddress)
        val input = getInputStream().buffered()
        var left = 16384
        fun line(): String = buildString {
            while (true) {
                require(--left >= 0)
                val ch = input.read()
                if (ch == 13) { require(input.read() == 10); break }
                require(ch in 32..126)
                append(ch.toChar())
            }
        }
        val parts = line().split(' ')
        require(parts.size == 3 && parts.first() == "GET" && parts.last() == "HTTP/1.1")
        var host = false
        while (true) {
            val header = line()
            if (header.isEmpty()) break
            require(':' in header && !header.startsWith(' '))
            when (header.substringBefore(':').lowercase()) {
                "host" -> { require(!host && header.substringAfter(':').trim() == authority); host = true }
                "transfer-encoding", "content-length" -> error("Unexpected body")
            }
        }
        require(host)
        return URI(parts[1])
    }

    override fun close() { result.cancel(false) }
}
