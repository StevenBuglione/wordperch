package com.wordperch.app

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.os.Bundle
import android.speech.RecognizerIntent
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.coroutines.CompletableDeferred
import androidx.activity.ComponentActivity
import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedCallback
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.platform.LocalWindowInfo
import wordperch.ui.screens.WordPerchApp

class MainActivity : ComponentActivity() {
    private var heard: CompletableDeferred<String?>? = null
    // The system's own speech prompt: it asks for the microphone itself, so the app needs no permission.
    private val recognize = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val words = result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()
        heard?.complete(if (result.resultCode == RESULT_OK) words else null)
        heard = null
    }

    private val speech: suspend () -> String? = {
        val wait = CompletableDeferred<String?>()
        heard?.complete(null)
        heard = wait
        val ask = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PROMPT, "Search your library")
        if (runCatching { recognize.launch(ask) }.isFailure) wait.complete(null)
        wait.await()
    }

    private var allowed: CompletableDeferred<Boolean>? = null
    private val alertPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        allowed?.complete(ok)
        allowed = null
    }
    private val askAlerts: suspend () -> Boolean = {
        val wait = CompletableDeferred<Boolean>()
        allowed?.complete(false)
        allowed = wait
        if (android.os.Build.VERSION.SDK_INT < 33 || runCatching { alertPermission.launch(android.Manifest.permission.POST_NOTIFICATIONS) }.isFailure) wait.complete(false)
        wait.await()
    }

    private var hearing: CompletableDeferred<Boolean>? = null
    private val microphonePermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        hearing?.complete(ok)
        hearing = null
    }
    private val askMicrophone: suspend () -> Boolean = {
        val wait = CompletableDeferred<Boolean>()
        hearing?.complete(false)
        hearing = wait
        if (runCatching { microphonePermission.launch(android.Manifest.permission.RECORD_AUDIO) }.isFailure) wait.complete(false)
        wait.await()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val transparent = androidx.activity.SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(statusBarStyle = transparent, navigationBarStyle = transparent)
        val model = (application as WordPerchApplication).model
        (model.platform as? AndroidPlatform)?.speech = speech
        (model.platform as? AndroidPlatform)?.askAlerts = askAlerts
        (model.platform as? AndroidPlatform)?.askMicrophone = askMicrophone
        (model.platform as? AndroidPlatform)?.window = this
        // System Back and the remote's Back key move back through the app before leaving it. The predictive back
        // gesture (Android 14 and later) drives the app's own back swipe (#102): the screen follows the gesture
        // and the one beneath shows through; letting go commits, as the system decides, and cancelling springs back.
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackStarted(backEvent: BackEventCompat) { model.swipe.begin() }
            override fun handleOnBackProgressed(backEvent: BackEventCompat) { model.swipe.drag(backEvent.progress) }
            override fun handleOnBackCancelled() { model.swipe.end(false) }
            override fun handleOnBackPressed() {
                if (model.swipe.active) model.swipe.end(true)
                else if (!model.back()) finish()
            }
        })
        // Development builds: `am start -S -n com.wordperch.app/.MainActivity --es wp.tour library`
        // opens a screen directly, for screenshot tours. Release builds ignore it.
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) {
            intent.getStringExtra("wp.tour")?.let { model.tour = it }
            intent.getStringExtra("wp.heard")?.let { (model.platform as? AndroidPlatform)?.heard = it }
        }
        openFrom(intent)
        setContent {
            // Window size can cross the split-layout threshold without an
            // activity restart. Keep the reader and pending account work alive.
            val window = LocalWindowInfo.current.containerDpSize
            SideEffect { (model.platform as? AndroidPlatform)?.resize(window) }
            WordPerchApp(model)
        }
    }

    // An alert opens the Inbox, whether WordPerch was closed or already showing.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openFrom(intent)
    }

    private fun openFrom(intent: Intent?) {
        if (intent?.getStringExtra("wp.open") != "inbox") return
        intent.removeExtra("wp.open")
        val model = (application as WordPerchApplication).model
        model.openInboxWhenReady()
    }

    override fun onDestroy() {
        val platform = (application as WordPerchApplication).model.platform as? AndroidPlatform
        if (platform?.speech === speech) platform.speech = null
        if (platform?.askAlerts === askAlerts) platform.askAlerts = null
        if (platform?.askMicrophone === askMicrophone) platform.askMicrophone = null
        if (platform?.window === this) platform.window = null
        allowed?.complete(false)
        hearing?.complete(false)
        heard?.complete(null)
        super.onDestroy()
    }
}
