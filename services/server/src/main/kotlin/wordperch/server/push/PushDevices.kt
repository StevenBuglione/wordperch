package wordperch.server.push

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.server.library.Inbox
import wordperch.server.library.InboxItem
import wordperch.server.library.ReaderFailure
import java.net.Inet4Address
import java.net.InetAddress
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.security.KeyPair
import java.sql.Connection
import java.time.Duration

/**
 * How this server delivers push: [relay] is the owner's opt-in relay for iPhone and iPad (null when off), [allowPrivate]
 * lets devices use a push server on the home network, and [subject] is how push services can reach the owner.
 */
internal data class PushOptions(
    val relay: URI?, val allowPrivate: Boolean, val subject: String, val relaySecret: String? = null,
    /** How often the push round runs: every minute, or WORDPERCH_PUSH_ROUND_SECONDS (1 to 60) in tests that watch one. */
    val roundMillis: Long = 60_000,
)

/** What a device sends to be told about news while WordPerch is closed. */
@Serializable
internal data class PushDeviceInput(
    val name: String,
    /** webpush (a browser), unifiedpush (an Android distributor) or relay (an iPhone or iPad, through the owner's relay). */
    val transport: String,
    val endpoint: String,
    val p256dh: String? = null,
    val auth: String? = null,
    /** phone, tablet or computer: news the reader routes to phones only reaches phones. */
    val form: String = "phone",
    /** Minutes the device's clock is ahead of UTC, for the reader's quiet hours. */
    val utcOffsetMinutes: Int = 0,
)

/** What the server offers devices: the key push services check its messages against, and whether the relay is on. */
@Serializable
internal data class PushConfig(val webPushKey: String, val relay: Boolean)

@Serializable
internal data class PushTestResult(val sent: Boolean)

internal data class PushDevice(
    val principal: String, val id: String, val name: String, val transport: String, val endpoint: String,
    val p256dh: String?, val auth: String?, val form: String, val utcOffsetMinutes: Int,
    val pushedThrough: Long, val failures: Int,
)

/** A message for one device, before it is encrypted: one piece of news, or a count when several arrived at once. */
@Serializable
internal data class PushMessage(val id: String, val kind: String, val title: String, val body: String, val book: String? = null, val at: Long)

internal object PushDevices {
    val FORMS = setOf("phone", "tablet", "computer")
    /** A reader who saved their place this recently is still reading. */
    const val READING_SECONDS = 10 * 60L
    val KINDS = mapOf("newBooks" to setOf("book", "books"), "xray" to setOf("xray"), "admin" to setOf("admin", "reply"))
    private val DEVICE = Regex("[A-Za-z0-9_-]{8,64}")
    /** A device that hasn't checked in for this long is gone: its subscription is dropped. */
    const val STALE_SECONDS = 60L * 86_400
    /** Delivery keeps failing: the subscription is dropped after this many tries in a row. */
    const val MAX_FAILURES = 20

    fun validDevice(id: String) = DEVICE.matches(id)

