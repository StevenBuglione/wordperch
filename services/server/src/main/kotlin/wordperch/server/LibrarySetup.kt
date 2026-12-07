package wordperch.server

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import java.net.URI
import java.nio.file.Path
import javax.net.ssl.SSLContext

internal class LibrarySetup(
    private val store: Store,
    private val keyPath: Path?,
    private val assets: Path,
    private val allowHttp: Boolean,
    private val admitReaders: Boolean,
    private val pageSize: Int,
    private val initialOrigin: String?,
    private val caPath: Path? = null,
) {
    private val lock = Mutex()
    @Volatile var active: Library? = null
        private set

    fun load() {
        val url = savedOrigin() ?: initialOrigin ?: return
        val base = Kavita.parse(url, allowHttp)
        active = build(base, trust(base))
    }

    suspend fun configure(origin: String, key: String): LibraryConfigured = lock.withLock {
        val upstream = try {
            Kavita.parse(origin, allowHttp)
        } catch (_: Exception) {
            throw ReaderFailure("invalid_kavita_origin")
        }
        val existing = withContext(Dispatchers.IO) { savedOrigin() }
        if (existing != null && existing != upstream.toASCIIString()) throw ReaderFailure("kavita_origin_already_bound")
        withContext(Dispatchers.IO) {
            try {
                readKey(keyPath ?: throw ReaderFailure("installation_key_required"))
            } catch (_: Exception) {
                throw ReaderFailure("installation_key_required")
            }
        }
        val trust = withContext(Dispatchers.IO) { trust(upstream) }
        val version = Kavita(upstream, trust).use { it.account(key).kavitaVersion }
        if (active == null) active = withContext(Dispatchers.IO) { build(upstream, trust) }
        LibraryConfigured(version, true)
    }

    private fun trust(base: URI) = try {
        if (base.scheme == "https") kavitaTrust(caPath) else null
    } catch (_: Exception) {
        throw ReaderFailure("invalid_kavita_ca")
    }

    private fun build(base: URI, trust: SSLContext?) = Library(
        store, base, readKey(keyPath ?: error("Set WORDPERCH_KEY_FILE.")), admitReaders, assets, pageSize, trust = trust,
    )

    private fun savedOrigin(): String? = store.dataSource.connection.use { db ->
        db.createStatement().use {
            it.executeQuery("SELECT base_url FROM library_connection WHERE singleton=1").use { rows ->
                if (rows.next()) rows.getString(1) else null
            }
        }
    }
}

@Serializable internal data class LibraryConfiguration(val origin: String, val authKey: String)
@Serializable internal data class LibraryConfigured(val version: String, val configured: Boolean)
