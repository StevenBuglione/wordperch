package com.wordperch.tv

import android.graphics.BitmapFactory
import android.util.LruCache
import android.util.Base64
import java.security.KeyStore
import java.security.cert.CertificateFactory
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManagerFactory
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener

internal data class Entry(val id: String, val title: String, val detail: String, val body: String = "", val cover: Boolean = false,
    val quote: String = "", val edition: String = "", val headline: String = "", val question: Boolean = false,
    val ideas: List<String> = emptyList(), val genres: List<String> = emptyList(), val created: Long = 0, val bookId: String = "")
internal data class Node(val id: String, val title: String, val body: String, val parent: String = "",
    val relationship: String = "", val quote: String = "")
internal data class Resume(val id: String, val description: String, val fraction: Float)
internal data class Scene(val id: String, val title: String, val subtitle: String, val kind: String,
    val nodes: List<Node>, val image: String = "", val sourceEdition: String = "", val cutoff: Int = 0, val libraryOffsets: Boolean = false, val sourceTitle: String = "", val sourceChapter: String = "")

private fun title(value: String): String {
    val plain = value.trimStart(' ', '◑', '◔', '◕', '⭘', '◯', '●', '○').trimStart()
    val split = plain.lastIndexOf(" - ")
    if (split < 0) return plain
    val leading = plain.substring(0, split).trim()
    val trailing = plain.substring(split + 3).trim()
    return if (leading.equals(trailing, true) || leading.startsWith("$trailing:", true) ||
        leading.startsWith("$trailing (", true) || leading.startsWith("$trailing,", true)) leading else plain
}

private fun JSONArray.objects() = (0 until length()).mapNotNull { optJSONObject(it) }
internal fun scene(data: JSONObject) = Scene(
    data.optString("id"), data.getString("title"), data.optString("subtitle"), data.getString("kind"),
    data.getJSONArray("nodes").objects().map {
        Node(it.getString("id"), it.getString("title"), it.getString("body"), it.optString("parent"),
            it.optString("relationship"), it.optString("quote"))
    },
    data.optString("image"), data.optJSONObject("source")?.optString("edition").orEmpty(),
    data.optJSONObject("source")?.optInt("cutoff") ?: 0, data.optJSONObject("source")?.optBoolean("libraryOffsets") ?: false,
    data.optJSONObject("source")?.optString("title").orEmpty(), data.optJSONObject("source")?.optString("chapter").orEmpty(),
)

internal val Entry.noteBody get() = body.trim().takeUnless { it.equals("[BLANK_AUDIO]", true) }.orEmpty()
internal val Entry.noteTitle get() = if (noteBody.isEmpty()) "Capture needs review"
    else headline.ifBlank { noteBody.lineSequence().first().take(80) }

private class MissingResource(message: String) : IOException(message)
private class NewerBookmark : IOException()

internal class Gateway(address: String, private val token: String) {
    private val base = address.trim().trimEnd('/')
    val storageKey = android.util.Base64.encodeToString(base.toByteArray(), Base64.URL_SAFE or Base64.NO_WRAP)
    private val pictures = object : LruCache<String, ImageBitmap>(12_000_000) {
        override fun sizeOf(key: String, value: ImageBitmap): Int = value.width * value.height * 4
    }

    init {
        val url = URI(base)
        require(url.userInfo == null && url.host != null && url.query == null && url.fragment == null &&
            (url.scheme == "https" || (BuildConfig.DEBUG && url.scheme == "http" &&
                url.host in setOf("127.0.0.1", "10.0.2.2")))) { "Enter the HTTPS URL of your Wordperch gateway." }
    }