    /**
     * Checks [input] and stores it as [principal]'s device [id]. News already in the Inbox is not pushed: a device
     * starts from now. [allowPrivate] lets an owner who runs their own push server on the home network use it.
     */
    fun save(db: Connection, principal: String, session: ByteArray, id: String, input: PushDeviceInput, relayOn: Boolean, allowPrivate: Boolean, now: Long) {
        if (!validDevice(id)) throw ReaderFailure("invalid_push_device")
        val name = input.name.replace(Regex("\\s+"), " ").trim()
        if (name.isEmpty() || name.length > 60 || name.any { it.isISOControl() }) throw ReaderFailure("invalid_push_device")
        if (input.form !in FORMS || input.utcOffsetMinutes !in -14 * 60..14 * 60) throw ReaderFailure("invalid_push_device")
        when (input.transport) {
            "webpush", "unifiedpush" -> {
                // Only the form here: the caller looks the address up first, outside the transaction.
                checkEndpointForm(input.endpoint, allowPrivate)
                val key = input.p256dh?.let { runCatching { WebPush.publicKey(WebPush.unb64(it)) }.getOrNull() }
                val auth = input.auth?.let { runCatching { WebPush.unb64(it) }.getOrNull() }
                if (key == null || auth?.size != 16) throw ReaderFailure("invalid_push_device")
            }
            "relay" -> {
                if (!relayOn) throw ReaderFailure("push_relay_off")
                // An APNs device token: hex, 32 to 100 octets.
                if (!Regex("[0-9a-f]{64,200}").matches(input.endpoint)) throw ReaderFailure("invalid_push_device")
            }
            else -> throw ReaderFailure("invalid_push_device")
        }
        val count = db.prepareStatement("SELECT COUNT(*) FROM push_device WHERE principal_id=? AND device_id<>?").use {
            it.setString(1, principal); it.setString(2, id); it.executeQuery().use { r -> r.next(); r.getInt(1) }
        }
        if (count >= 20) throw ReaderFailure("too_many_push_devices")
        db.prepareStatement("""
            INSERT INTO push_device(principal_id, device_id, device_name, transport, endpoint, p256dh, auth, form, utc_offset_minutes,
                pushed_through, failures, created_at, updated_at, session_verifier)
            VALUES(?,?,?,?,?,?,?,?,?,?,0,?,?,?)
            ON CONFLICT(principal_id, device_id) DO UPDATE SET device_name=excluded.device_name, transport=excluded.transport,
                session_verifier=excluded.session_verifier,
                endpoint=excluded.endpoint, p256dh=excluded.p256dh, auth=excluded.auth, form=excluded.form,
                utc_offset_minutes=excluded.utc_offset_minutes, updated_at=excluded.updated_at,
                failures=CASE WHEN push_device.endpoint=excluded.endpoint THEN push_device.failures ELSE 0 END
        """).use {
            it.setString(1, principal); it.setString(2, id); it.setString(3, name); it.setString(4, input.transport)
            it.setString(5, input.endpoint); it.setString(6, input.p256dh); it.setString(7, input.auth)
            it.setString(8, input.form); it.setInt(9, input.utcOffsetMinutes)
            it.setLong(10, now); it.setLong(11, now); it.setLong(12, now); it.setBytes(13, session)
            it.executeUpdate()
        }
    }

    fun remove(db: Connection, principal: String, id: String) {
        db.prepareStatement("DELETE FROM push_device WHERE principal_id=? AND device_id=?").use { it.setString(1, principal); it.setString(2, id); it.executeUpdate() }
    }

    fun removeAll(db: Connection, principal: String) {
        db.prepareStatement("DELETE FROM push_device WHERE principal_id=?").use { it.setString(1, principal); it.executeUpdate() }
    }

    fun forPrincipal(db: Connection, principal: String): List<PushDevice> = query(db, "WHERE principal_id=?", principal)

