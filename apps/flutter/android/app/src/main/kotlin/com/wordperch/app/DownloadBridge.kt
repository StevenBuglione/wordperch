package com.wordperch.app

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.os.Build
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class DownloadBridge(private val activity: Activity, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/downloads")

    init {
        channel.setMethodCallHandler { call, reply ->
            when (call.method) {
                "show" -> reply.success(show(call))
                "hide" -> {
                    DownloadService.hide(activity)
                    reply.success(null)
                }
                else -> reply.notImplemented()
            }
        }
    }

    private fun show(call: MethodCall): Boolean {
        val said = DownloadService.Said(
            call.argument<String>("id") ?: return false,
            call.argument<String>("title") ?: return false,
            call.argument<String>("text") ?: return false,
            call.argument<Int>("percent") ?: return false,
            call.argument<String>("heading") ?: return false,
            call.argument<String>("pause") ?: return false,
        )
        askOnce()
        return DownloadService.show(activity, said) { name, id -> channel.invokeMethod(name, id) }
    }

    private fun askOnce() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || !activity.hasWindowFocus()) return
        val known = activity.getSharedPreferences("wordperch", Activity.MODE_PRIVATE)
        if (known.getBoolean(ASKED, false)) return
        known.edit().putBoolean(ASKED, true).apply()
        val wanted = Manifest.permission.POST_NOTIFICATIONS
        if (activity.checkSelfPermission(wanted) == PackageManager.PERMISSION_GRANTED) return
        activity.requestPermissions(arrayOf(wanted), REQUEST)
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        DownloadService.hide(activity)
    }

    private companion object {
        const val ASKED = "downloads.asked"
        const val REQUEST = 114
    }
}
