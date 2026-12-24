package com.wordperch.app

import android.app.ActivityManager
import android.app.ActivityManager.RunningAppProcessInfo
import android.app.Application
import android.app.ApplicationExitInfo
import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import androidx.annotation.RequiresApi
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel
import java.util.concurrent.Executors

class DiagnosticsBridge(private val context: Context, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/diagnostics")
    private val work = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val kept = keptIn(context)
    private var newest = 0L

    init {
        channel.setMethodCallHandler { call, reply ->
            when (call.method) {
                "lastRun" -> work.execute {
                    val told = lastRun()
                    main.post { reply.success(told) }
                }
                "taken" -> {
                    kept.edit().putLong(SEEN, newest).remove(TYPE).remove(STACK).remove(AT).apply()
                    reply.success(null)
                }
                else -> reply.notImplemented()
            }
        }
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        work.shutdown()
    }

    private fun lastRun(): Map<String, Any?> = mapOf(
        "system" to Build.VERSION.RELEASE,
        "model" to Build.MODEL.replace(Regex("[^A-Za-z0-9._-]+"), "-").take(LONGEST_MODEL),
        "sinceStart" to (SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime()),
        "reports" to reports(),
    )

    private fun reports(): List<Map<String, Any?>> {
        val thrown = thrown()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return listOfNotNull(thrown)
        val seen = kept.getLong(SEEN, 0)
        val manager = context.getSystemService(ActivityManager::class.java)
        val exits = try {
            manager.getHistoricalProcessExitReasons(null, 0, MOST)
        } catch (_: RuntimeException) {
            emptyList()
        }
        newest = maxOf(seen, exits.maxOfOrNull { it.timestamp } ?: 0)
        val ours = exits.filter { it.timestamp > seen && it.processName == Application.getProcessName() }
        val told = ours.mapNotNull(::report)
        return listOfNotNull(thrown) + if (thrown == null) told else told.filter { it["errorType"] != "CRASH" }
    }

    private fun thrown(): Map<String, Any?>? {
        val type = kept.getString(TYPE, null) ?: return null
        val stack = kept.getString(STACK, "").orEmpty().lines().filter(String::isNotBlank)
        return mapOf("kind" to "crash", "at" to kept.getLong(AT, 0), "errorType" to type, "stack" to stack)
    }

    @RequiresApi(Build.VERSION_CODES.R)
    private fun report(exit: ApplicationExitInfo): Map<String, Any?>? {
        val (kind, type) = when (exit.reason) {
            ApplicationExitInfo.REASON_ANR -> "hang" to "ANR"
            ApplicationExitInfo.REASON_CRASH -> "crash" to "CRASH"
            ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "crash" to "CRASH"
            ApplicationExitInfo.REASON_CRASH_NATIVE -> "crash" to "CRASH_NATIVE"
            ApplicationExitInfo.REASON_LOW_MEMORY -> {
                if (exit.importance > RunningAppProcessInfo.IMPORTANCE_VISIBLE) return null
                "memory_stop" to "LOW_MEMORY"
            }
            else -> return null
        }
        val stack = if (exit.reason == ApplicationExitInfo.REASON_ANR) stuck(exit) else emptyList()
        return mapOf("kind" to kind, "at" to exit.timestamp, "errorType" to type, "stack" to stack)
    }

    @RequiresApi(Build.VERSION_CODES.R)
    private fun stuck(exit: ApplicationExitInfo): List<String> = try {
        exit.traceInputStream?.bufferedReader()?.useLines { lines ->
            lines.dropWhile { !it.startsWith("\"main\"") }
                .drop(1)
                .takeWhile { it.isNotBlank() }
                .map(String::trim)
                .filter { it.startsWith("at ") }
                .take(FRAMES)
                .toList()
        }.orEmpty()
    } catch (_: java.io.IOException) {
        emptyList()
    }

    companion object {
        private const val SEEN = "seen"
        private const val TYPE = "type"
        private const val STACK = "stack"
        private const val AT = "at"
        private const val MOST = 16
        private const val FRAMES = 64
        private const val LONGEST_MODEL = 40
        private var watching = false

        private fun keptIn(context: Context): SharedPreferences =
            context.applicationContext.getSharedPreferences("wordperch.diagnostics", Context.MODE_PRIVATE)

        private fun places(error: Throwable): String =
            generateSequence(error) { it.cause }
                .take(3)
                .toList()
                .asReversed()
                .flatMap { it.stackTrace.asList() }
                .take(FRAMES)
                .joinToString("\n") { "at $it" }

        @JvmStatic
        fun watch(context: Context) {
            if (watching) return
            watching = true
            val before = Thread.getDefaultUncaughtExceptionHandler()
            val kept = keptIn(context)
            Thread.setDefaultUncaughtExceptionHandler { thread, error ->
                try {
                    kept.edit()
                        .putString(TYPE, error.javaClass.simpleName)
                        .putString(STACK, places(error))
                        .putLong(AT, System.currentTimeMillis())
                        .commit()
                } finally {
                    before?.uncaughtException(thread, error)
                }
            }
        }
    }
}
