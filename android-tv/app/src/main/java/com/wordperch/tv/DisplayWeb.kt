package com.wordperch.tv

import android.annotation.SuppressLint
import android.net.Uri
import android.net.http.SslError
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.tv.material3.Button
import androidx.tv.material3.Text

internal fun displayUrl(value: String): String? {
    val raw = value.trim()
    val candidate = runCatching { java.net.URI(raw) }.getOrNull() ?: return null
    val host = candidate.host ?: return null
    if (candidate.rawUserInfo != null || candidate.rawQuery != null || candidate.rawFragment != null) return null
    val debugLocal = BuildConfig.DEBUG && candidate.scheme == "http" && host in setOf("127.0.0.1", "10.0.2.2")
    if (candidate.scheme != "https" && !debugLocal) return null
    val path = candidate.rawPath.trimEnd('/')
    if (path.isNotEmpty() && !Regex("(/[A-Za-z0-9_-]+)+").matches(path)) return null
    return "${candidate.scheme}://${candidate.rawAuthority}$path/reader/?display=1"
}

@SuppressLint("SetJavaScriptEnabled", "AddJavascriptInterface")
@Composable
internal fun DisplayWeb(address: String, close: () -> Unit) {
    val context = LocalContext.current
    val url = remember(address) { requireNotNull(displayUrl(address)) }
    val origin = remember(url) { Uri.parse(url) }
    var failed by remember(url) { mutableStateOf(false) }
    val web = remember(url) {
        WebView(context).apply {
            if (android.os.Build.HARDWARE in setOf("ranchu", "goldfish"))
                setLayerType(android.view.View.LAYER_TYPE_SOFTWARE, null)
            settings.javaScriptEnabled = true
            settings.allowFileAccess = false
            settings.allowContentAccess = false
            settings.mixedContentMode = android.webkit.WebSettings.MIXED_CONTENT_NEVER_ALLOW
            CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)
            // A same-origin fetch completes pairing after onPageFinished has fired.
            addJavascriptInterface(object {
                @JavascriptInterface fun storePairing() { CookieManager.getInstance().flush() }
            }, "WordPerchDisplay")
            isFocusableInTouchMode = true
            webViewClient = object : WebViewClient() {
                private fun allowed(request: WebResourceRequest): Boolean {
                    val target = request.url
                    return target.scheme == origin.scheme && target.encodedAuthority == origin.encodedAuthority
                }

                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
                    !allowed(request) || request.url.path != origin.path || request.url.getQueryParameter("display") != "1"

                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? =
                    if (allowed(request)) null else WebResourceResponse("text/plain", "UTF-8", 403, "Unavailable", emptyMap(), null)

                override fun onPageFinished(view: WebView, current: String) {
                    if (current == url) CookieManager.getInstance().flush()
                }

                override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
                    if (request.isForMainFrame) failed = true
                }

                override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, response: WebResourceResponse) {
                    if (request.isForMainFrame) failed = true
                }

                override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
                    handler.cancel()
                    failed = true
                }
            }
        }
    }
    if (failed) Column(Modifier.fillMaxSize().padding(48.dp), verticalArrangement = Arrangement.spacedBy(20.dp, Alignment.CenterVertically)) {
        Text("Could not open the WordPerch server. Check the address and certificate.")
        Button(onClick = { failed = false; web.loadUrl(url) }) { Text("Retry") }
        Button(onClick = close) { Text("Back to settings") }
    } else AndroidView(factory = { web.also { if (it.url == null) it.loadUrl(url); it.requestFocus() } }, Modifier.fillMaxSize())
    BackHandler(onBack = close)
    DisposableEffect(web) { onDispose { CookieManager.getInstance().flush(); web.destroy() } }
}