    fun principals(db: Connection, now: Long): List<String> {
        db.prepareStatement("DELETE FROM push_device WHERE updated_at<? OR failures>=?").use { it.setLong(1, now - STALE_SECONDS); it.setInt(2, MAX_FAILURES); it.executeUpdate() }
        // A device whose sign-in ended (signed out, or a month unused) is told nothing more.
        db.prepareStatement("""
            DELETE FROM push_device WHERE NOT EXISTS (SELECT 1 FROM reader_session s WHERE s.verifier=push_device.session_verifier AND s.reader_id=push_device.principal_id AND s.expiry>?)
        """).use { it.setLong(1, now); it.executeUpdate() }
        return db.prepareStatement("SELECT DISTINCT principal_id FROM push_device").use { it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } } }
    }

    fun device(db: Connection, principal: String, id: String): PushDevice? =
        query(db, "WHERE principal_id=? AND device_id=?", principal, id).firstOrNull()

    private fun query(db: Connection, where: String, vararg args: String): List<PushDevice> = db.prepareStatement("""
        SELECT principal_id, device_id, device_name, transport, endpoint, p256dh, auth, form, utc_offset_minutes, pushed_through, failures
        FROM push_device $where
    """).use { q ->
        args.forEachIndexed { i, a -> q.setString(i + 1, a) }
        q.executeQuery().use { r ->
            buildList {
                while (r.next()) add(PushDevice(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getString(5), r.getString(6),
                    r.getString(7), r.getString(8), r.getInt(9), r.getLong(10), r.getInt(11)))
            }
        }
    }

    fun delivered(db: Connection, device: PushDevice, through: Long, now: Long) {
        db.prepareStatement("UPDATE push_device SET pushed_through=MAX(pushed_through, ?), failures=0, last_error=NULL, last_sent_at=? WHERE principal_id=? AND device_id=?").use {
            it.setLong(1, through); it.setLong(2, now); it.setString(3, device.principal); it.setString(4, device.id); it.executeUpdate()
        }
    }

    fun failed(db: Connection, device: PushDevice, error: String) {
        db.prepareStatement("UPDATE push_device SET failures=failures+1, last_error=? WHERE principal_id=? AND device_id=?").use {
            it.setString(1, error.take(200)); it.setString(2, device.principal); it.setString(3, device.id); it.executeUpdate()
        }
    }

    /** Whether [now] falls in the reader's [quiet] hours ("22-7", or "off") by the device's own clock. */
    fun quiet(device: PushDevice, quiet: String, now: Long): Boolean {
        if (quiet == "off") return false
        val (from, to) = quiet.split('-').map { it.toInt() }
        val hour = ((((now + device.utcOffsetMinutes * 60L) / 3600) % 24 + 24) % 24).toInt()
        return if (from > to) hour >= from || hour < to else hour in from until to
    }

    /** The Inbox kinds that alert on a device of [form], by the reader's routing in [prefs]. */
    fun alerting(prefs: Map<String, String>, form: String): Set<String> = KINDS.filter { (name, _) ->
        when (prefs["notify.$name"]) { "every" -> true; "phone" -> form == "phone"; else -> false }
    }.values.flatten().toSet()

    /**
     * What to send [device] from [inbox] now: news it hasn't been sent, of kinds the reader routes to it, still unread.
     * Nothing during the reader's quiet hours, or while they read when they asked for that (they saved their place in
     * the last [READING_SECONDS]); the news waits and goes when those end. More than three at once become one count.
     */
    fun due(device: PushDevice, inbox: Inbox, prefs: Map<String, String>, lastReadAt: Long, now: Long): Pair<List<PushMessage>, Long>? {
        val allowed = alerting(prefs, device.form)
        val fresh = inbox.items.filter { it.unread && it.at > device.pushedThrough && it.kind in allowed }.sortedBy { it.at }
        if (fresh.isEmpty() || quiet(device, prefs["notify.quiet"] ?: "off", now)) return null
        if (prefs["notify.whileReading"] != "alert" && now - lastReadAt < READING_SECONDS) return null
        val through = fresh.maxOf { it.at }
        val messages = if (fresh.size <= 3) fresh.map(::message)
            else listOf(PushMessage("inbox-$through", "inbox", "${fresh.size} new things in your Inbox", fresh.last().title, null, through))
        return messages to through
    }

    private fun message(item: InboxItem) = PushMessage(item.id, item.kind, item.title, item.body, item.bookId, item.at)

    /**
     * Push endpoints come from devices, so the server only posts to https on a public address, unless the owner allowed
     * their own network. The check runs again before every send, so a name that later points inside is refused.
     */
    fun checkEndpoint(endpoint: String, allowPrivate: Boolean) {
        val uri = checkEndpointForm(endpoint, allowPrivate)
        if (!allowPrivate) {
            val addresses = runCatching { InetAddress.getAllByName(uri.host).toList() }.getOrElse { throw ReaderFailure("invalid_push_endpoint") }
            if (addresses.any { private(it) }) throw ReaderFailure("invalid_push_endpoint")
        } else {
            val addresses = runCatching { InetAddress.getAllByName(uri.host).toList() }.getOrElse { throw ReaderFailure("invalid_push_endpoint") }
            // Even an owner's own network never reaches this machine itself or cloud metadata addresses.
            if (addresses.any { it.isLoopbackAddress || it.isAnyLocalAddress || it.isLinkLocalAddress || it.isMulticastAddress }) throw ReaderFailure("invalid_push_endpoint")
        }
    }

    /** An absolute https URL (http only on an allowed home network) with no credentials or fragment. */
    fun checkEndpointForm(endpoint: String, allowPrivate: Boolean): URI {
        val uri = runCatching { URI(endpoint) }.getOrNull()
        if (uri == null || endpoint.length > 1000 || uri.host.isNullOrEmpty() || uri.userInfo != null || uri.fragment != null) throw ReaderFailure("invalid_push_endpoint")
        if (uri.scheme != "https" && !(allowPrivate && uri.scheme == "http")) throw ReaderFailure("invalid_push_endpoint")
        return uri
    }

    /** Addresses on this machine, the home network, Tailscale or reserved ranges. Automations' webhooks use it too (#108). */
    internal fun private(a: InetAddress): Boolean {
        if (a.isLoopbackAddress || a.isAnyLocalAddress || a.isLinkLocalAddress || a.isSiteLocalAddress || a.isMulticastAddress) return true
        val b = a.address
        if (a is Inet4Address) {
            val first = b[0].toInt() and 0xff; val second = b[1].toInt() and 0xff
            // Carrier-grade NAT, which Tailscale uses, and the benchmark and documentation ranges.
            if (first == 100 && second in 64..127) return true
            if (first == 198 && second in 18..19) return true
            if (first == 0 || first >= 240) return true
        } else if ((b[0].toInt() and 0xfe) == 0xfc) return true // fc00::/7, unique local
        return false
    }
}

