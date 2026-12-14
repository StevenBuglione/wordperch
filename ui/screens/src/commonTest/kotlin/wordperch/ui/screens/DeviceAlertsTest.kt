package wordperch.ui.screens

import io.ktor.client.engine.mock.respond
import kotlinx.coroutines.test.runTest
import wordperch.client.InboxItem
import wordperch.client.KeyValueStore
import wordperch.ui.tokens.Device
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

internal class TestPlatform(
    override val canAlert: Boolean = true, private val allow: Boolean = true,
    override val push: PushChannel? = null, override val checksInBackground: Boolean = false,
    override val device: Device = Device.PHONE, private val offset: Int = 0,
) : Platform {
    val raised = mutableListOf<String>()
    var reminders: List<Long> = emptyList()
    var reminderBody = ""
    override val remindsLocally = true
    override fun scheduleReminders(at: List<Long>, title: String, body: String) { reminders = at; reminderBody = body }
    override fun utcOffsetMinutes() = offset
    override val store = object : KeyValueStore {
        val map = HashMap<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }
    override val deviceName = "Test"
    override fun openUrl(url: String) = Unit
    override suspend fun allowAlerts() = allow
    override fun alert(id: String, title: String, body: String) { raised += id }
}

private fun item(id: String, kind: String, at: Long, unread: Boolean = true) = InboxItem(id, kind, id, "", null, at, unread)

/** A server that answers the push calls and remembers what this device asked for. */
private class PushServer {
    val calls = mutableListOf<String>()
    var registered: String? = null
    var prefs = """{"values":{"notify.newBooks":"every","notify.xray":"inbox","notify.admin":"phone","notify.quiet":"22-7","notify.whileReading":"hold","notify.reminder":"21:00"}}"""
    val engine = io.ktor.client.engine.mock.MockEngine { request ->
        val path = request.url.encodedPath
        calls += "${request.method.value} $path"
        val json = io.ktor.http.headersOf(io.ktor.http.HttpHeaders.ContentType, "application/json")
        when {
            path.endsWith("/preferences") -> respond(prefs, io.ktor.http.HttpStatusCode.OK, json)
            path.endsWith("/push/config") -> respond("""{"webPushKey":"BKEY","relay":false}""", io.ktor.http.HttpStatusCode.OK, json)
            request.method == io.ktor.http.HttpMethod.Put -> {
                registered = (request.body as io.ktor.http.content.TextContent).text
                respond("", io.ktor.http.HttpStatusCode.NoContent)
            }
            request.method == io.ktor.http.HttpMethod.Delete -> { registered = null; respond("", io.ktor.http.HttpStatusCode.NoContent) }
            path.endsWith("/inbox") -> respond("""{"items":[{"id":"book:dune","kind":"book","title":"Dune","body":"","at":9999999999,"unread":true}],"unread":1}""", io.ktor.http.HttpStatusCode.OK, json)
            else -> respond("", io.ktor.http.HttpStatusCode.NotFound)
        }
    }
    fun client() = wordperch.client.WordPerchClient("https://books.example", engine = io.ktor.client.HttpClient(engine))
}

private class FakeChannel(var endpoint: PushEndpoint?) : PushChannel {
    var subscribedWith: String? = null
    var unsubscribed = false
    override val route = "a test service"
    override suspend fun subscribe(config: wordperch.client.PushConfig): PushEndpoint? { subscribedWith = config.webPushKey; return endpoint }
    override suspend fun unsubscribe() { unsubscribed = true }
}

