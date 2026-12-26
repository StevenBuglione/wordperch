package com.wordperch.app

import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import android.view.ViewConfiguration
import android.view.WindowManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.util.TimeZone

class ScreenBridge(private val activity: Activity, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/screen")

    init {
        stayOn(false)
        channel.setMethodCallHandler(::handle)
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        stayOn(false)
    }

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        when (call.method) {
            "stayOn" -> stayOn(call.arguments == true)
            "press" -> KEYS[call.arguments as? String]?.let { press(it, held = call.arguments == "hold") }
            "zone" -> {
                reply.success(TimeZone.getDefault().id)
                return
            }
            else -> {
                reply.notImplemented()
                return
            }
        }
        reply.success(null)
    }

    private fun press(code: Int, held: Boolean) {
        val down = SystemClock.uptimeMillis()
        fun send(action: Int, at: Long) {
            activity.dispatchKeyEvent(KeyEvent(down, at, action, code, 0))
        }
        send(KeyEvent.ACTION_DOWN, down)
        if (!held) {
            send(KeyEvent.ACTION_UP, SystemClock.uptimeMillis())
            return
        }
        Handler(Looper.getMainLooper()).postDelayed(
            { send(KeyEvent.ACTION_UP, SystemClock.uptimeMillis()) },
            ViewConfiguration.getLongPressTimeout() + HOLD_SLACK,
        )
    }

    private companion object {
        const val HOLD_SLACK = 250L
        val KEYS = mapOf(
            "up" to KeyEvent.KEYCODE_DPAD_UP,
            "down" to KeyEvent.KEYCODE_DPAD_DOWN,
            "left" to KeyEvent.KEYCODE_DPAD_LEFT,
            "right" to KeyEvent.KEYCODE_DPAD_RIGHT,
            "ok" to KeyEvent.KEYCODE_DPAD_CENTER,
            "hold" to KeyEvent.KEYCODE_DPAD_CENTER,
            "back" to KeyEvent.KEYCODE_BACK,
        )
    }

    private fun stayOn(on: Boolean) {
        if (on) {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }
}