/** Sends messages to push services and the relay. One client for the server, with short timeouts and no redirects. */
internal class PushSender(
    private val vapidSubject: String,
    private val relay: URI?,
    private val allowPrivate: Boolean,
    private val relaySecret: String? = null,
    /** Tests post to a push service on this machine; the server never turns the address check off. */
    private val checkAddresses: Boolean = true,
    private val http: HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build(),
) {
    private val json = Json { encodeDefaults = false }

    /** The outcome of one send: delivered, the subscription is gone, or try again later. */
    enum class Result { SENT, GONE, RETRY }

    fun send(device: PushDevice, message: PushMessage, vapid: KeyPair, now: Long): Pair<Result, String?> = try {
        if (device.transport == "relay") relay(device, message) else webPush(device, message, vapid, now)
    } catch (e: ReaderFailure) {
        Result.GONE to e.reason
    } catch (e: Exception) {
        Result.RETRY to (e.message ?: e.javaClass.simpleName)
    }

    private fun webPush(device: PushDevice, message: PushMessage, vapid: KeyPair, now: Long): Pair<Result, String?> {
        if (checkAddresses) PushDevices.checkEndpoint(device.endpoint, allowPrivate)
        val body = WebPush.encrypt(json.encodeToString(PushMessage.serializer(), message).encodeToByteArray(),
            WebPush.unb64(checkNotNull(device.p256dh)), WebPush.unb64(checkNotNull(device.auth)))
        val uri = URI(device.endpoint)
        val audience = "${uri.scheme}://${uri.host}${if (uri.port != -1) ":${uri.port}" else ""}"
        val request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(15))
            .header("Content-Encoding", "aes128gcm").header("Content-Type", "application/octet-stream")
            .header("TTL", "86400").header("Urgency", "normal")
            // A topic replaces an undelivered message about the same news rather than piling up.
            .header("Topic", topic(message.id))
            .header("Authorization", WebPush.vapid(vapid, audience, vapidSubject, now))
            .POST(HttpRequest.BodyPublishers.ofByteArray(body)).build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofString())
        val status = response.statusCode()
        // Push services explain a refusal in a line of text; kept short for the log, never shown to readers.
        val why = response.body().replace(Regex("\\s+"), " ").take(160)
        return when {
            status in 200..299 -> Result.SENT to null
            status == 404 || status == 410 -> Result.GONE to "push service says the subscription ended ($status: $why)"
            status == 400 || status == 403 || status == 413 -> Result.RETRY to "push service refused the message ($status: $why)"
            else -> Result.RETRY to "push service answered $status: $why"
        }
    }

    /** The relay is told only which device to wake: no title, no book, nothing the reader wrote. */
    private fun relay(device: PushDevice, message: PushMessage): Pair<Result, String?> {
        val base = relay ?: return Result.GONE to "relay is off"
        val payload = buildJsonObject { put("token", device.endpoint); put("collapse", topic(message.id)) }.toString()
        val request = HttpRequest.newBuilder(base.resolve("v1/wake")).timeout(Duration.ofSeconds(15))
            .header("Content-Type", "application/json").header("Authorization", "Bearer ${relaySecret.orEmpty()}")
            .POST(HttpRequest.BodyPublishers.ofString(payload)).build()
        val status = http.send(request, HttpResponse.BodyHandlers.discarding()).statusCode()
        return when {
            status in 200..299 -> Result.SENT to null
            status == 410 -> Result.GONE to "relay says the device token ended"
            else -> Result.RETRY to "relay answered $status"
        }
    }

    /** A push Topic is at most 32 URL-safe characters. */
    private fun topic(id: String): String = WebPush.b64(java.security.MessageDigest.getInstance("SHA-256").digest(id.encodeToByteArray())).take(32)
}
