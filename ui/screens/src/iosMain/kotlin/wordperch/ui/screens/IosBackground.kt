package wordperch.ui.screens

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import platform.UIKit.UIApplication
import platform.UIKit.registerForRemoteNotifications
import wordperch.client.PushConfig

/**
 * iPhone and iPad while WordPerch is closed. iOS lets an app look for news now and then (background app refresh),
 * which needs nothing from the owner. If the owner also runs the relay with their Apple push key, the server wakes
 * the app through it when there is news; the relay is only told the device's token, never what the news is.
 */
internal object IosPush : PushChannel {
    private var waiting: CompletableDeferred<String?>? = null

    override val route = "your server's relay, which wakes WordPerch to check"
    override val unavailableHint = "Your server's owner can turn on its relay for faster alerts on iPhone and iPad."

    override suspend fun subscribe(config: PushConfig): PushEndpoint? {
        if (!config.relay) return null
        val wait = CompletableDeferred<String?>()
        waiting = wait
        UIApplication.sharedApplication.registerForRemoteNotifications()
        val token = withTimeoutOrNull(20_000) { wait.await() }
        waiting = null
        return token?.let { PushEndpoint("relay", it) }
    }

    /** From the app delegate: the device token as hex, or null when iOS couldn't register (no push entitlement). */
    fun token(hex: String?) { waiting?.complete(hex?.lowercase()?.takeIf { Regex("[0-9a-f]{64,200}").matches(it) }) }
}

/** Called by the Swift app delegate with the APNs device token, or null when registration failed. */
@Suppress("unused")
fun pushToken(hex: String?) = IosPush.token(hex)

/** Whether the app should ask iOS for background refresh: some kind of alert is on for this device. */
@Suppress("unused")
fun backgroundChecksWanted(): Boolean {
    val alerts = DeviceAlerts(IosPlatform())
    return alerts.enabled && alerts.alerting().isNotEmpty()
}

/** One background check, for background app refresh or a relay's wake-up; [done] says whether the server answered. */
@Suppress("unused")
fun checkInboxInBackground(done: (Boolean) -> Unit) {
    MainScope().launch { done(runCatching { DeviceAlerts.checkInBackground(IosPlatform()) }.getOrDefault(false)) }
}
