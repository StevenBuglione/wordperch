package com.wordperch.app

import android.content.Context
import android.util.Log
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.StandardMethodCodec
import java.security.KeyStore

class TvVaultBridge(private val context: Context, messenger: BinaryMessenger) {
    private val channel = MethodChannel(
        messenger,
        "wordperch/vault",
        StandardMethodCodec.INSTANCE,
        messenger.makeBackgroundTaskQueue(),
    )
    private val state = context.getSharedPreferences("wordperch.vault", Context.MODE_PRIVATE)

    init {
        channel.setMethodCallHandler(::handle)
    }

    fun dispose() = channel.setMethodCallHandler(null)

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        when (call.method) {
            "state" -> reply.success(mapOf(
                CURRENT to nameOf(CURRENT),
                BEGUN to nameOf(BEGUN),
                EXCEPT to state.getString(EXCEPT, null),
            ))
            "begin" -> begin(call.arguments as? String, reply)
            "settle" -> settle(reply)
            "drop" -> drop(reply)
            else -> reply.notImplemented()
        }
    }

    private fun number(which: String) = state.getInt(which, 0)

    private fun name(number: Int) = "wordperch.vault.$number"

    private fun nameOf(which: String) = number(which).takeIf { it > 0 }?.let(::name)

    private fun begin(except: String?, reply: MethodChannel.Result) {
        val next = number(LAST) + 1
        remove(name(next))
        val kept = state.edit().putInt(LAST, next).putInt(BEGUN, next).putString(EXCEPT, except).commit()
        if (kept) reply.success(name(next)) else fail(reply)
    }

    private fun settle(reply: MethodChannel.Result) {
        val next = number(BEGUN)
        if (next == 0 || !files(name(next)).all { context.getSharedPreferences(it, Context.MODE_PRIVATE).edit().commit() }) {
            fail(reply)
            return
        }
        if (!state.edit().putInt(CURRENT, next).remove(BEGUN).remove(EXCEPT).commit()) {
            fail(reply)
            return
        }
        reply.success(null)
        (0 until next).forEach { remove(if (it == 0) null else name(it)) }
    }

    private fun drop(reply: MethodChannel.Result) {
        val begun = nameOf(BEGUN)
        if (begun != null) remove(begun)
        if (state.edit().remove(BEGUN).remove(EXCEPT).commit()) reply.success(null) else fail(reply)
    }

    private fun fail(reply: MethodChannel.Result) = reply.error("unavailable", null, null)

    private fun remove(name: String?) {
        files(name).reversed().forEach(context::deleteSharedPreferences)
        try {
            val keys = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
            val end = if (name == null) "" else ".$name"
            KEYS.map { context.packageName + it + end }.filter(keys::containsAlias).forEach(keys::deleteEntry)
        } catch (unavailable: Exception) {
            Log.w("WordPerch", "An old key could not be removed", unavailable)
        }
    }

    companion object {
        private const val CURRENT = "current"
        private const val BEGUN = "begun"
        private const val LAST = "last"
        private const val EXCEPT = "except"
        private val KEYS = listOf(".FlutterSecureStoragePluginKey", ".FlutterSecureStoragePluginKeyOAEP")

        @JvmStatic
        fun files(name: String?): List<String> {
            val data = name ?: "FlutterSecureStorage"
            val keys = if (name == null) "FlutterSecureKeyStorage" else "FlutterSecureKeyStorage:$name"
            return listOf(keys, "FlutterSecureStorageConfiguration:$data", data)
        }
    }
}
