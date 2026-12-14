package wordperch.ui.screens

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import wordperch.client.InboxItem
import wordperch.client.PushConfig
import wordperch.client.PushDeviceInput
import wordperch.client.PushMessage
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.tokens.Device
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_alerts_closed_background
import wordperch.ui.screens.resources.app_alerts_closed_failed
import wordperch.ui.screens.resources.app_alerts_closed_none
import wordperch.ui.screens.resources.app_alerts_closed_none_phone
import wordperch.ui.screens.resources.app_alerts_closed_off
import wordperch.ui.screens.resources.app_alerts_closed_on
import wordperch.ui.screens.resources.app_alerts_closed_unavailable
import wordperch.ui.screens.resources.app_alerts_closed_unavailable_hint
import wordperch.ui.screens.resources.app_alerts_kind_admin
import wordperch.ui.screens.resources.app_alerts_kind_new_books
import wordperch.ui.screens.resources.app_alerts_kind_xray
import wordperch.ui.screens.resources.app_alerts_off
import wordperch.ui.screens.resources.app_alerts_quiet_21_7
import wordperch.ui.screens.resources.app_alerts_quiet_22_7
import wordperch.ui.screens.resources.app_alerts_quiet_23_8
import wordperch.ui.screens.resources.app_alerts_reminder_19
import wordperch.ui.screens.resources.app_alerts_reminder_20
import wordperch.ui.screens.resources.app_alerts_reminder_21
import wordperch.ui.screens.resources.app_alerts_reminder_22
import wordperch.ui.screens.resources.app_alerts_route_every
import wordperch.ui.screens.resources.app_alerts_route_inbox
import wordperch.ui.screens.resources.app_alerts_route_phone
import wordperch.ui.screens.resources.app_alerts_through_server
import wordperch.ui.screens.resources.app_reminder_book
import wordperch.ui.screens.resources.app_reminder_library
import wordperch.ui.screens.resources.app_reminder_title
import wordperch.ui.screens.i18n.tr

/**
 * How a device hears about news while WordPerch is closed. A browser uses its push service (Web Push), an Android
 * device the UnifiedPush distributor the reader installed, an iPhone or iPad the owner's relay. Messages to a browser
 * or distributor are encrypted for this device alone; the relay is told only which device to wake.
 */
interface PushChannel {
    /** How Settings names the route news takes, for example "your browser's push service". */
    val route: String
    /** Subscribes this device; null when it can't now (no distributor, permission refused, relay off). */
    suspend fun subscribe(config: PushConfig): PushEndpoint?
    /** Lets the subscription go, when every kind of alert is off or the reader signs out. */
    suspend fun unsubscribe() {}
    /** What the reader can do when [subscribe] found no way, for example installing a distributor. */
    val unavailableHint: String get() = ""
}

/** Where the server sends this device's alerts: transport is webpush, unifiedpush or relay. */
data class PushEndpoint(val transport: String, val endpoint: String, val p256dh: String? = null, val auth: String? = null)

/**
 * Alerts on this device (F-20). Where each kind of news goes (every screen, phones only, the Inbox only), quiet hours,
 * holding alerts while reading and the reading reminder follow the reader's account; this device keeps only whether it
 * alerts at all. While WordPerch is open, the app reads the Inbox every few minutes. While it is closed, the server
 * pushes news through this device's [PushChannel]; where there is none, the device checks in the background as often
 * as its system allows. Held news still waits in the Inbox.
 */
class DeviceAlerts(private val platform: Platform) {
    private val store = platform.store

