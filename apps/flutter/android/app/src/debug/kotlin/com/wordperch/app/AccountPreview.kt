package com.wordperch.app

import android.content.Context
import android.content.pm.PackageManager
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel
import kotlinx.coroutines.*
import kotlinx.serialization.json.Json
import wordperch.connector.AndroidAccounts
import wordperch.study.providers.*

/** One engine owns its pending sign-in. Browser callbacks and the encrypted
 * Android vault remain inside the platform implementation used by both apps. */
internal object AccountPreview {
    @JvmStatic
    fun attach(context: Context, messenger: BinaryMessenger): Runnable? {
        if (context.packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK)) return null
        val channel = MethodChannel(messenger, "wordperch/account-preview")
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        var current: AndroidAccounts? = null
        var owner: Pair<String, String>? = null
        var pending: AccountCommand? = null

        channel.setMethodCallHandler { call, result ->
            if (call.method != "account") {
                result.notImplemented()
                return@setMethodCallHandler
            }
            scope.launch {
                var started: AccountCommand? = null
                try {
                    val origin = requireNotNull(call.argument<String>("server"))
                    val raw = requireNotNull(call.argument<String>("command"))
                    require(raw.length <= 512)
                    val command = Json.decodeFromString<AccountCommand>(raw)
                    val key = origin to command.reader
                    if (owner != key) {
                        check(pending == null)
                        current = AndroidAccounts(context, origin, command.reader)
                        owner = key
                    }
                    val accounts = checkNotNull(current)
                    require(command.provider in accounts.supported)
                    if (command.action == AccountAction.CONNECT) {
                        check(pending == null)
                        started = command
                        pending = command
                    }
                    val reply = when (command.action) {
                        AccountAction.PREFER_MODEL -> accounts.preferPlanModel(command.slot, requireNotNull(command.choice))
                        else -> accounts.perform(command.provider, command.action, command.slot)
                    }
                    result.success(if (owner == key) Json.encodeToString(reply) else null)
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    result.success(null)
                } finally {
                    if (started != null && pending === started) pending = null
                }
            }
        }
        return Runnable {
            channel.setMethodCallHandler(null)
            val accounts = current
            val command = pending
            scope.cancel()
            if (accounts != null && command != null) {
                CoroutineScope(Dispatchers.IO).launch {
                    runCatching { accounts.perform(command.provider, AccountAction.CANCEL, command.slot) }
                }
            }
        }
    }
}
