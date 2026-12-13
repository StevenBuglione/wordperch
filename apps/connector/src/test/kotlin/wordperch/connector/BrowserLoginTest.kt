package wordperch.connector

import com.nimbusds.oauth2.sdk.pkce.CodeChallenge
import com.nimbusds.oauth2.sdk.pkce.CodeChallengeMethod
import com.nimbusds.oauth2.sdk.pkce.CodeVerifier
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URI
import java.net.URLDecoder
import kotlin.test.*

internal fun query(raw: String) = raw.split('&').associate { entry ->
    fun decode(input: String) = URLDecoder.decode(input, Charsets.UTF_8)
    decode(entry.substringBefore('=')) to decode(entry.substringAfter('='))
}

internal class TestBrowser(
    private val callback: (Map<String, String>) -> String = {
        form("state" to it.getValue("state"), "code" to "fixture-code", "client_id" to "oaiapp_fixture")
    },
) : Browser {
    lateinit var fields: Map<String, String>
    lateinit var target: URI
    var status = 0
    override fun open(url: URI) {
        target = url
        fields = query(url.rawQuery)
        val redirect = fields["callback_url"] ?: fields.getValue("redirect_uri")
        val connection = URI("$redirect?${callback(fields)}").toURL().openConnection(Proxy.NO_PROXY) as HttpURLConnection
        connection.connectTimeout = 2000
        connection.readTimeout = 2000
        status = connection.responseCode
        assertEquals("no-store", connection.getHeaderField("Cache-Control"))
        val body = (connection.errorStream ?: connection.inputStream).bufferedReader().use { it.readText() }
        val policy = connection.getHeaderField("Content-Security-Policy")
        val proof = body.substringAfter("<script nonce=\"").substringBefore("\"")
        assertTrue(proof.matches(Regex("[a-zA-Z0-9_-]{43}")))
        assertTrue("script-src 'nonce-$proof'" in policy && "default-src 'none'" in policy)
        assertTrue("history.replaceState(null, '', location.pathname)" in body)
        assertEquals("no-referrer", connection.getHeaderField("Referrer-Policy"))
        assertFalse(body.contains("fixture-code"))
        assertFalse(body.contains(fields.getValue("state")))
        connection.disconnect()
    }

    fun verify(verifier: String) {
        assertEquals("S256", fields["code_challenge_method"])
        assertEquals(CodeChallenge.compute(CodeChallengeMethod.S256, CodeVerifier(verifier)).value, fields["code_challenge"])
        assertFalse(target.toString().contains(verifier))
    }
}

class BrowserLoginTest {
    @Test fun actualLoopbackAndSingleUseProof() {
        val browser = TestBrowser()
        val flow = BrowserLogin(browser)
        val auth = flow.chatGPT("host", null)
        assertEquals(200, browser.status)
        assertEquals("https://auth.openai.com/api/accounts/authorize", browser.target.toString().substringBefore('?'))
        assertEquals("dynamic_agent_client", browser.fields["client_id"])
        assertEquals("WordPerch", browser.fields["agent_name_hint"])
        assertEquals("host", browser.fields["ext_agent_host_id"])
        assertEquals(RESOURCE, browser.fields["resource"])
        assertEquals("127.0.0.1", URI(auth.redirect).host)
        assertEquals("/auth/callback", URI(auth.redirect).path)
        assertEquals("oaiapp_fixture", auth.client)
        browser.verify(auth.verifier)
        assertFails { flow.chatGPT("host", null) }
        val first = browser.fields
        assertFails { browser.open(browser.target) }
        BrowserLogin(browser).chatGPT("host", Registration("oaiapp_fixture", "reader"))
        assertEquals("oaiapp_fixture", browser.fields["client_id"])
        assertNull(browser.fields["agent_name_hint"])
        for (field in listOf("nonce", "state", "code_challenge")) assertNotEquals(first[field], browser.fields[field])
    }

    @Test fun openRouterUsesAnIdentifiableKeyLabelAndOneCentLimit() {
        val browser = TestBrowser { form("state" to it.getValue("state"), "code" to "fixture-code") }
        val auth = BrowserLogin(browser).openRouter(1)
        assertEquals("https://openrouter.ai/auth", browser.target.toString().substringBefore('?'))
        assertEquals("WordPerch test", browser.fields["key_label"])
        assertEquals("0.01", browser.fields["limit"])
        assertEquals("localhost", URI(auth.redirect).host)
        browser.verify(auth.verifier)
    }

    @Test fun malformedDeniedOrMismatchedCallbackNeverIssuesACode() {
        for (suffix in listOf(
            "code=c", "error=access_denied", "error=access_denied&code=c&client_id=x", "code=c&client_id=dynamic_agent_client",
            "code=c&client_id=x&state=again", "code=c&code=another&client_id=x", "client_id=x&code=",
            "code=c&client_id=x&iss=https%3A%2F%2Finvalid.test",
        )) {
            val browser = TestBrowser { "state=${it["state"]}&$suffix" }
            assertFailsWith<ProviderFailure> { BrowserLogin(browser).chatGPT("host", null) }
            assertEquals(400, browser.status)
        }
        assertFailsWith<ProviderFailure> {
            BrowserLogin(TestBrowser()).chatGPT("host", Registration("different", "reader"))
        }
        for (reply in listOf("state=wrong&code=c", "error=access_denied", "code=c")) {
            assertFailsWith<ProviderFailure> { BrowserLogin(TestBrowser { reply }).openRouter(25) }
        }
    }

    @Test fun cancelledAndExpiredAttemptsCannotResume() {
        var opened = false
        val browser = Browser { opened = true }
        val flow = BrowserLogin(browser)
        flow.close()
        assertFails { flow.openRouter(1) }
        assertFalse(opened)
        assertFailsWith<ProviderFailure> { BrowserLogin(browser, 0).openRouter(1) }
        assertTrue(opened)
    }
}