    private val pilotTls by lazy {
        if (base != BuildConfig.PILOT_GATEWAY || BuildConfig.PILOT_CA.isEmpty()) null else {
            val ca = Base64.decode(BuildConfig.PILOT_CA, Base64.DEFAULT)
            val certificate = CertificateFactory.getInstance("X.509").generateCertificate(ca.inputStream())
            val store = KeyStore.getInstance(KeyStore.getDefaultType()).apply {
                load(null)
                setCertificateEntry("wordperch-pilot", certificate)
            }
            val trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(store) }
            SSLContext.getInstance("TLS").apply { init(null, trust.trustManagers, null) }.socketFactory
        }
    }

    private fun fetch(path: String, data: JSONObject? = null): ByteArray {
        val connection = URI(base + path).toURL().openConnection() as HttpURLConnection
        try {
            if (connection is HttpsURLConnection) pilotTls?.let { connection.sslSocketFactory = it }
            connection.connectTimeout = 4500
            connection.readTimeout = 8000
            connection.instanceFollowRedirects = false
            if (token.isNotBlank()) connection.setRequestProperty("Authorization", "Bearer $token")
            if (data != null) {
                connection.requestMethod = "POST"
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json")
                connection.outputStream.use { it.write(data.toString().toByteArray(Charsets.UTF_8)) }
            }
            val status = connection.responseCode
            val stream = if (status in 200..299) connection.inputStream else connection.errorStream
            val bytes = stream?.use { input ->
                val buffer = ByteArray(8192)
                val output = java.io.ByteArrayOutputStream()
                var count = input.read(buffer)
                while (count >= 0) {
                    if (output.size() + count > 12_000_000) throw IOException("The gateway response is too large.")
                    output.write(buffer, 0, count)
                    count = input.read(buffer)
                }
                output.toByteArray()
            } ?: ByteArray(0)
            if (status !in 200..299) {
                val message = runCatching { JSONObject(String(bytes, Charsets.UTF_8)).getString("error") }.getOrNull()
                if (status == 409 && (path.startsWith("/progress/") || path == "/widget/reading")) throw NewerBookmark()
                if (status == 404) throw MissingResource(message ?: "Unavailable")
                throw IOException(message ?: "Wordperch gateway returned HTTP $status.")
            }
            return bytes
        } finally {
            connection.disconnect()
        }
    }

    fun library() = (JSONTokener(String(fetch("/library"), Charsets.UTF_8)).nextValue() as JSONArray).objects().map {
        Entry(it.getString("id"), title(it.getString("title")), it.optString("author"), cover = it.optBoolean("cover"),
            genres = it.optJSONArray("genres")?.let { a -> (0 until a.length()).map(a::getString) }.orEmpty())
    }

    fun notes() = JSONArray(String(fetch("/notes"), Charsets.UTF_8)).objects().map {
        Entry(it.getString("id"), it.optString("title"), it.optString("chapter"), it.optString("text"),
            created = it.optLong("created"), bookId = it.optString("bookId"), quote = it.optString("quote"), edition = it.optString("edition"), headline = it.optString("headline"),
            question = it.optJSONArray("blocks")?.objects()?.any { block -> block.optString("type") == "question" } == true,
            ideas = it.optJSONArray("ideas")?.let { labels -> (0 until labels.length()).map(labels::getString) }.orEmpty())
    }

    fun resume(): Resume? {
        val bytes = fetch("/resume")
        if (bytes.isEmpty()) return null
        val data = JSONObject(String(bytes, Charsets.UTF_8))
        return Resume(data.optString("id"), data.optString("chapterTitle", data.optString("chapter")),
            data.optDouble("fraction", 0.0).toFloat().coerceIn(0f, 1f))
    }

    fun companion(id: String): TvEdition? {
        if (!id.matches(Regex("[0-9]+"))) return null
        val data = try { fetch("/tv/editions/$id") } catch (e: MissingResource) { return null }
        return TvEdition(id, JSONObject(String(data, Charsets.UTF_8)))
    }
    fun words(book: TvEdition, start: Int, end: Int): List<TvWord> {
        val json = JSONArray(String(fetch(book.base + "/chapter/" + start), Charsets.UTF_8))
        require(json.length() == end - start && json.length() > 0)
        return (0 until json.length()).map {
            val w = json.getJSONArray(it)
            TvWord(w.getString(0), w.getString(1), w.getString(2), w.getInt(3), w.getInt(4), w.optInt(5))
        }
    }
    fun savePosition(id: String, locator: JSONObject) {
        try {
            fetch("/progress/$id", locator)
            fetch("/widget/reading", locator)
        } catch (_: NewerBookmark) { /* The gateway already has a newer reading session. */ }
    }

    fun boards() = JSONArray(String(fetch("/tv/boards"), Charsets.UTF_8)).objects().map(::scene)
    fun display(state: JSONObject) = JSONObject(String(fetch("/tv/display", state), Charsets.UTF_8))
    fun liveAction(data: JSONObject) = JSONObject(String(fetch("/tv/live/action", data), Charsets.UTF_8))
    fun pauseGuide(board: String) = fetch("/tv/guide", JSONObject().put("board", board).put("stop", true))
    fun save(scene: Scene) = JSONObject(String(fetch("/tv/boards", JSONObject().put("id", scene.id)), Charsets.UTF_8))
    fun media(path: String): ByteArray? {
        if (!Regex("^/(covers/[0-9]+|tv/assets/[0-9a-f]{32}|tv/editions/[0-9]+/[0-9a-f]{64}/art/[A-Za-z0-9_-]{1,120})$").matches(path)) return null
        return fetch(path)
    }
    fun picture(path: String): ImageBitmap? {
        pictures.get(path)?.let { return it }
        val bytes = media(path) ?: return null
        val dimensions = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, dimensions)
        if (dimensions.outWidth !in 1..8192 || dimensions.outHeight !in 1..8192) return null
        val scale = maxOf(dimensions.outWidth, dimensions.outHeight) / if (path.startsWith("/covers/")) 620 else 1200
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size,
            BitmapFactory.Options().apply { inSampleSize = maxOf(1, scale) })?.asImageBitmap()?.also { pictures.put(path, it) }
    }
}
