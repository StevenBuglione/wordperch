package com.wordperch.app

import android.app.Activity
import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.security.GeneralSecurityException
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec

class LockBridge(private val activity: Activity, messenger: BinaryMessenger, private val storing: Executor) {
    private val channel = MethodChannel(messenger, "wordperch/lock")
    private val work = Executors.newSingleThreadExecutor()
    private val settings = activity.getSharedPreferences("wordperch", Context.MODE_PRIVATE)
    private var guarding = false
    private var canvas = 0
    private var cover: View? = null

    init {
        channel.setMethodCallHandler(::handle)
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        work.shutdown()
    }

    fun focusChanged(focused: Boolean, prompting: Boolean) {
        if (focused) {
            if (cover != null) channel.invokeMethod("front", null)
        } else if (!prompting && !activity.isInMultiWindowMode) {
            hide()
        }
    }

    fun stopped() = hide()

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        when (call.method) {
            "uptime" -> reply.success(SystemClock.elapsedRealtime())
            "derive" -> derive(call, reply)
            "guard" -> {
                canvas = (call.argument<Number>("canvas")?.toInt() ?: 0) or OPAQUE
                protect(call.argument<Boolean>("on") == true)
                reply.success(null)
            }
            "reveal" -> {
                if (activity.hasWindowFocus() || activity.isInMultiWindowMode) uncover()
                reply.success(null)
            }
            "closed" -> reply.success(null)
            "leave" -> {
                activity.moveTaskToBack(true)
                reply.success(null)
            }
            "unsent" -> storing.execute {
                reply.success(settings.all.filter { (key, value) -> UNSENT.matches(key) && value is String })
            }
            "erase" -> storing.execute {
                val editor = settings.edit()
                settings.all.keys.filter { PERSONAL.containsMatchIn(it) }.forEach(editor::remove)
                if (editor.commit()) reply.success(null) else reply.error("unavailable", null, null)
            }
            else -> reply.notImplemented()
        }
    }

    private fun derive(call: MethodCall, reply: MethodChannel.Result) {
        val password = call.argument<String>("password")
        val salt = call.argument<ByteArray>("salt")
        val rounds = call.argument<Int>("rounds")
        if (password.isNullOrEmpty() || salt == null || salt.isEmpty() || rounds == null || rounds < 1) {
            reply.error("invalid_request", null, null)
            return
        }
        work.execute {
            val rules = PBEKeySpec(password.toCharArray(), salt, rounds, 256)
            val key = try {
                SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(rules).encoded
            } catch (unavailable: GeneralSecurityException) {
                null
            } finally {
                rules.clearPassword()
            }
            activity.runOnUiThread {
                if (key == null) reply.error("unavailable", null, null) else reply.success(key)
            }
        }
    }

    private fun protect(on: Boolean) {
        guarding = on
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            activity.setRecentsScreenshotEnabled(!on)
        } else if (on) {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            activity.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
        if (!on) uncover()
    }

    private fun hide() {
        if (!guarding || cover != null) return
        val page = View(activity)
        page.setBackgroundColor(canvas)
        page.isClickable = true
        page.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        (activity.window.decorView as ViewGroup).addView(
            page,
            ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT),
        )
        cover = page
    }

    private fun uncover() {
        cover?.let { (it.parent as? ViewGroup)?.removeView(it) }
        cover = null
    }

    private companion object {
        const val OPAQUE = 0xff shl 24
        val UNSENT = Regex("(notes|cards)[.]waiting([.].+)?|notes[.]drafts[.].+|places[.]left[.].+|notebook[.]unsent[.].+|chat[.]drafts[.].+|saved[.](books|recordings)")
        val PERSONAL = Regex("^(adding|alerts|push|search|chat|notebook|ask|home|films|fonts|saved|notes|cards|places|reader|listen|comic)[.]")
    }
}
