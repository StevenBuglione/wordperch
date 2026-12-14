package wordperch.server.library

import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink

import wordperch.server.install.*
import wordperch.server.providers.AccountRoutes

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import java.net.URI
import java.nio.file.Path
import java.time.Clock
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
    private val clock: Clock = Clock.systemUTC(),
    private val comparisons: Boolean = false,
) {
    private val log = org.slf4j.LoggerFactory.getLogger(LibrarySetup::class.java)
    private val lock = Mutex()
    @Volatile var active: Library? = null
        private set(value) {
            value?.accounts = accounts
            value?.homeModel = homeModel
            field = value
        }

    /** The household's pinned local model for Home's editions (#99), when the server has one. */
    @Volatile var homeModel: HomeModel? = null
        set(value) {
            field = value
            active?.homeModel = value
        }

    /** The reader-account routes every library made here runs on (#191). */
    @Volatile var accounts: AccountRoutes = AccountRoutes.NONE
        set(value) {
            field = value
            active?.accounts = value
        }

    fun load() {
        val existing = store.dataSource.connection.use(::activeSource)
        val base = parse(existing?.origin ?: initialOrigin ?: return)
        val key = encryptionKey()
        val trust = trust(base)
        val source = existing ?: store.transaction { db ->
            activeSource(db) ?: installSource(db, 1, base.toASCIIString(), null)
        }
        active = Library(store, source, base, key, admitReaders, assets, pageSize, clock, trust, comparisons, members = members(key))
    }

    suspend fun configure(origin: String, key: String): LibraryConfigured = lock.withLock {
        val upstream = parse(origin)
        val existing = withContext(Dispatchers.IO) { store.dataSource.connection.use(::activeSource) }
        if (existing != null && existing.origin != upstream.toASCIIString()) throw ReaderFailure("kavita_origin_already_bound")
        val cipher = withContext(Dispatchers.IO) { encryptionKey() }
        val trust = withContext(Dispatchers.IO) { trust(upstream) }
        val (version, installId) = LibraryWiring.connect(upstream, trust).use {
            it.installation(ReaderLink(key)).let { installation -> installation.version to installation.installId }
        }
        val saved = withContext(Dispatchers.IO) {
            store.transaction { db ->
                val current = activeSource(db)
                if (current?.id != existing?.id) throw ReaderFailure("source_changed")
                if (current == null) return@transaction installSource(db, 1, upstream.toASCIIString(), installId)
                if (installId == null) return@transaction current
                if (current.installId != null && current.installId != installId) throw ReaderFailure("source_changed")
                db.prepareStatement("UPDATE library_connection SET kavita_install_id=? WHERE id=?").use {
                    it.setString(1, installId)
                    it.setString(2, current.id)
                    it.executeUpdate()
                }
                current.copy(installId = installId)
            }
        }
        if (active == null) active = Library(store, saved, upstream, cipher, admitReaders, assets, pageSize, clock, trust, comparisons, members = members(cipher))
        LibraryConfigured(version, true)
    }

    suspend fun reviewReplacement(owner: String, origin: String, key: String): SourceReplacementPreview = lock.withLock {
        val upstream = parse(origin)
        val trust = withContext(Dispatchers.IO) { trust(upstream) }
        val (installId, version, libraries) = LibraryWiring.connect(upstream, trust).use {
            val identity = administratorInstallation(it, key)
            Triple(identity.first, identity.second, it.libraries(ReaderLink(key)).size)
        }
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (store.ownerForSession(db, owner) == null) throw ReaderFailure("owner_required")
                val current = activeSource(db) ?: throw ReaderFailure("source_not_configured")
                val next = recordReplacement(db, owner, current, upstream.toASCIIString(), installId, clock.instant().epochSecond + 600)
                SourceReplacementPreview(next.id, current.generation, current.generation + 1, next.origin, version,
                    libraries, archiveCounts(db, current.id), next.expires, installId == current.installId)
            }
        }
    }

    suspend fun replace(owner: String, id: String, key: String): SourceReplacementResult = lock.withLock {
        val now = clock.instant().epochSecond
        val preview = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (store.ownerForSession(db, owner) == null) throw ReaderFailure("owner_required")
                replacementReview(db, owner, id, now).also {
                    if (activeSource(db)?.id !in listOfNotNull(it.previousSource, it.activated)) throw ReaderFailure("source_changed")
                }
            }
        }
        val upstream = parse(preview.origin)
        val trust = withContext(Dispatchers.IO) { trust(upstream) }
        val cipher = withContext(Dispatchers.IO) { encryptionKey() }
        val verified = LibraryWiring.connect(upstream, trust).use { administratorInstallation(it, key).first }
        if (preview.installId != verified) throw ReaderFailure("source_review_target_changed")
        val source = withContext(kotlinx.coroutines.NonCancellable + Dispatchers.IO) {
            val switched = store.transaction { db ->
                if (store.ownerForSession(db, owner) == null) throw ReaderFailure("owner_required")
                val review = replacementReview(db, owner, id, clock.instant().epochSecond)
                val current = activeSource(db) ?: throw ReaderFailure("source_not_configured")
                if (review.activated == current.id) current else finishReplacement(db, current, review, clock.instant().epochSecond)
            }
            val previous = active
            active = Library(store, switched, upstream, cipher, admitReaders, assets, pageSize, clock, trust, comparisons, members = members(cipher))
            previous?.close()
            switched
        }
        SourceReplacementResult(source.generation)
    }

    /**
     * The libraries beside the first that this server can reach, in the owner's order. One whose provider isn't built in
     * here, or whose link no longer opens, is left out with a warning, and the others still serve readers.
     */
    private fun members(cipher: com.google.crypto.tink.Aead): List<MemberLibrary> =
        store.dataSource.connection.use(::memberRows).mapNotNull { row ->
            val provider = try { LibraryWiring.shared(row.provider, URI(row.origin)) } catch (_: Exception) { null }
            val link = try { cipher.decrypt(row.sealedLink, row.context).decodeToString() } catch (_: java.security.GeneralSecurityException) { null }
            if (provider == null || link == null) {
                provider?.close()
                log.warn("Library {} isn't served: {}", row.key, if (provider == null) "its provider isn't available" else "its link doesn't open")
                null
            } else MemberLibrary(row.connection, row.key, row.name, provider, ReaderLink(link))
        }

    /** The library's installation ID and version, read with an administrator's credential. */
    private suspend fun administratorInstallation(library: LibraryProvider, key: String): Pair<String, String> {
        val installation = library.installation(ReaderLink(key))
        if (!installation.administrator) throw ReaderFailure("kavita_admin_required")
        return (installation.installId ?: throw LibraryFailure(LibraryFailure.CONTRACT)) to installation.version
    }

    private fun parse(origin: String) = try {
        LibraryWiring.origin(origin, allowHttp)
    } catch (_: Exception) {
        throw ReaderFailure("invalid_kavita_origin")
    }

    private fun trust(base: URI) = try {
        if (base.scheme == "https") LibraryWiring.trust(caPath) else null
    } catch (_: Exception) {
        throw ReaderFailure("invalid_kavita_ca")
    }

    private fun encryptionKey() = try {
        readKey(keyPath ?: throw ReaderFailure("installation_key_required"))
    } catch (_: Exception) {
        throw ReaderFailure("installation_key_required")
    }
}

@Serializable internal data class LibraryConfiguration(val origin: String, val authKey: String)
@Serializable internal data class LibraryConfigured(val version: String, val configured: Boolean)
@Serializable internal data class SourceReplacementInput(val reviewId: String, val authKey: String)
@Serializable internal data class SourceReplacementPreview(
    val reviewId: String, val currentGeneration: Int, val nextGeneration: Int, val origin: String,
    val version: String, val availableLibraries: Int, val archived: SourceArchiveCounts,
    val expiresAt: Long, val matchesCurrentInstallation: Boolean,
)
@Serializable internal data class SourceReplacementResult(val generation: Int)