    /** The kinds of news, as Settings names them, and the Inbox kinds each covers. Read each time, in the language shown. */
    val kinds: List<Triple<String, String, Set<String>>> get() = listOf(
        Triple("newBooks", tr(Res.string.app_alerts_kind_new_books), setOf("book", "books")),
        Triple("xray", tr(Res.string.app_alerts_kind_xray), setOf("xray")),
        Triple("admin", tr(Res.string.app_alerts_kind_admin), setOf("admin", "reply")),
    )
    val routeChoices: List<Pair<String, String>> get() = listOf("every" to tr(Res.string.app_alerts_route_every),
        "phone" to tr(Res.string.app_alerts_route_phone), "inbox" to tr(Res.string.app_alerts_route_inbox), "off" to tr(Res.string.app_alerts_off))
    val quietChoices: List<Pair<String, String>> get() = listOf("off" to tr(Res.string.app_alerts_off), "21-7" to tr(Res.string.app_alerts_quiet_21_7),
        "22-7" to tr(Res.string.app_alerts_quiet_22_7), "23-8" to tr(Res.string.app_alerts_quiet_23_8))
    val reminderChoices: List<Pair<String, String>> get() = listOf("off" to tr(Res.string.app_alerts_off),
        "19:00" to tr(Res.string.app_alerts_reminder_19), "20:00" to tr(Res.string.app_alerts_reminder_20),
        "21:00" to tr(Res.string.app_alerts_reminder_21), "22:00" to tr(Res.string.app_alerts_reminder_22))

    /** What this device is to the server's routing: phone, tablet or computer. A TV never alerts. */
    val form: String? = when (platform.device) { Device.PHONE -> "phone"; Device.TABLET -> "tablet"; Device.WEB -> "computer"; Device.TV -> null }

    private var version by mutableStateOf(0)

    /** One of the reader's notification choices, as last read from their account; kept so a closed app follows it. */
    fun pref(name: String): String { version; return store.get("alerts.pref.$name") ?: DEFAULTS[name] ?: "off" }

    /** Keeps the reader's notification choices from their account. */
    fun remember(prefs: Map<String, String>) {
        prefs.filterKeys { it.startsWith("notify.") }.forEach { (k, v) -> store.put("alerts.pref.$k", v) }
        version++
    }

    /** Whether this device alerts at all. */
    val enabled: Boolean get() { version; return store.get("alerts.device") == "on" }

    /** Turns this device's alerts on, asking the system first; false when the system said no. */
    suspend fun enable(on: Boolean): Boolean {
        if (on && !platform.allowAlerts()) return false
        // Alerts start from now: news already in the Inbox doesn't all arrive at once.
        if (on && store.get("alerts.seen") == null) store.put("alerts.seen", nowSeconds().toString())
        store.put("alerts.device", if (on) "on" else "off")
        version++
        return true
    }

    /** The Inbox kinds that alert on this device, by the reader's routing. */
    fun alerting(): Set<String> = kinds.filter { (name, _, _) ->
        when (pref("notify.$name")) { "every" -> true; "phone" -> form == "phone"; else -> false }
    }.flatMap { it.third }.toSet()

    /** What [kind]'s route means for this device, for Settings. */
    fun reaches(route: String): Boolean = route == "every" || (route == "phone" && form == "phone")

    val quiet: String get() = pref("notify.quiet")
    val reminder: String get() = pref("notify.reminder")
    /** Whether this device can carry the reading reminder: phones and tablets schedule it themselves. */
    val reminds: Boolean get() = platform.remindsLocally && (form == "phone" || form == "tablet")

    /**
     * Whether news reaches this device while WordPerch is closed: on (pushed), off (this device's alerts are off),
     * none (no kind is routed to this device), background (the device checks when its system lets it), unavailable
     * (nothing to push through yet), or failed (the server couldn't be told). Settings says which.
     */
    var closed: String by mutableStateOf(store.get("push.state") ?: "off")
        private set
    private fun closed(state: String) {
        closed = state
        store.put("push.state", state)
        runCatching { platform.backgroundChecks(state == "background") }
    }
    private val syncing = Mutex()

    /** The name the server knows this device's alerts by: made once, kept on the device. */
    val deviceId: String get() = store.get("push.device") ?: buildString {
        val letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_" // i18n-ignore: id alphabet
        repeat(22) { append(letters[kotlin.random.Random.nextInt(letters.length)]) }
    }.also { store.put("push.device", it) }