class DeviceAlertsTest {
    @Test fun theDeviceSwitchRegistersThisDeviceAndTurningItOffRemovesIt() = runTest {
        val channel = FakeChannel(PushEndpoint("webpush", "https://push.example/abc", "P", "A"))
        val p = TestPlatform(push = channel)
        val a = DeviceAlerts(p)
        val server = PushServer()
        a.sync(server.client())
        assertEquals("off", a.closed)
        assertTrue(server.calls.none { it.startsWith("PUT") }, "nothing is registered while this device's alerts are off")
        assertEquals("every", a.pref("notify.newBooks"), "the account's choices are kept on the device")

        assertTrue(a.enable(true))
        a.sync(server.client())
        assertEquals("BKEY", channel.subscribedWith)
        assertEquals("on", a.closed)
        val body = server.registered!!
        assertTrue(""""transport":"webpush"""" in body && """"form":"phone"""" in body, body)
        assertTrue(server.calls.last().startsWith("PUT /api/v2/me/push/${a.deviceId}"))
        assertEquals(a.deviceId, DeviceAlerts(p).deviceId, "the device keeps its name")

        a.enable(false)
        a.sync(server.client())
        assertNull(server.registered)
        assertTrue(channel.unsubscribed)
        assertEquals("off", a.closed)
    }

    @Test fun phonesOnlyNewsSkipsATabletAndInboxOnlyNewsNeverAlerts() = runTest {
        val server = PushServer()
        val phone = DeviceAlerts(TestPlatform(push = FakeChannel(null), checksInBackground = true))
        phone.enable(true); phone.sync(server.client())
        assertEquals(setOf("book", "books", "admin", "reply"), phone.alerting())
        val tablet = DeviceAlerts(TestPlatform(device = Device.TABLET, checksInBackground = true))
        tablet.enable(true); tablet.sync(server.client())
        assertEquals(setOf("book", "books"), tablet.alerting())

        server.prefs = """{"values":{"notify.newBooks":"inbox","notify.xray":"inbox","notify.admin":"phone"}}"""
        tablet.sync(server.client())
        assertTrue(tablet.alerting().isEmpty())
        assertEquals("none", tablet.closed, "no kind reaches a tablet, so it neither registers nor checks")
    }

    @Test fun withNoWayToPushTheDeviceSaysSoOrChecksInTheBackground() = runTest {
        val server = PushServer()
        val none = DeviceAlerts(TestPlatform(push = FakeChannel(null)))
        none.enable(true); none.sync(server.client())
        assertEquals("unavailable", none.closed)
        val background = DeviceAlerts(TestPlatform(checksInBackground = true))
        background.enable(true); background.sync(server.client())
        assertEquals("background", background.closed)
    }

    @Test fun aPushedMessageAlertsOnceEvenWhenTheOpenAppSeesItLater() = runTest {
        val p = TestPlatform()
        val a = DeviceAlerts(p)
        a.remember(mapOf("notify.newBooks" to "every", "notify.quiet" to "off")); a.enable(true)
        val seen = p.store.get("alerts.seen")!!.toLong()
        a.pushed(wordperch.client.PushMessage("book:dune", "book", "Dune", "", "dune", seen + 50))
        a.raise(listOf(item("book:dune", "book", seen + 50)), reading = false)
        assertEquals(listOf("book:dune"), p.raised)
    }

    @Test fun aBackgroundCheckReadsTheInboxAndTheAccountsChoicesWithTheSavedSession() = runTest {
        val server = PushServer()
        server.prefs = """{"values":{"notify.newBooks":"every","notify.quiet":"off"}}"""
        val p = object : Platform by TestPlatform() {
            val raised = mutableListOf<String>()
            override fun alert(id: String, title: String, body: String) { raised += id }
            override fun client(server: String, cookies: wordperch.client.StoredCookies) =
                wordperch.client.WordPerchClient(server, cookies, io.ktor.client.HttpClient(serverEngine))
            val serverEngine = server.engine
        }
        p.store.put("server", "https://books.example")
        DeviceAlerts(p).enable(true)
        p.store.put("alerts.seen", "1")
        assertTrue(DeviceAlerts.checkInBackground(p))
        assertEquals(listOf("book:dune"), p.raised)
    }

    @Test fun quietHoursWrapPastMidnight() {
        val a = DeviceAlerts(TestPlatform())
        assertTrue(a.isQuiet(23, "22-7")); assertTrue(a.isQuiet(3, "22-7")); assertFalse(a.isQuiet(7, "22-7")); assertFalse(a.isQuiet(12, "22-7"))
        assertFalse(a.isQuiet(23, "off"))
    }

    @Test fun alertsOnlyRoutedKindsOnceAndNotWhileReading() = runTest {
        val p = TestPlatform()
        val a = DeviceAlerts(p)
        a.remember(mapOf("notify.newBooks" to "every", "notify.xray" to "inbox", "notify.quiet" to "off"))
        assertTrue(a.enable(true))
        val seen = p.store.get("alerts.seen")!!.toLong()
        val items = listOf(item("old", "book", seen - 10), item("new", "book", seen + 10), item("x", "xray", seen + 20), item("read", "book", seen + 30, unread = false))
        a.raise(items, reading = false)
        assertEquals(listOf("new"), p.raised)
        a.raise(items, reading = false)
        assertEquals(listOf("new"), p.raised, "no alert twice")
        // While reading, news waits in the Inbox and doesn't alert later.
        a.raise(listOf(item("later", "book", seen + 40)), reading = true)
        a.raise(listOf(item("later", "book", seen + 40)), reading = false)
        assertEquals(listOf("new"), p.raised)
        // A reader who wants alerts while reading gets them.
        a.remember(mapOf("notify.whileReading" to "alert"))
        a.raise(listOf(item("now", "book", seen + 50)), reading = true)
        assertEquals(listOf("new", "now"), p.raised)
    }

    @Test fun aRefusedPermissionLeavesAlertsOff() = runTest {
        val p = TestPlatform(allow = false)
        val a = DeviceAlerts(p)
        assertFalse(a.enable(true)); assertFalse(a.enabled); assertNull(p.store.get("alerts.seen"))
    }

    @Test fun theReadingReminderSkipsDaysAlreadyReadAndNamesTheBook() = runTest {
        Words.load(UiLocale("en"))
        // A device at UTC-5. 14:00 there is 19:00 UTC.
        val p = TestPlatform(offset = -300)
        val a = DeviceAlerts(p)
        val day = 86_400L * 20_000
        val afternoon = day + 19 * 3600
        val nine = day + 26 * 3600 // 21:00 at UTC-5 is 02:00 UTC the next day
        assertEquals(listOf(nine, nine + 86_400, nine + 2 * 86_400), a.reminderTimes(afternoon, "21:00", 3))
        assertEquals(listOf(nine + 86_400), a.reminderTimes(nine + 60, "21:00", 1), "past today's time, the next one is tomorrow")
        assertTrue(a.reminderTimes(afternoon, "off").isEmpty())
        // A system whose alarms run late still owes today's reminder a few minutes after its time, once.
        val late = object : Platform by p { override val reminderSlackSeconds = 600L }
        val lateAlerts = DeviceAlerts(late)
        assertEquals(nine + 245, lateAlerts.reminderTimes(nine + 240, "21:00", 1).single(), "still due: shown now")
        lateAlerts.reminded(nine + 120)
        assertEquals(listOf(nine + 86_400), lateAlerts.reminderTimes(nine + 240, "21:00", 1), "already shown today")

        a.remember(mapOf("notify.reminder" to "21:00")); a.enable(true)
        a.scheduleReminders()
        assertEquals(7, p.reminders.size)
        assertEquals("Your library is waiting.", p.reminderBody)
        a.reading("Dune")
        assertEquals("Pick up Dune where you left off.", p.reminderBody)
        assertTrue(p.reminders.first() - kotlin.time.Clock.System.now().epochSeconds > 0)
        val localNow = kotlin.time.Clock.System.now().epochSeconds - 300 * 60
        val endOfToday = localNow - localNow % 86_400 + 86_400 + 300 * 60
        assertTrue(p.reminders.all { it >= endOfToday }, "read today: today's reminder is skipped")
        a.enable(false); a.scheduleReminders()
        assertTrue(p.reminders.isEmpty())
    }

    @Test fun savedBooksListAndForget() = runTest {
        Words.load(UiLocale("en"))
        val p = TestPlatform()
        val saved = SavedBooks(p.store, StoreFiles(p.store))
        assertFalse(saved.has("b")); assertEquals(0L, saved.bytes)
        assertEquals("340 KB", sizeLabel(340_400)); assertEquals("1.2 MB", sizeLabel(1_234_567)); assertEquals("2 MB", sizeLabel(2_000_000))
    }
}
