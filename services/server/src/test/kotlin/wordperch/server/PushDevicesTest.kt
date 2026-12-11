package wordperch.server

import com.sun.net.httpserver.HttpServer
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.library.Inbox
import wordperch.server.library.InboxItem
import wordperch.server.library.ReaderFailure
import wordperch.server.push.PushDeviceInput
import wordperch.server.push.PushDevices
import wordperch.server.push.PushMessage
import wordperch.server.push.PushSender
import wordperch.server.push.WebPush
import java.net.InetSocketAddress
import java.net.URI
import java.security.interfaces.ECPublicKey
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Devices that asked for alerts while WordPerch is closed: what they may register, and what they are sent when. */
class PushDevicesTest {
    @get:Rule val folder = TemporaryFolder()

    private fun store(): Store { val root = folder.root.toPath(); return Store(root.resolve("state"), root.resolve("assets")) }

    private val device = WebPush.newKeys()
    private val SESSION = byteArrayOf(9, 9)
    private val auth = ByteArray(16) { (it * 7).toByte() }
    private fun browser(endpoint: String = "https://push.example.org/send/abc", form: String = "computer", offset: Int = 0) =
        PushDeviceInput("Firefox on a laptop", "webpush", endpoint, WebPush.b64(WebPush.raw(device.public as ECPublicKey)), WebPush.b64(auth), form, offset)

    private fun item(id: String, kind: String, at: Long, unread: Boolean = true) = InboxItem(id, kind, "Title $id", "Body $id", "book-$id", at, unread)

    @Test
    fun aDeviceRegistersWithValidKeysAndStartsFromNow() {
        store().dataSource.connection.use { db ->
            // Registration resolves the endpoint's host, so these use the store alone with private addresses allowed.
            PushDevices.save(db, "alice", SESSION, "device-0001", browser("http://10.0.0.5/push/1"), relayOn = false, allowPrivate = true, now = 500)
            val saved = PushDevices.device(db, "alice", "device-0001")!!
            assertEquals(500, saved.pushedThrough, "news already in the Inbox is not pushed")
            assertEquals("computer", saved.form)
            assertNull(PushDevices.device(db, "bob", "device-0001"), "a device belongs to the reader who registered it")

            fun refused(input: PushDeviceInput, id: String = "device-0002", relay: Boolean = false) =
                assertFailsWith<ReaderFailure> { PushDevices.save(db, "alice", SESSION, id, input, relay, true, 600) }.reason
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p"), id = "short"))
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p").copy(p256dh = WebPush.b64(ByteArray(65).also { it[0] = 4 }))))
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p").copy(auth = WebPush.b64(ByteArray(8)))))
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p", form = "toaster")))
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p", offset = 15 * 60)))
            assertEquals("invalid_push_device", refused(browser("http://10.0.0.5/p").copy(name = " ")))
            assertEquals("push_relay_off", refused(PushDeviceInput("iPad", "relay", "ab".repeat(32))))
            PushDevices.save(db, "alice", SESSION, "device-0003", PushDeviceInput("iPad", "relay", "ab".repeat(32), form = "tablet"), true, false, 600)
            assertEquals("invalid_push_device", refused(PushDeviceInput("iPad", "relay", "not-a-token"), relay = true))
            assertEquals(2, PushDevices.forPrincipal(db, "alice").size)

            // Saving again changes the settings but not how far the device was sent.
            PushDevices.delivered(db, saved, 900, 901)
            PushDevices.save(db, "alice", SESSION, "device-0001", browser("http://10.0.0.5/push/1", form = "phone"), false, true, 1000)
            assertEquals(900, PushDevices.device(db, "alice", "device-0001")!!.pushedThrough)
            assertEquals("phone", PushDevices.device(db, "alice", "device-0001")!!.form)

            PushDevices.remove(db, "alice", "device-0003")
            assertEquals(1, PushDevices.forPrincipal(db, "alice").size)

            // Signed out, or a month unused: the session is gone, and the next round drops the device.
            db.createStatement().use { it.execute("PRAGMA foreign_keys=OFF"); it.execute("INSERT INTO reader_session VALUES(X'0909','alice',5000)") }
            assertEquals(listOf("alice"), PushDevices.principals(db, 1_000))
            assertEquals(emptyList(), PushDevices.principals(db, 5_000))
            assertTrue(PushDevices.forPrincipal(db, "alice").isEmpty())
        }
    }