    /**
     * The reading reminder's next times, as epoch seconds: [time] ("21:00") on each of the next [days] days by this
     * device's clock, skipping today when the reader already read today or the time has passed.
     */
    fun reminderTimes(now: Long = nowSeconds(), time: String = reminder, days: Int = 7): List<Long> {
        val (h, m) = time.split(':').mapNotNull { it.toIntOrNull() }.takeIf { it.size == 2 } ?: return emptyList()
        val offset = platform.utcOffsetMinutes() * 60L
        val local = now + offset
        val today = local - ((local % 86_400 + 86_400) % 86_400)
        val skipToday = store.get("alerts.readDay")?.toLongOrNull() == today / 86_400 || store.get("alerts.remindedDay")?.toLongOrNull() == today / 86_400
        // A system that delivers alarms late may still owe today's reminder a little after its time: keep it, due now.
        return (0..days).map { today + it * 86_400L + h * 3600 + m * 60 - offset }
            .filter { it > now - platform.reminderSlackSeconds && !(skipToday && it < today + 86_400 - offset) }
            .map { maxOf(it, now + 5) }.take(days)
    }

    /** Today's reminder was shown: scheduling again today won't bring it back. */
    fun reminded(now: Long = nowSeconds()) {
        store.put("alerts.remindedDay", ((now + platform.utcOffsetMinutes() * 60L) / 86_400).toString())
    }

    /** Schedules this device's reading reminders afresh, or clears them when there should be none. */
    fun scheduleReminders() {
        val on = enabled && reminds && reminder != "off"
        val book = store.get("alerts.book")
        runCatching {
            platform.scheduleReminders(if (on) reminderTimes() else emptyList(), tr(Res.string.app_reminder_title),
                book?.let { tr(Res.string.app_reminder_book, it) } ?: tr(Res.string.app_reminder_library))
        }
    }

    /** The reader opened [title]: today counts as read, so today's reminder goes, and later ones name this book. */
    fun reading(title: String) {
        val local = nowSeconds() + platform.utcOffsetMinutes() * 60L
        store.put("alerts.readDay", (local / 86_400).toString())
        if (title.isNotBlank()) store.put("alerts.book", title)
        scheduleReminders()
    }

    /**
     * Tells the server what this device wants while WordPerch is closed, after any change in Settings and each time
     * the app starts (push services change endpoints, and the clock may have moved to another time zone).
     */
    suspend fun sync(client: WordPerchClient) = syncing.withLock {
        runCatching { client.preferences() }.onSuccess { remember(it) }
        if (!platform.canAlert || form == null) return@withLock
        scheduleReminders()
        val push = platform.push
        if (!enabled || alerting().isEmpty()) {
            if (store.get("push.registered") != null) {
                runCatching { client.pushRemove(deviceId) }.onSuccess { store.remove("push.registered") }
                runCatching { push?.unsubscribe() }
            }
            closed(if (enabled) "none" else "off")
            return@withLock
        }
        if (push == null) { closed(if (platform.checksInBackground) "background" else "unavailable"); return@withLock }
        try {
            val endpoint = push.subscribe(client.pushConfig())
            if (endpoint == null) { closed(if (platform.checksInBackground) "background" else "unavailable"); return@withLock }
            client.pushRegister(deviceId, PushDeviceInput(platform.deviceName, endpoint.transport, endpoint.endpoint, endpoint.p256dh,
                endpoint.auth, form, platform.utcOffsetMinutes()))
            store.put("push.registered", "1")
            closed("on")
        } catch (e: Throwable) {
            if (e is kotlinx.coroutines.CancellationException) throw e
            closed(if (platform.checksInBackground) "background" else "failed")
        }
    }

    /** Before signing out: the server stops pushing to this device, and the subscription goes. */
    suspend fun forget(client: WordPerchClient) = syncing.withLock {
        if (store.get("push.registered") != null) runCatching { client.pushRemove(deviceId) }
        store.remove("push.registered")
        runCatching { platform.push?.unsubscribe() }
        runCatching { platform.scheduleReminders(emptyList(), "", "") }
    }

    /** Sends this device one alert through its push route now, so the reader sees alerts work. */
    suspend fun test(client: WordPerchClient): Boolean =
        store.get("push.registered") != null && runCatching { client.pushTest(deviceId) }.getOrDefault(false)

