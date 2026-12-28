package com.wordperch.app

import android.content.SharedPreferences
import android.os.Handler
import android.os.Looper
import io.flutter.plugin.common.MethodChannel
import java.util.concurrent.Executors

internal object SettledWrites {
    fun interface Answer {
        fun give(reachedTheDisk: Boolean)
    }

    private val disk = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    @JvmStatic
    fun settle(reply: MethodChannel.Result, vararg settings: SharedPreferences) = answer({ reachedTheDisk ->
        if (reachedTheDisk) reply.success(null) else reply.error("queue_write_failed", null, null)
    }, *settings)

    @JvmStatic
    fun answer(answer: Answer, vararg settings: SharedPreferences) {
        disk.execute {
            val reachedTheDisk = settings.map { it.edit().commit() }.all { it }
            main.post { answer.give(reachedTheDisk) }
        }
    }
}