    @Test
    fun endpointsMustBePublicHttpsUnlessTheOwnerAllowedTheirNetwork() {
        fun refused(url: String, allowPrivate: Boolean = false) =
            runCatching { PushDevices.checkEndpoint(url, allowPrivate) }.exceptionOrNull()?.let { (it as ReaderFailure).reason }
        assertEquals("invalid_push_endpoint", refused("http://93.184.215.14/push"))
        assertEquals("invalid_push_endpoint", refused("https://127.0.0.1/push"))
        assertEquals("invalid_push_endpoint", refused("https://169.254.169.254/latest/meta-data"))
        assertEquals("invalid_push_endpoint", refused("https://10.1.2.3/push"))
        assertEquals("invalid_push_endpoint", refused("https://100.100.1.1/push"), "Tailscale addresses are private")
        assertEquals("invalid_push_endpoint", refused("https://[fd00::1]/push"))
        assertEquals("invalid_push_endpoint", refused("https://user:pw@93.184.215.14/push"))
        assertNull(refused("https://93.184.215.14/push"))
        assertNull(refused("http://10.1.2.3/push", allowPrivate = true))
        assertEquals("invalid_push_endpoint", refused("http://127.0.0.1/push", allowPrivate = true), "never this machine itself")
        assertEquals("invalid_push_endpoint", refused("https://169.254.169.254/x", allowPrivate = true))
    }

    @Test
    fun newsIsSentOncePerKindOutsideQuietHoursAndCountedWhenThereIsALot() {
        store().dataSource.connection.use { db ->
            PushDevices.save(db, "alice", SESSION, "device-0001", browser("http://10.0.0.5/p", offset = -300), false, true, 1_000)
            val d = PushDevices.device(db, "alice", "device-0001")!!
            // 15:00 UTC is 10:00 at UTC-5: not quiet. 03:00 UTC is 22:00 there: quiet.
            val day = 86_400L * 20_000 + 15 * 3600
            val night = 86_400L * 20_000 + 3 * 3600
            assertFalse(PushDevices.quiet(d, "21-7", day))
            assertTrue(PushDevices.quiet(d, "21-7", night))
            assertFalse(PushDevices.quiet(d, "off", night))
            // New books alert on every screen, admin replies on phones only, X-Ray guides wait in the Inbox.
            val prefs = mapOf("notify.newBooks" to "every", "notify.admin" to "phone", "notify.xray" to "inbox", "notify.quiet" to "21-7",
                "notify.whileReading" to "hold")
            assertEquals(setOf("book", "books"), PushDevices.alerting(prefs, "computer"))
            assertEquals(setOf("book", "books", "admin", "reply"), PushDevices.alerting(prefs, "phone"))

            val inbox = Inbox(listOf(
                item("old", "book", 900), item("x", "xray", 1_100), item("seen", "admin", 1_200, unread = false),
                item("dune", "book", 1_300), item("answer", "admin", 1_400),
            ), 3)
            val (messages, through) = PushDevices.due(d, inbox, prefs, 0, day)!!
            assertEquals(listOf("dune"), messages.map { it.id }, "only new, unread news the reader routes to a computer")
            assertEquals(1_300, through)
            val phone = d.copy(form = "phone")
            assertEquals(listOf("dune", "answer"), PushDevices.due(phone, inbox, prefs, 0, day)!!.first.map { it.id })
            assertNull(PushDevices.due(phone, inbox, prefs, 0, night), "quiet hours hold the news until they end")
            assertNull(PushDevices.due(phone, inbox, prefs, day - 120, day), "nothing alerts while the reader is reading")
            assertEquals(2, PushDevices.due(phone, inbox, prefs + ("notify.whileReading" to "alert"), day - 120, day)!!.first.size)
            assertNotNull(PushDevices.due(phone, inbox, prefs, day - 11 * 60, day), "ten minutes after the last page, the news goes")
            assertNull(PushDevices.due(d.copy(pushedThrough = 1_400), inbox, prefs, 0, day))

            val lots = Inbox((1..5).map { item("b$it", "book", 2_000L + it) }, 5)
            val (counted, _) = PushDevices.due(d, lots, prefs, 0, day)!!
            assertEquals("5 new things in your Inbox", counted.single().title)
        }
    }