    /** Settings' line for [closed]. */
    fun closedLine(here: String): String = when (closed) {
        "on" -> tr(Res.string.app_alerts_closed_on, platform.push?.route ?: tr(Res.string.app_alerts_through_server))
        "background" -> tr(Res.string.app_alerts_closed_background, here)
        "unavailable" -> platform.push?.let { tr(Res.string.app_alerts_closed_unavailable_hint, here, it.unavailableHint) }
            ?: tr(Res.string.app_alerts_closed_unavailable, here)
        "failed" -> tr(Res.string.app_alerts_closed_failed)
        "none" -> tr(if (form == "phone") Res.string.app_alerts_closed_none_phone else Res.string.app_alerts_closed_none, here)
        else -> tr(Res.string.app_alerts_closed_off, here)
    }

    /**
     * A message pushed while WordPerch may be closed: shown as an alert, and remembered so the open app doesn't
     * alert for the same news again. The server already applied the reader's routing and quiet hours.
     */
    fun pushed(message: PushMessage) {
        if (!platform.canAlert) return
        platform.alert(message.id, message.title, message.body)
        if (message.kind != "test") {
            val seen = store.get("alerts.seen")?.toLongOrNull() ?: 0
            if (message.at > seen) store.put("alerts.seen", message.at.toString())
        }
    }

    /** Whether [hour] (0 to 23, this device's time) falls in quiet hours. */
    fun isQuiet(hour: Int, value: String = quiet): Boolean {
        val (from, to) = value.split('-').mapNotNull { it.toIntOrNull() }.takeIf { it.size == 2 } ?: return false
        return if (from > to) hour >= from || hour < to else hour in from until to
    }

    /** News that is new to this device's alerts: unread, newer than the last alert, of a kind this device shows. */
    fun fresh(items: List<InboxItem>): List<InboxItem> {
        if (!platform.canAlert) return emptyList()
        val seen = store.get("alerts.seen")?.toLongOrNull() ?: return emptyList()
        if (!enabled) return emptyList()
        val allowed = alerting()
        return items.filter { it.unread && it.at > seen && it.kind in allowed }
    }

    /** Whether alerts are held now: while reading (unless the reader chose otherwise), or in quiet hours by this device's clock. */
    fun held(reading: Boolean, now: Long = nowSeconds()): Boolean {
        val hour = ((((now + platform.utcOffsetMinutes() * 60L) / 3600) % 24 + 24) % 24).toInt()
        return (reading && pref("notify.whileReading") != "alert") || isQuiet(hour)
    }

    /** Raises an alert for each fresh item, unless alerts are held. Held news only waits in the Inbox. */
    fun raise(items: List<InboxItem>, reading: Boolean) {
        val fresh = fresh(items)
        if (fresh.isEmpty()) return
        if (!held(reading)) fresh.sortedBy { it.at }.takeLast(3).forEach { platform.alert(it.id, it.title, it.body) }
        store.put("alerts.seen", fresh.maxOf { it.at }.toString())
    }

    private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

    companion object {
        /**
         * One check with WordPerch closed, as the system's background scheduler or a relay's wake-up runs it: reads
         * the Inbox with the saved session and alerts for what this device allows. True when the server answered.
         */
        suspend fun checkInBackground(platform: Platform): Boolean {
            if (platform.device == Device.TV || !platform.canAlert) return false
            val server = platform.store.get("server") ?: return false
            val client = platform.client(server, StoredCookies(platform.store))
            return try {
                val alerts = DeviceAlerts(platform)
                runCatching { client.preferences() }.onSuccess { alerts.remember(it) }
                val box = client.inbox()
                alerts.raise(box.items, reading = false)
                true
            } catch (e: Throwable) {
                if (e is kotlinx.coroutines.CancellationException) throw e
                false
            } finally {
                client.close()
            }
        }
    }
}

/** The account's notification choices before the device has read them. Matches the server's defaults. */
private val DEFAULTS = mapOf(
    "notify.newBooks" to "inbox", "notify.xray" to "inbox", "notify.admin" to "inbox",
    "notify.quiet" to "22-7", "notify.whileReading" to "hold", "notify.reminder" to "off",
)
