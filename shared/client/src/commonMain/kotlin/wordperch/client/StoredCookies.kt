package wordperch.client

import io.ktor.client.plugins.cookies.CookiesStorage
import io.ktor.http.Cookie
import io.ktor.http.Url
import io.ktor.util.date.getTimeMillis
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/** Small persistent settings an app provides: SharedPreferences, NSUserDefaults or a file. */
interface KeyValueStore {
    fun get(key: String): String?
    fun put(key: String, value: String)
    fun remove(key: String)
}

class MemoryStore : KeyValueStore {
    private val values = mutableMapOf<String, String>()
    override fun get(key: String) = values[key]
    override fun put(key: String, value: String) { values[key] = value }
    override fun remove(key: String) { values.remove(key) }
}

/**
 * Keeps the server's session cookies across app launches. Only cookies the server set reach this
 * store, and only for the server's own host; the app never reads or shows their values.
 */
class StoredCookies(private val store: KeyValueStore, private val key: String = "session.cookies") : CookiesStorage {
    @Serializable private data class Saved(
        val name: String, val value: String, val domain: String, val path: String, val expires: Long?, val secure: Boolean,
    )

    private val lock = Mutex()
    private val serializer = ListSerializer(Saved.serializer())
    private var cookies: List<Saved> = store.get(key)?.let { runCatching { Json.decodeFromString(serializer, it) }.getOrNull() } ?: emptyList()

    override suspend fun get(requestUrl: Url): List<Cookie> = lock.withLock {
        val now = getTimeMillis()
        cookies.filter { (it.expires == null || it.expires > now) && matches(it, requestUrl) }
            .map { Cookie(it.name, it.value, domain = it.domain, path = it.path, secure = it.secure) }
    }

    override suspend fun addCookie(requestUrl: Url, cookie: Cookie): Unit = lock.withLock {
        val domain = cookie.domain?.trimStart('.')?.lowercase() ?: requestUrl.host.lowercase()
        val path = cookie.path?.takeIf { it.startsWith("/") } ?: "/"
        val expires = when {
            cookie.maxAge != null -> getTimeMillis() + cookie.maxAge!!.toLong() * 1000
            else -> cookie.expires?.timestamp
        }
        val kept = cookies.filterNot { it.name == cookie.name && it.domain == domain && it.path == path }
        val removed = cookie.value.isEmpty() || (expires != null && expires <= getTimeMillis())
        cookies = if (removed) kept else kept + Saved(cookie.name, cookie.value, domain, path, expires, cookie.secure)
        save()
    }

    suspend fun clear(): Unit = lock.withLock {
        cookies = emptyList()
        store.remove(key)
    }

    override fun close() = Unit

    private fun save() = store.put(key, Json.encodeToString(serializer, cookies))

    private fun matches(cookie: Saved, url: Url): Boolean {
        val host = url.host.lowercase()
        val hostOk = host == cookie.domain || host.endsWith("." + cookie.domain)
        val path = url.encodedPath.ifEmpty { "/" }
        val pathOk = cookie.path == "/" || path == cookie.path || path.startsWith(cookie.path.trimEnd('/') + "/")
        val schemeOk = !cookie.secure || url.protocol.name == "https"
        return hostOk && pathOk && schemeOk
    }

}
