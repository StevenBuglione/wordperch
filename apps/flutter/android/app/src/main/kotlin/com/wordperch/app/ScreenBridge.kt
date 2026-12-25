package com.wordperch.app

import android.app.Activity
import android.view.WindowManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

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
        if (call.method != "stayOn") {
            reply.notImplemented()
            return
        }
        stayOn(call.arguments == true)
        reply.success(null)
    }

    private fun stayOn(on: Boolean) {
        if (on) {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }
}
