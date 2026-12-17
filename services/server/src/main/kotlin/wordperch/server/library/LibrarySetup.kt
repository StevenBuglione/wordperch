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
    /** The kinds of library the owner can add beside the first (#186). */
    private val shared: SharedLibraries = LibraryWiring.shared,
) {
    private val log = org.slf4j.LoggerFactory.getLogger(LibrarySetup::class.java)
    private val lock = Mutex()
    @Volatile var active: Library? = null
        private set(value) {
            value?.accounts = accounts
            value?.homeModel = homeModel
            value?.jobs = jobs
            field = value
        }

    /** The household's pinned local model for Home's editions (#99), when the server has one. */
    @Volatile var homeModel: HomeModel? = null
        set(value) {
            field = value
            active?.homeModel = value
        }

    /** The server's job queue (#150), handed to every library made here. */
    @Volatile var jobs: wordperch.server.jobs.Jobs? = null
        set(value) {
            field = value
            active?.jobs = value
        }

    /** The reader-account routes every library made here runs on (#191). */
    @Volatile var accounts: AccountRoutes = AccountRoutes.NONE
        set(value) {
            field = value
            active?.accounts = value
        }

    /**
     * How to build [accounts] from the operator's list and the owner's choice in Admin (#207), or null when only the
     * environment decides.
     */
    @Volatile var ownerAccounts: (() -> AccountRoutes)? = null

    /** The providers the server's environment lists. When it lists OpenRouter, Admin only shows that route. */
    @Volatile var envAccounts: AccountRoutes? = null

    /** Applies the owner's current choice. A reader's sign-in under way on the old routes simply ends. */
    fun refreshAccounts() {
        ownerAccounts?.let { accounts = it() }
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
        // What the key can see, for setup's Preview (#76): library names, the number of books and a few titles.
        val (installation, found) = LibraryWiring.connect(upstream, trust).use {
            val installation = it.installation(ReaderLink(key))
            val libraries = it.libraries(ReaderLink(key)).map { section -> section.name }
            val page = if (libraries.isEmpty()) null else it.series(ReaderLink(key), wordperch.plugin.api.library.PageRequest(1, 6))
            installation to SetupFound(libraries, page?.total ?: page?.rows?.size ?: 0, page?.rows.orEmpty().map { row -> row.name }.take(6))
        }
        val version = installation.version
        val installId = installation.installId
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
        withContext(Dispatchers.IO) { store.transaction { db -> HouseholdSetup.recordFound(db, found) } }
        LibraryConfigured(version, true, found)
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

    /** Every library in the owner's order, the first one first, and the kinds the owner can add (#186). */
    suspend fun libraries(): AdminLibraries = withContext(Dispatchers.IO) {
        val served = active?.memberConnections.orEmpty()
        val list = store.dataSource.connection.use { db ->
            buildList {
                activeSource(db)?.let { home ->
                    add(AdminLibrary(home.id, "Kavita", "Kavita", home.origin, first = true,
                        state = if (active != null) "connected" else "unavailable", books = libraryBooks(db, home.id)))
                }
                for (m in memberEntries(db)) {
                    val kind = shared.kinds.firstOrNull { it.id == m.provider }
                    add(AdminLibrary(m.connection, m.name, kind?.name ?: m.provider, m.location, first = false,
                        state = when { !m.enabled -> "disabled"; m.connection in served -> "connected"; else -> "unavailable" },
                        books = libraryBooks(db, m.connection), accounts = kind?.accounts == true, readerAccounts = m.readerAccounts,
                        linkedReaders = m.linkedReaders))
                }
            }
        }
        AdminLibraries(list, shared.kinds)
    }

    /** Adds a library beside the first, once it answers with the owner's link, and serves it at once. */
    suspend fun addLibrary(input: NewLibrary): AdminLibraries = lock.withLock {
        val name = libraryName(input.name)
        val location = input.location.trim()
        if (location.isEmpty() || location.length > 2048 || location.any(Char::isISOControl)) throw ReaderFailure("invalid_library")
        val kind = shared.kinds.firstOrNull { it.id == input.provider } ?: throw ReaderFailure("invalid_library")
        val credential = input.credential?.takeIf { it.isNotEmpty() }
        if ((kind.credential != null) != (credential != null)) throw ReaderFailure("invalid_library")
        if (input.readerAccounts && !kind.accounts) throw ReaderFailure("invalid_library")
        if (active == null) throw ReaderFailure("source_not_configured")
        val link = credential.orEmpty()
        val provider = try { shared.open(kind.id, location) } catch (_: Exception) { null } ?: throw ReaderFailure("library_unreachable")
        provider.use {
            try { it.libraries(ReaderLink(link)) } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) {
                throw ReaderFailure("library_unreachable")
            }
        }
        val cipher = withContext(Dispatchers.IO) { encryptionKey() }
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (memberEntries(db).any { it.provider == kind.id && it.location == location }) throw ReaderFailure("library_already_added")
                val (key, reused) = memberPlace(db, name, location)
                val sealed = cipher.encrypt(link.encodeToByteArray(), memberLinkContext("member-$key"))
                insertMember(db, key, reused, name, kind.id, location, sealed, clock.instant().epochSecond, input.readerAccounts)
            }
        }
        reload(cipher)
        libraries()
    }

    /** Puts the libraries beside the first in [order]. The first stays first. */
    suspend fun orderLibraries(order: LibraryOrder): AdminLibraries = changeMembers { db, now -> orderMembers(db, order.ids, now) }

    suspend fun enableLibrary(id: String, change: LibraryChange): AdminLibraries = changeMembers { db, now ->
        if (activeSource(db)?.id == id) throw ReaderFailure("first_library_fixed")
        if (change.enabled == null && change.readerAccounts == null) throw ReaderFailure("invalid_library")
        change.readerAccounts?.let { on ->
            val entry = memberEntries(db).firstOrNull { it.connection == id } ?: throw ReaderFailure("library_not_found")
            if (on && shared.kinds.none { it.id == entry.provider && it.accounts }) throw ReaderFailure("invalid_library")
            if (on != entry.readerAccounts) memberReaderAccounts(db, id, on, now)
        }
        change.enabled?.let { enableMember(db, id, it, now) }
    }

    /** Takes a library off the list. What readers made with its books stays, and adding the same place again brings it back. */
    suspend fun removeLibrary(id: String): AdminLibraries = changeMembers { db, now ->
        if (activeSource(db)?.id == id) throw ReaderFailure("first_library_fixed")
        removeMember(db, id, now)
    }

    private suspend fun changeMembers(change: (java.sql.Connection, Long) -> Unit): AdminLibraries = lock.withLock {
        val cipher = withContext(Dispatchers.IO) {
            store.transaction { db -> change(db, clock.instant().epochSecond) }
            encryptionKey()
        }
        reload(cipher)
        libraries()
    }

    /**
     * Serves the libraries as the database lists them now, after another process changed them: the front door's
     * `library` hook (S5). The first library is opened again too, so a source another process replaced is served.
     */
    suspend fun rebuild() = lock.withLock {
        if (withContext(Dispatchers.IO) { store.dataSource.connection.use(::activeSource) } == null) return@withLock
        reload(withContext(Dispatchers.IO) { encryptionKey() })
    }

    /** Serves the libraries as they are now listed: the first one unchanged, the others opened again in the owner's order. */
    private suspend fun reload(cipher: com.google.crypto.tink.Aead) = withContext(kotlinx.coroutines.NonCancellable + Dispatchers.IO) {
        val source = store.dataSource.connection.use(::activeSource) ?: return@withContext
        val base = parse(source.origin)
        val previous = active
        active = Library(store, source, base, cipher, admitReaders, assets, pageSize, clock, trust(base), comparisons, members = members(cipher))
        previous?.close()
    }

    /**
     * The libraries beside the first that this server can reach, in the owner's order. One whose provider isn't built in
     * here, or whose link no longer opens, is left out with a warning, and the others still serve readers.
     */
    private fun members(cipher: com.google.crypto.tink.Aead): List<MemberLibrary> =
        store.dataSource.connection.use(::memberRows).mapNotNull { row ->
            val provider = try { shared.open(row.provider, row.origin) } catch (_: Exception) { null }
            val link = try { cipher.decrypt(row.sealedLink, row.context).decodeToString() } catch (_: java.security.GeneralSecurityException) { null }
            if (provider == null || link == null) {
                provider?.close()
                log.warn("Library {} isn't served: {}", row.key, if (provider == null) "its provider isn't available" else "its link doesn't open")
                null
            } else MemberLibrary(row.connection, row.key, row.name, provider, ReaderLink(link), row.readerAccounts,
                shared.kinds.firstOrNull { it.id == row.provider }?.credential ?: "Access key")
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
@Serializable internal data class LibraryConfigured(val version: String, val configured: Boolean, val found: SetupFound? = null)
@Serializable internal data class SourceReplacementInput(val reviewId: String, val authKey: String)
@Serializable internal data class SourceReplacementPreview(
    val reviewId: String, val currentGeneration: Int, val nextGeneration: Int, val origin: String,
    val version: String, val availableLibraries: Int, val archived: SourceArchiveCounts,
    val expiresAt: Long, val matchesCurrentInstallation: Boolean,
)
@Serializable internal data class SourceReplacementResult(val generation: Int)
