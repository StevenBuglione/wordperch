package com.wordperch.tv

import android.app.Activity
import android.os.Bundle
import android.view.KeyEvent
import android.view.View
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient

/** Local-only review of the editable TV design with real Android remote input. */
class DesignReviewActivity : Activity() {
    private lateinit var browser: WebView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or
            View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        browser = WebView(this)
        if (android.os.Build.HARDWARE in setOf("ranchu", "goldfish")) browser.setLayerType(View.LAYER_TYPE_SOFTWARE, null)
        browser.settings.apply {
            javaScriptEnabled = true
            cacheMode = android.webkit.WebSettings.LOAD_NO_CACHE
            domStorageEnabled = true
            useWideViewPort = true
            allowFileAccess = false
            allowContentAccess = false
        }
        browser.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                request.url.scheme != "http" || request.url.host != "127.0.0.1" || request.url.port != 8246
        }
        setContentView(browser)
        browser.requestFocus()
        val state = intent.getStringExtra("scenario").orEmpty()
        val url = if (state.isBlank()) "http://127.0.0.1:8246/" else
            "http://127.0.0.1:8246/?sample=1#" + android.net.Uri.encode(state)
        browser.loadUrl(url)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            if (event.action == KeyEvent.ACTION_DOWN) {
                browser.evaluateJavascript(
                    "document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}))",
                    null
                )
            }
            return true
        }
        if (event.keyCode == KeyEvent.KEYCODE_DPAD_CENTER) {
            return super.dispatchKeyEvent(KeyEvent(event.downTime, event.eventTime, event.action,
                KeyEvent.KEYCODE_ENTER, event.repeatCount, event.metaState))
        }
        return super.dispatchKeyEvent(event)
    }

    override fun onDestroy() {
        browser.destroy()
        super.onDestroy()
    }
}