    @Test
    fun aMessageReachesThePushServiceEncryptedAndSigned() {
        val received = ConcurrentLinkedQueue<Triple<Map<String, String>, ByteArray, String>>()
        var status = 201
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/push/") { ex ->
            val headers = ex.requestHeaders.entries.associate { it.key.lowercase() to it.value.first() }
            received += Triple(headers, ex.requestBody.readBytes(), ex.requestURI.path)
            ex.sendResponseHeaders(status, -1); ex.close()
        }
        server.start()
        try {
            val endpoint = "http://127.0.0.1:${server.address.port}/push/abc"
            val store = store()
            val vapid = WebPush.newKeys()
            val sender = PushSender("mailto:owner@example.org", null, allowPrivate = true, checkAddresses = false)
            store.dataSource.connection.use { db ->
                PushDevices.save(db, "alice", SESSION, "device-0001", browser(endpoint), false, true, 1_000)
                val d = PushDevices.device(db, "alice", "device-0001")!!
                val message = PushMessage("book:dune", "book", "Dune is in your library", "Frank Herbert", "dune", 1_300)
                assertEquals(PushSender.Result.SENT, sender.send(d, message, vapid, 2_000).first)
                val (headers, body, _) = received.single()
                assertEquals("aes128gcm", headers["content-encoding"])
                assertEquals("86400", headers["ttl"])
                assertTrue(headers.getValue("authorization").startsWith("vapid t="))
                assertTrue(headers.getValue("authorization").endsWith("k=" + WebPush.b64(WebPush.raw(vapid.public as ECPublicKey))))
                assertTrue(headers.getValue("topic").length <= 32)
                val opened = Json.decodeFromString(PushMessage.serializer(), WebPush.decrypt(body, device, auth).decodeToString())
                assertEquals(message, opened)

                status = 410
                assertEquals(PushSender.Result.GONE, sender.send(d, message, vapid, 2_000).first)
                status = 503
                assertEquals(PushSender.Result.RETRY, sender.send(d, message, vapid, 2_000).first)
            }
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun theRelayIsToldOnlyWhichDeviceToWake() {
        val bodies = ConcurrentLinkedQueue<String>()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/v1/wake") { ex -> bodies += ex.requestBody.readBytes().decodeToString(); ex.sendResponseHeaders(202, -1); ex.close() }
        server.start()
        try {
            val sender = PushSender("mailto:owner@example.org", URI("http://127.0.0.1:${server.address.port}/"), false)
            store().dataSource.connection.use { db ->
                PushDevices.save(db, "alice", SESSION, "device-0009", PushDeviceInput("iPhone", "relay", "cd".repeat(32)), true, false, 10)
                val d = PushDevices.device(db, "alice", "device-0009")!!
                val result = sender.send(d, PushMessage("book:dune", "book", "Dune is in your library", "Frank Herbert", "dune", 20), WebPush.newKeys(), 30)
                assertEquals(PushSender.Result.SENT, result.first)
                val body = bodies.single()
                assertTrue("cd".repeat(32) in body)
                assertFalse("Dune" in body || "Herbert" in body || "dune" in body, "no title, author or book reaches the relay")
            }
        } finally {
            server.stop(0)
        }
    }
}
