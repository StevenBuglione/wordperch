package wordperch.server.library

import kotlinx.coroutines.withTimeoutOrNull
import wordperch.reader.SeriesVolumes
import wordperch.library.ProviderId
import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.Cover
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.LinkedAccount
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.ReadingListItem
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesMetadata
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult

import wordperch.study.*
import wordperch.server.intelligence.RuntimeBroker
import wordperch.intelligence.HighlightPractice
import wordperch.intelligence.PassagePlan
import wordperch.server.intelligence.StudyOperations
import wordperch.server.intelligence.AiTaskStore
import wordperch.server.intelligence.AiTaskProviders
import wordperch.server.intelligence.StudyPlan
import wordperch.server.intelligence.staleStudy
import wordperch.server.assistant.*
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.metadata.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*

import com.google.crypto.tink.Aead
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSecret
import wordperch.server.vault.VaultSlot
import com.google.crypto.tink.InsecureSecretKeyAccess
import com.google.crypto.tink.TinkProtoKeysetFormat
import com.google.crypto.tink.aead.AeadConfig2026
import com.google.crypto.tink.aead.PredefinedAeadParameters
import com.google.crypto.tink.KeysetHandle
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.isActive
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.EventBook
import wordperch.plugin.api.ReaderEvents
import kotlinx.serialization.json.double
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonArray
import java.net.URI
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardOpenOption.CREATE_NEW
import java.nio.file.StandardOpenOption.WRITE
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.nio.file.attribute.PosixFilePermission
import java.nio.file.attribute.PosixFilePermissions
import java.security.GeneralSecurityException
import java.security.DigestInputStream
import java.security.MessageDigest
import java.sql.Connection
import wordperch.server.jobs.JobFailure
import wordperch.server.jobs.JobKind
import wordperch.server.jobs.JobRun
import wordperch.server.jobs.Jobs
import java.time.Clock
import java.util.Base64
import java.util.UUID
import javax.net.ssl.SSLContext

private val privateMode = setOf(PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE)

internal fun initializeKey(path: Path) {
    val config = AeadConfig2026.get()
    val contents = TinkProtoKeysetFormat.serializeKeyset(
        KeysetHandle.generateNew(PredefinedAeadParameters.AES256_GCM, config), InsecureSecretKeyAccess.get(), config
    )
    Files.newByteChannel(path, setOf(CREATE_NEW, WRITE), PosixFilePermissions.asFileAttribute(privateMode)).use {
        val buffer = java.nio.ByteBuffer.wrap(contents)
        while (buffer.hasRemaining()) it.write(buffer)
    }
}

internal fun readKey(path: Path): Aead {
    require(Files.isRegularFile(path, NOFOLLOW_LINKS) && Files.getPosixFilePermissions(path, NOFOLLOW_LINKS) == privateMode &&
        Files.size(path) in 1..4096) { "Mount an owner-only, mode 0600 WordPerch encryption key." }
    val config = AeadConfig2026.get()
    return TinkProtoKeysetFormat.parseKeyset(Files.readAllBytes(path), InsecureSecretKeyAccess.get(), config)
        .getPrimitive(config, Aead::class.java)
}

internal class Library(
    private val store: Store,
    private val source: LibrarySource,
    base: URI,
    private val cipher: Aead,
    private val allowNew: Boolean,
    private val staging: Path,
    private val pageSize: Int = 30,
    private val clock: Clock = Clock.systemUTC(),
    trust: SSLContext? = null,
    private val comparisons: Boolean = false,
    /** The library this source connects to; every upstream call goes through it. */
    private val provider: LibraryProvider = LibraryWiring.connect(base, trust),
    /** The libraries beside this one, in the owner's order (#186). Each is reached through the owner's link. */
    private val members: List<MemberLibrary> = emptyList(),
) : AutoCloseable, wordperch.server.auth.TokenSeal {
    private val connection = source.id
    /** How every library's IDs read in the API: this one's as they are, another's qualified by its key. */
    private val ids = LibraryIds(connection, members.associate { it.key to it.connection })
    /** The libraries beside this one that it serves, by connection. */
    internal val memberConnections: Set<String> get() = members.mapTo(mutableSetOf()) { it.connection }

    /** Each reader's Kavita key lives in their vault; `library_reader.key_ciphertext` holds only a link generation. */
    private val vault = CredentialVault(store, { cipher }, clock)
    init { moveKeysIntoVault() }

    /**
     * Moves Kavita keys still sealed in `library_reader`, by servers before #91, into each reader's vault, and puts a
     * random link generation where the key was. Secure delete zeroes what the old value leaves behind in the file. A key
     * that doesn't open with this installation key stays as it is until the reader signs in again.
     */
    private fun moveKeysIntoVault() = store.transaction { db ->
        val legacy = db.prepareStatement("SELECT id,connection_id,upstream_id,key_ciphertext FROM library_reader WHERE key_in_vault=0").use {
            it.executeQuery().use { rows ->
                buildList { while (rows.next()) add(listOf(rows.getString(1), rows.getString(2), rows.getString(3), rows.getBytes(4))) }
            }
        }
        if (legacy.isEmpty()) return@transaction
        db.createStatement().use { it.execute("PRAGMA secure_delete=ON") }
        try {
            for ((id, owner, upstream, sealed) in legacy) {
                val key = try {
                    cipher.decrypt(sealed as ByteArray, "$owner/$id/$upstream".encodeToByteArray()).decodeToString()
                } catch (_: java.security.GeneralSecurityException) { continue }
                vault.link(db, id as String, VaultSlot.KAVITA, key, actor = "server")
                db.prepareStatement("UPDATE library_reader SET key_ciphertext=?,key_in_vault=1 WHERE id=?").use {
                    it.setBytes(1, generation())
                    it.setString(2, id)
                    it.executeUpdate()
                }
            }
        } finally {
            db.createStatement().use { it.execute("PRAGMA secure_delete=OFF") }
        }
    }

    private fun generation() = ByteArray(32).also(java.security.SecureRandom()::nextBytes)

    /** The reader's Kavita key: from their vault, or sealed in the reader row when this server hasn't moved it yet. */
    private suspend fun keyOf(grant: Grant): String = withContext(Dispatchers.IO) {
        if (!grant.inVault) cipher.decrypt(grant.fence, scope(grant.id, grant.upstreamId)).decodeToString()
        else try {
            vault.use(grant.id, VaultSlot.KAVITA, VaultSecret::reveal)
        } catch (missing: ReaderFailure) {
            // Removed, refused or expired: the reader signs in with Kavita again.
            throw if (missing.reason == "credential_required") ReaderFailure("sign_in_required") else missing
        }
    }

    /** Replaces the reader's Kavita key from Settings. It must belong to the same Kavita account. */
    suspend fun relinkKavita(token: String?, key: String) {
        val grant = grant(token)
        val account = try {
            provider.account(ReaderLink(key))
        } catch (refused: LibraryFailure) {
            throw if (refused.reason == LibraryFailure.KEY_REJECTED) ReaderFailure("invalid_credential") else refused
        }
        if (upstreamId(account.id) != grant.upstreamId || (grant.created != null && grant.created != account.createdAt)) {
            throw ReaderFailure("upstream_identity_changed")
        }
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                vault.link(db, grant.id, VaultSlot.KAVITA, key)
                db.prepareStatement("UPDATE library_reader SET key_ciphertext=?,key_in_vault=1 WHERE id=?").use {
                    it.setBytes(1, generation())
                    it.setString(2, grant.id)
                    it.executeUpdate()
                }
            }
        }
    }

    /** Removes the reader's Kavita key. WordPerch can't reach their library without it, so every device signs out. */
    suspend fun unlinkKavita(token: String?, handle: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                vault.remove(db, grant.id, handle)
                db.prepareStatement("UPDATE library_reader SET active=0 WHERE id=?").use { it.setString(1, grant.id); it.executeUpdate() }
                db.prepareStatement("DELETE FROM reader_session WHERE reader_id=?").use { it.setString(1, grant.id); it.executeUpdate() }
            }
        }
    }

    override fun seal(token: String, context: String): ByteArray = cipher.encrypt(token.encodeToByteArray(), context.encodeToByteArray())
    override fun open(sealed: ByteArray, context: String): String = cipher.decrypt(sealed, context.encodeToByteArray()).decodeToString()
    /** The reader's libraries as Kavita lists them, kept here for lists, series, authors and search. */
    private val catalog = Catalog(store, provider, connection, clock, ids)
    /** Each other library's catalog. Its rows are shared with [catalog]'s queries; only its syncs are its own. */
    /** The household Home edition (#99): each day's themed rows, from every library. */
    internal val homeEditions = HomeEditions(store, clock, { catalog.household() }, { homeModel }).also { it.start() }

    /** Every book's title, for the owner's preview of Home's editions. */
    internal fun homeTitles(): Map<String, String> = catalog.household().associate { it.id to it.title }

    /** The household's pinned local model for Home's editions, when the server has one. Set by [LibrarySetup]. */
    @Volatile internal var homeModel: HomeModel? = null

    private val memberCatalogs = members.associate { it.connection to Catalog(store, it.provider, it.connection, clock, ids, ownProgress = false) }

    init {
        // A queued sync that lost its reader's key (a restart, a resume) asks for it the way a request from them would.
        val resolve: suspend (String) -> Unit = { principal -> withUpstream(grantForSchedule(principal)) { _, _, _ -> } }
        catalog.resolve = resolve
        memberCatalogs.values.forEach { it.resolve = resolve }
    }

    /** The server's job queue (#150), set by [LibrarySetup]: catalog syncs and drawing PDF pages run there. */
    @Volatile internal var jobs: Jobs? = null
        set(value) {
            field = value
            catalog.jobs = value
            memberCatalogs.values.forEach { it.jobs = value }
            value?.register(pdfPages)
        }
    /** The sections of each other library, briefly remembered so a request doesn't ask every library for them. */
    /** Each other library's sections as the API writes them, by connection, or by connection and reader where readers link their own accounts. */
    private val memberSections = java.util.concurrent.ConcurrentHashMap<String, Pair<Long, Map<String, String>>>()
    /** The age limit of each reader's own account on another library, by connection and reader, as last read with its sections. */
    private val memberAges = java.util.concurrent.ConcurrentHashMap<String, MemberAge>()
    private class MemberAge(val limit: AgeLimit?)
    /** Readers who just linked or replaced their account on a library, by connection and reader: their next sync of it can't wait. */
    private val relinked: MutableSet<String> = java.util.concurrent.ConcurrentHashMap.newKeySet()
    /** Covers readers have opened, for the sign-in wall. */
    val showcase = Showcase(staging.resolve("showcase").resolve(connection))
    private val sharedBoot = UUID.randomUUID().toString()
    /** The first writer of each Kavita series, with when it was read, so lists can name authors of unopened books. */
    private val writers = java.util.concurrent.ConcurrentHashMap<String, Pair<Long, String?>>()
    private val evidenceWriter = EvidenceWriter(sharedBoot)

    // ---- Lending a book to another reader in the household (#100) ----

    private fun lendingOn() = wordperch.server.admin.ServerSettings.lending(store)

    /** Whether [grant]'s reader can open [id] through their own access, not a loan. */
    private suspend fun opensOwn(grant: Grant, id: String): Boolean = try {
        ownBook(grant, id) { _, _, _, _ -> true }
    } catch (e: ReaderFailure) {
        if (e.reason != "book_not_found") throw e
        false
    }

    /**
     * Lending for one book as the reader sees it: their loan of it, or the loans they made of it and whom else they
     * could lend it to. The reader must be able to open the book.
     */
    suspend fun bookLoans(token: String?, id: String): BookLoans {
        val grant = grant(token)
        val now = clock.instant().epochSecond
        val borrowed = withContext(Dispatchers.IO) {
            store.transaction { db -> Loans.open(db, grant.id, id, now)?.let { BorrowedLoan(it.id, Loans.readerName(db, it.lender), it.dueAt, !it.renewed) } }
        }
        if (borrowed != null) return BookLoans(lendingOn(), borrowed)
        if (!opensOwn(grant, id)) throw ReaderFailure("book_not_found")
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                val lent = Loans.lent(db, grant.id, id, now)
                val holding = lent.map { it.borrower }.toSet()
                BookLoans(
                    enabled = lendingOn(),
                    lent = lent.map { LentLoan(it.id, Loans.readerName(db, it.borrower), it.dueAt) },
                    candidates = if (lendingOn()) Loans.household(db, connection, holding + grant.id) else emptyList(),
                )
            }
        }
    }

    /**
     * Lends [id] to [borrower] for [Loans.DAYS] days. The lender must open it through their own access, and the
     * borrower must be a reader here who can't, within their own age limit.
     */
    suspend fun lend(token: String?, id: String, borrower: String): BookLoans {
        if (!lendingOn()) throw ReaderFailure("lending_off")
        val grant = grant(token)
        if (borrower == grant.id || !opensOwn(grant, id)) throw ReaderFailure(if (borrower == grant.id) "invalid_loan" else "book_not_found")
        val target = try { grantForSchedule(borrower) } catch (_: ReaderFailure) { throw ReaderFailure("invalid_loan") }
        if (opensOwn(target, id)) throw ReaderFailure("borrower_has_book")
        val age = withUpstream(target) { _, _, account -> account.ageLimit }
        val listed = withContext(Dispatchers.IO) { catalog.book(id) }
        if (listed != null && !catalog.allows(listed, listOf(listed.libraryId), age)) throw ReaderFailure("loan_age_limit")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                Loans.lend(db, id, grant.id, borrower, clock.instant().epochSecond)
            }
        }
        return bookLoans(token, id)
    }

    /** Renews the reader's loan once, for [Loans.DAYS] more days. */
    suspend fun renewLoan(token: String?, loan: String): BorrowedLoan {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val open = Loans.byId(db, loan, clock.instant().epochSecond)?.takeIf { it.borrower == grant.id } ?: throw ReaderFailure("loan_not_found")
                val renewed = Loans.renew(db, open)
                BorrowedLoan(renewed.id, Loans.readerName(db, renewed.lender), renewed.dueAt, false)
            }
        }
    }

    /** Ends a loan: the borrower gives the book back, or the lender recalls it. */
    suspend fun endLoan(token: String?, loan: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val now = clock.instant().epochSecond
                val open = Loans.byId(db, loan, now) ?: throw ReaderFailure("loan_not_found")
                when (grant.id) {
                    open.borrower -> Loans.end(db, open, "returned", now)
                    open.lender -> Loans.end(db, open, "recalled", now)
                    else -> throw ReaderFailure("loan_not_found")
                }
            }
        }
    }

    private fun loanDay(at: Long): String = java.time.format.DateTimeFormatter.ofPattern("MMM d", java.util.Locale.US)
        .format(java.time.Instant.ofEpochSecond(at).atZone(java.time.ZoneId.systemDefault()))

    /** The books another reader lent this one, soonest due first: Home's Borrowed row. */
    private fun borrowedBooks(db: Connection, reader: String): List<Pair<String, BorrowedLoan>> =
        Loans.borrowed(db, reader, clock.instant().epochSecond).map { it.book to BorrowedLoan(it.id, Loans.readerName(db, it.lender), it.dueAt, !it.renewed) }

    // ---- Reading while the library is down (#93): offline access, the next book in a series, and the size cap ----

    /** Preparing the next book in a series and evicting originals, in the background; closed with the library. */
    private val background = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val backgroundJobs = java.util.concurrent.ConcurrentHashMap.newKeySet<Job>()
    private val prefetching = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
    /** Putting an original in place and evicting one never overlap. */
    private val originalsLock = Any()
    private val evicting = Mutex()
    /** When each reader's offline access to each book was last written, so reading doesn't write it on every request. */
    private val accessWritten = java.util.concurrent.ConcurrentHashMap<String, Long>()
    private val originals: Path get() = staging.resolve("originals")

    init {
        // Originals prepared before #93 join the cap as the least recently read.
        inBackground { evictOriginals() }
    }

    private fun inBackground(work: suspend () -> Unit) {
        if (!background.isActive) return
        val job = background.launch {
            try { work() } catch (e: CancellationException) { throw e } catch (_: Exception) { }
        }
        backgroundJobs += job
        job.invokeOnCompletion { backgroundJobs -= job }
    }

    /** Waits until the background preparation and eviction started so far have finished; for tests. */
    internal suspend fun awaitBackground() {
        while (true) {
            val jobs = backgroundJobs.toList()
            if (jobs.isEmpty()) return
            jobs.joinAll()
        }
    }

    private fun rememberAccess(principal: String, work: String, title: String) {
        val now = clock.instant().epochSecond
        val key = "$principal\n$work"
        if (now - (accessWritten[key] ?: Long.MIN_VALUE / 2) < 600) return
        store.transaction { db -> OfflineCopies.confirm(db, principal, work, title, now) }
        accessWritten[key] = now
    }

    private fun forgetAccess(principal: String, work: String) {
        accessWritten.remove("$principal\n$work")
        store.transaction { db -> OfflineCopies.revoke(db, principal, work) }
    }

    /** The book's title while the library is down, when [grant]'s reader may still read it offline. */
    private suspend fun offlineTitle(grant: Grant, work: String): String? = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
            Loans.expire(db, clock.instant().epochSecond)
            OfflineCopies.title(db, grant.id, work, clock.instant().epochSecond)
        }
    }

    /**
     * [withBook] for reading a book: the library's answer renews the reader's offline access to it, and its refusal
     * (the book gone from what they may see, or downloads off) removes it.
     */
    private suspend fun <T> withReadableBook(grant: Grant, id: String, order: Boolean = false, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T = try {
        withBook(grant, id, order) { source, row, label, account ->
            if (!account.canDownload) throw ReaderFailure("download_denied")
            withContext(Dispatchers.IO) { rememberAccess(grant.id, id, row.name) }
            action(source, row, label, account)
        }
    } catch (e: ReaderFailure) {
        if (e.reason in OfflineCopies.REFUSALS) withContext(NonCancellable + Dispatchers.IO) { forgetAccess(grant.id, id) }
        throw e
    }

    /** The copy a reader opened before, while the library is down: the newest one whose original is still kept. */
    private suspend fun offlineCopy(grant: Grant, id: String): ReadingCopy? {
        val copy = withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val now = clock.instant().epochSecond
                Loans.expire(db, now)
                val title = OfflineCopies.title(db, grant.id, id, now) ?: return@transaction null
                val (edition, sha, version) = OfflineCopies.copy(db, id, originals) ?: return@transaction null
                OfflineCopies.read(db, sha, now)
                ReadingCopy(edition, title, sha, version)
            }
        } ?: return null
        if (copy.textVersion != PDF_TEXT_VERSION && copy.textVersion != COMIC_TEXT_VERSION) return copy
        // A PDF or a comic says how it reads, as when it was prepared (#124, #125); its layout is kept beside the original.
        val layout = runCatching { layoutOf(copy.sourceSha256, originals.resolve("${copy.sourceSha256}.epub")) }.getOrNull()
        return copy.copy(layout = layout?.let(::layoutName))
    }

    /** Home while the library is down: the books the reader may still read here, with their places. */
    private suspend fun offlineHome(grant: Grant, device: DisplayDevice?): DisplayCinemaHome = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
            val now = clock.instant().epochSecond
            val readable = OfflineCopies.books(db, grant.id, now).filter { (work, _) -> OfflineCopies.copy(db, work, originals) != null }
            val summaries = loadEditionSummaries(db, grant.id, readable.map { it.first })
            val books = readable.map { (work, title) ->
                cinemaBook(work, title, "", summaries[work], coverPath(work, device)).copy(author = catalog.book(work)?.author)
            }
            val leaveOff = ReaderAccountStore.marked(db, grant.id, "finished").toSet() + ReaderAccountStore.marked(db, grant.id, "hidden")
            val reading = books.filter { summaries[it.id]?.hasCheckpoint == true && it.progressPercent < 100 && it.id !in leaveOff }
                .sortedByDescending { summaries[it.id]?.recency ?: 0L }
            val featured = reading.firstOrNull() ?: books.firstOrNull { it.id !in leaveOff }
            DisplayCinemaHome(
                deviceName = device?.name,
                readerName = grant.name,
                canRead = true,
                featured = featured,
                books = books,
                notes = loadDisplayNotes(db, grant.id),
                reading = reading.filter { it.id != featured?.id },
                libraryOffline = true,
            )
        }
    }

    /** The book after [id] in its series, from the catalog, when the reader may see it. */
    private suspend fun nextInSeries(grant: Grant, id: String): String? {
        val book = withContext(Dispatchers.IO) { catalog.book(id) } ?: return null
        if (book.seriesBooks <= 1) return null
        val view = readerView(grant)
        if (!view.ready) return null
        val books = withContext(Dispatchers.IO) {
            catalog.books(view.libraries.keys, view.age, BookQuery(series = book.upstreamSeries, sort = "series", limit = 500)).rows
        }
        val at = books.indexOfFirst { it.id == id }
        return if (at < 0) null else books.getOrNull(at + 1)?.id
    }

    /** After a reader opens [id], prepares the next book in its series so it reads while the library is down. */
    private fun prepareNext(grant: Grant, id: String) = inBackground {
        val next = nextInSeries(grant, id) ?: return@inBackground
        if (!prefetching.add("${grant.id}\n$next")) return@inBackground
        try {
            val kept = withContext(Dispatchers.IO) { store.dataSource.connection.use { OfflineCopies.copy(it, next, originals) } } != null
            // Already kept: only the reader's access to it needs renewing.
            if (kept) withReadableBook(grant, next) { _, _, _, _ -> }
            else prepareForGrant(grant, next, next = false)
        } finally {
            prefetching.remove("${grant.id}\n$next")
        }
    }

    /** The originals of every book an active reader is in the middle of: never evicted. */
    private fun continuingOriginals(db: Connection): Set<String> {
        val readers = db.prepareStatement("SELECT id FROM library_reader WHERE active=1 AND connection_id=?").use {
            it.setString(1, connection)
            it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
        }
        val works = readers.flatMapTo(HashSet()) { reader -> readingStates(db, reader).filterValues { it.status == "reading" }.keys }
        if (works.isEmpty()) return emptySet()
        return db.prepareStatement("SELECT DISTINCT source_sha256 FROM reading_edition WHERE series_id IN (${works.joinToString(",") { "?" }})").use {
            works.forEachIndexed { i, w -> it.setString(i + 1, w) }
            it.executeQuery().use { rows -> buildSet { while (rows.next()) add(rows.getString(1)) } }
        }
    }

    /**
     * Keeps the originals within the owner's cap: the least recently read go first, never one a reader is in the
     * middle of, nor [keep]. An evicted book is fetched from the library again when it's next opened.
     */
    internal suspend fun evictOriginals(keep: String? = null) = evicting.withLock {
        withContext(Dispatchers.IO) {
            val cap = wordperch.server.admin.ServerSettings.offlineCacheBytes(store)
            val now = clock.instant().epochSecond
            val (candidates, used) = store.transaction { db ->
                OfflineCopies.reconcile(db, originals, now)
                OfflineCopies.candidates(db, continuingOriginals(db) + listOfNotNull(keep)) to OfflineCopies.used(db)
            }
            var total = used
            for (candidate in candidates) {
                if (total <= cap) break
                synchronized(originalsLock) {
                    if (store.transaction { db -> OfflineCopies.evict(db, candidate, now) }) {
                        Files.deleteIfExists(originals.resolve("${candidate.sha256}.epub"))
                        Files.deleteIfExists(convertedCopy(candidate.sha256))
                    }
                }
                total -= candidate.bytes
            }
        }
    }

    suspend fun invite(ownerSession: String?, upstreamName: String): ReaderInvitation = withContext(Dispatchers.IO) {
        store.transaction { db ->
            if (store.ownerForSession(db, ownerSession) == null) throw ReaderFailure("owner_required")
            requireActiveSource(db)
            issueReaderInvitation(db, connection, upstreamName, clock.instant().epochSecond)
        }
    }

    /** The API key of the Kavita account these credentials belong to. */
    suspend fun kavitaKey(username: String, password: String): String = provider.exchange(username, password).secret

    /**
     * Signs a reader in with their library key. A new reader needs an invitation unless the server admits readers,
     * or [owner] is set: the owner's own browser may always admit an account, as it could invite one (#76).
     */
    suspend fun signIn(key: String, invitation: String?, owner: Boolean = false): String {
        val account = provider.account(ReaderLink(key))
        val created = account.createdAt
        val upstream = upstreamId(account.id)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                requireActiveSource(db)
                val previous = db.prepareStatement("""
                    SELECT id,upstream_created_utc,key_ciphertext,key_in_vault FROM library_reader WHERE connection_id=? AND upstream_id=?
                """).use {
                    it.setString(1, connection)
                    it.setString(2, upstream)
                    it.executeQuery().use { rows ->
                        if (rows.next()) ExistingReader(rows.getString(1), rows.getString(2), rows.getBytes(3), rows.getInt(4) == 1) else null
                    }
                }
                val keyBytes = key.encodeToByteArray()
                val previousKey = previous?.let { stored ->
                    if (stored.inVault) vault.peek(db, stored.id, VaultSlot.KAVITA, refused = true)?.reveal()?.encodeToByteArray()
                    else try {
                        cipher.decrypt(stored.fence, scope(stored.id, upstream))
                    } catch (_: java.security.GeneralSecurityException) {
                        null
                    }
                }
                val sameKey = previousKey != null && MessageDigest.isEqual(keyBytes, previousKey)
                if (previous != null) {
                    val sameAccount = if (previous.created != null) previous.created == created else sameKey
                    if (!sameAccount) throw ReaderFailure("upstream_identity_changed")
                }
                if (invitation != null) {
                    if (!consumeReaderInvitation(db, invitation, connection, account.name, clock.instant().epochSecond)) {
                        throw ReaderFailure(refusedInvitation(db, invitation, connection, clock.instant().epochSecond))
                    }
                } else if (previous == null && !allowNew && !owner) {
                    throw ReaderFailure("reader_admission_closed")
                }
                val principal = previous?.id ?: UUID.randomUUID().toString()
                // The same key, already in the vault and still usable, keeps its link generation; anything else is a new link.
                val keep = sameKey && previous!!.inVault && vault.peek(db, previous.id, VaultSlot.KAVITA) != null
                val payload = if (keep) checkNotNull(previous).fence else generation()
                db.prepareStatement("DELETE FROM reader_session WHERE expiry<=?").use {
                    it.setLong(1, clock.instant().epochSecond)
                    it.executeUpdate()
                }
                db.prepareStatement("""
                    INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,upstream_created_utc,key_in_vault)
                    VALUES(?,?,?,?,?,1,?,1)
                    ON CONFLICT(connection_id,upstream_id) DO UPDATE SET
                        name=excluded.name,key_ciphertext=excluded.key_ciphertext,active=1,upstream_created_utc=excluded.upstream_created_utc,
                        key_in_vault=1
                """).use {
                    it.setString(1, principal)
                    it.setString(2, connection)
                    it.setString(3, upstream)
                    it.setString(4, account.name)
                    it.setBytes(5, payload)
                    it.setString(6, created)
                    it.executeUpdate()
                }
                if (!keep) vault.link(db, principal, VaultSlot.KAVITA, key)
                val token = secretToken()
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,?)").use {
                    it.setBytes(1, verifier(token))
                    it.setString(2, principal)
                    it.setLong(3, clock.instant().epochSecond + Store.READER_SESSION_SECONDS)
                    it.executeUpdate()
                }
                token
            }
        }
    }

    /** The writers in the reader's libraries, by name. */
    suspend fun authors(token: String?): Authors = authorsFor(grant(token))
    suspend fun displayAuthors(token: String?): Authors = authorsFor(displayGrant(token).second)

    private suspend fun authorsFor(grant: Grant): Authors {
        val view = readerView(grant)
        if (view.ready) return Authors(withContext(Dispatchers.IO) {
            // Where the reader is with each writer: books finished, and whether one is under way, for the reading-state chips.
            val states = store.dataSource.connection.use { db -> readingStates(db, grant.id) }
            val read = HashMap<String, Int>(); val reading = HashSet<String>()
            catalog.writersOf(states.keys).forEach { (book, people) ->
                val status = states[book]?.status ?: return@forEach
                people.forEach { p -> if (status == "finished") read[p] = (read[p] ?: 0) + 1 else if (status == "reading") reading.add(p) }
            }
            catalog.authors(view.libraries.keys, view.age).map { a ->
                val done = read[a.id] ?: 0
                Author(a.id, a.name, a.books, a.series, a.cover, done,
                    when { a.books in 1..done -> "finished"; a.id in reading || done > 0 -> "reading"; else -> "unread" })
            }
        })
        val people = withUpstream(grant) { key, libraries, _ -> if (libraries.isEmpty()) emptyList() else provider.authors(ReaderLink(key)) }
        // A name with no letters is a tagging slip, such as an ISBN in the writer field.
        return Authors(people.mapNotNull { p -> p.name?.trim()?.takeIf { n -> n.any { it.isLetter() } }?.let { Author(upstreamId(p.id), it) } }
            .distinctBy { it.id }.sortedBy { it.name.lowercase() })
    }

    /** The reader's series: Kavita series with several books, or before the catalog is ready, the Kavita collections. */
    suspend fun seriesGroups(token: String?): SeriesGroups = seriesFor(grant(token))
    suspend fun displaySeries(token: String?): SeriesGroups = seriesFor(displayGrant(token).second)

    private suspend fun seriesFor(grant: Grant): SeriesGroups {
        catalogSeries(grant)?.let { return SeriesGroups(it) }
        val collections = withUpstream(grant) { key, libraries, _ -> if (libraries.isEmpty()) emptyList() else provider.collections(ReaderLink(key)) }
        return SeriesGroups(collections.mapNotNull { c -> c.title?.trim()?.ifBlank { null }?.let { SeriesGroup(upstreamId(c.id), it, c.itemCount) } }
            .sortedBy { it.name.lowercase() })
    }

    suspend fun profile(token: String?): ReaderProfile {
        val grant = grant(token)
        val permissions = withContext(Dispatchers.IO) { store.dataSource.connection.use { ReaderPermissionStore.read(it, grant.id) } }
        return ReaderProfile(grant.id, grant.name, "reader", permissions)
    }

    /** A new session for a reader whose identity-provider account is linked to them. */
    suspend fun signInLinked(principal: String): String = withContext(Dispatchers.IO) {
        store.transaction { db ->
            requireActiveSource(db)
            val active = db.prepareStatement("SELECT 1 FROM library_reader WHERE id=? AND connection_id=? AND active=1").use {
                it.setString(1, principal)
                it.setString(2, connection)
                it.executeQuery().use { rows -> rows.next() }
            }
            if (!active) throw ReaderFailure("oidc_reader_inactive")
            val now = clock.instant().epochSecond
            db.prepareStatement("DELETE FROM reader_session WHERE expiry<=?").use {
                it.setLong(1, now)
                it.executeUpdate()
            }
            val token = secretToken()
            db.prepareStatement("INSERT INTO reader_session VALUES(?,?,?)").use {
                it.setBytes(1, verifier(token))
                it.setString(2, principal)
                it.setLong(3, now + Store.READER_SESSION_SECONDS)
                it.executeUpdate()
            }
            token
        }
    }

    /** The library this one serves readers from, for checking a reader's API key against it (#149). */
    internal val connectionId: String get() = connection

    /** The libraries the reader may see now, by name, for limiting an API key to some of them (#149). */
    suspend fun readerLibraries(token: String?): List<ReaderLibrary> = withUpstream(grant(token)) { _, libraries, _ ->
        libraries.map { (id, name) -> ReaderLibrary(id, name) }.sortedBy { it.name.lowercase() }
    }

    /** The reader a session belongs to, for linking an identity-provider account; null when signed out. */
    suspend fun principalOf(token: String?): String? = try { grant(token).id } catch (_: ReaderFailure) { null }

    /**
     * For the owner's permission page: every section the reader's Kavita account lists, then the other libraries' sections,
     * before WordPerch narrows them.
     */
    suspend fun kavitaLibrariesOf(principal: String): List<ReaderLibrary> {
        val grant = grantForSchedule(principal)
        val link = ReaderLink(keyOf(grant))
        if (upstreamId(provider.account(link).id) != grant.upstreamId) throw ReaderFailure("upstream_identity_changed")
        val own = provider.libraries(link).map { ReaderLibrary(ids.qualify(connection, upstreamId(it.id)), it.name) }.sortedBy { it.name.lowercase() }
        // Then each other library's sections, in the owner's order, named with their library.
        val shared = sharedSections(principal, memberLinks(principal))
        return own + members.flatMap { member ->
            shared.filterKeys { ids.parse(it)?.first == member.connection }.map { (id, name) -> ReaderLibrary(id, "${member.name}: $name") }
                .sortedBy { it.name.lowercase() }
        }
    }

    suspend fun readerCapabilities(token: String?): ReaderCapabilities {
        val grant = grant(token)
        return withUpstream(grant) { _, libraries, account ->
            val available = libraries.isNotEmpty()
            val reading = available && account.canDownload
            val current = withContext(Dispatchers.IO) { store.dataSource.connection.use { stillCurrent(it, grant) } }
            if (!current) throw ReaderFailure("sign_in_required")
            ReaderCapabilities(
                canBrowse = true,
                canRead = reading,
                reason = if (reading) null else if (!available) "no_library_grants" else "download_denied",
            )
        }
    }

    /**
     * A page of the reader's books: all of them, a search, or one writer's or one series' books.
     * Pagination must stay on the same source even if the initial catalog sync finishes between pages.
     */
    suspend fun shelf(token: String?, ask: ShelfAsk, cursor: String?): Shelf {
        val grant = grant(token)
        return catalogShelf(grant, ask, cursor, "") ?: liveShelf(grant, ask, cursor, "")
    }

    /** The same shelf for a paired TV, which acts for the reader who paired it. */
    suspend fun displayShelf(token: String?, cursor: String?, ask: ShelfAsk): Shelf {
        val (device, grant) = displayGrant(token)
        // A display has no reader session to bind its cursors to, so they are bound to the device.
        val bound = "display/${device.id}/"
        return catalogShelf(grant, ask, cursor, bound) ?: liveShelf(grant, ask, cursor, bound)
    }

    /** Before the reader's first catalog sync finishes: Kavita's own list, newest first, with what Kavita can filter. */
    private suspend fun liveShelf(grant: Grant, ask: ShelfAsk, cursor: String?, bound: String): Shelf {
        if (ask.series != null || ask.status != "all" || ask.shelf != null) {
            if (cursor != null) throw ReaderFailure("invalid_catalog_cursor")
            // A shelf the reader may not open is missing, even before the catalog has their books.
            ask.shelf?.let { id -> withContext(Dispatchers.IO) { store.dataSource.connection.use { db -> ShelfStore.get(db, grant.id, connection, id) } } }
            val view = readerView(grant)
            return Shelf(view.libraries.values.sorted(), emptyList(), null, 0, syncing = syncing(view))
        }
        val shelf = kavitaShelf(grant, ask, cursor, bound)
        val sync = withContext(Dispatchers.IO) { catalog.syncState(grant.id) }
        return shelf.copy(syncing = sync?.takeIf { it.running && it.seriesTotal > 0 && it.finishedAt == null }?.let { CatalogProgress(it.seriesDone, it.seriesTotal) })
    }

    // The prefix selects the source. The authenticated scope also binds it to the reader, device and filters.
    private fun ShelfAsk.cursorScope(bound: String, source: String) =
        bound + source + "|" + listOf(query, author, series, status, sort).joinToString("|")

    private suspend fun kavitaShelf(grant: Grant, ask: ShelfAsk, cursor: String?, bound: String): Shelf {
        val filter = ask.author?.let { SeriesFilter.Author(it.toString()) }
        val query = ask.query
        val scope = ask.cursorScope(bound, "kavita")
        val page = if (cursor == null) 1 else decodeCursor(cursor.removePrefix("live."), grant, scope)
        val upstream = withUpstream(grant) { key, libraries, _ ->
            val offset = (page - 1) * pageSize
            val result = when {
                libraries.isEmpty() -> UpstreamPage(emptyList(), false)
                filter != null || query.isEmpty() -> provider.series(ReaderLink(key), PageRequest(page, pageSize), filter)
                    .let { p -> UpstreamPage(p.rows.map { it.upstream() }, p.hasMore, p.total) }
                else -> {
                    val candidates = provider.search(ReaderLink(key), query).map { it.upstream() }.filter { it.libraryId in libraries }.drop(offset).take(pageSize + 1)
                    UpstreamPage(candidates.take(pageSize), candidates.size > pageSize)
                }
            }
            val rows = result.rows.filter { it.libraryId in libraries }
            Triple(libraries, rows, result.hasMore) to (result.total.takeIf { query.isEmpty() } to writersOf(key, rows.map { it.id }))
        }
        val authors = upstream.second.second
        return withContext(Dispatchers.IO) {
            val cards = store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val ids = upstream.first.second.map { row -> seriesId(db, row.id) }
                // Progress is known only for books this server has prepared; the author also comes from Kavita.
                val known = loadEditionSummaries(db, grant.id, ids)
                upstream.first.second.mapIndexed { i, row ->
                    val summary = known[ids[i]]
                    ShelfBook(ids[i], row.name, upstream.first.first.getValue(row.libraryId), summary?.author ?: authors[row.id],
                        summary?.progressPercent ?: 0)
                }
            }
            val (libraries, _, more) = upstream.first
            val total = upstream.second.first
            if (total != null && filter == null && query.isEmpty() && cursor == null) {
                try { wordperch.server.admin.ServerSettings.rememberCatalogTotal(store, total) } catch (_: java.sql.SQLException) {}
            }
            val next = if (more && page < 1000) "live." + encodeCursor(grant, scope, page + 1) else null
            Shelf(libraries.values.sorted(), cards, next, total)
        }
    }

    // ---- The catalog: books, series and authors as Kavita has them ----

    private data class ReaderView(val libraries: Map<String, String>, val age: AgeLimit?, val ready: Boolean, val sync: SyncState?)

    private suspend fun readerView(grant: Grant): ReaderView = withUpstream(grant) { _, libraries, account ->
        withContext(Dispatchers.IO) { ReaderView(libraries, account.ageLimit, catalog.ready(grant.id), catalog.syncState(grant.id)) }
    }

    private fun syncing(view: ReaderView) = view.sync?.takeIf { it.running && it.seriesTotal > 0 && it.finishedAt == null }?.let { CatalogProgress(it.seriesDone, it.seriesTotal) }

    private data class BookState(val status: String, val percent: Int, val recency: Long)

    /**
     * Where the reader is in every book they have started: WordPerch's own reading first, then their progress in
     * Kavita's reader, so a book finished there is finished here too.
     */
    private fun readingStates(db: Connection, principal: String): Map<String, BookState> {
        val started = db.prepareStatement("""
            SELECT DISTINCT e.series_id FROM reading_checkpoint c JOIN reading_edition e ON e.id = c.edition_id WHERE c.principal_id = ?
        """).use { it.setString(1, principal); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } } }
        val summaries = loadEditionSummaries(db, principal, started)
        val states = HashMap<String, BookState>()
        for ((id, p) in catalog.kavitaProgress(principal)) {
            if (p.pages <= 0) continue
            val percent = (p.pagesRead * 100 / p.pages).coerceIn(0, 100)
            states[id] = BookState(if (p.pagesRead >= p.pages) "finished" else "reading", percent, 0)
        }
        for ((id, summary) in summaries) {
            if (!summary.hasCheckpoint) continue
            states[id] = BookState(if (summary.progressPercent >= 99) "finished" else "reading", summary.progressPercent, summary.recency)
        }
        // The reader's own word wins: a book they marked finished is finished.
        for (id in ReaderAccountStore.marked(db, principal, "finished")) states[id] = BookState("finished", 100, states[id]?.recency ?: 0)
        return states
    }

    private fun shelfBook(book: CatalogBook, libraries: Map<String, String>, state: BookState?) = ShelfBook(
        id = book.id, title = book.title, library = libraries[book.libraryId].orEmpty(), author = book.author,
        progressPercent = state?.percent ?: 0, series = book.seriesName, seriesId = book.upstreamSeries.takeIf { book.seriesBooks > 1 },
        number = book.number, year = book.year, status = state?.status ?: "unread",
    )

    /** A page of books from the catalog, or null while this reader has no catalog yet. */
    private suspend fun catalogShelf(grant: Grant, ask: ShelfAsk, cursor: String?, bound: String): Shelf? {
        if (cursor?.startsWith("live.") == true) return null
        val view = readerView(grant)
        if (!view.ready) return null
        val scope = ask.cursorScope(bound, "catalog")
        // A cursor carries the last book's place in the order and the shelf's count (#77): later pages continue after
        // that book, so a book added or removed meanwhile neither repeats nor skips one, and nothing is counted again.
        val at = cursor?.let { decodeShelfCursor(it, grant, scope) }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val states = readingStates(db, grant.id)
                val reading = states.filterValues { it.status == "reading" }.keys
                val finished = states.filterValues { it.status == "finished" }.keys
                val asked = BookQuery(text = ask.query, author = ask.author, series = ask.series, sort = ask.sort)
                // A collection or smart shelf (#135) narrows the catalog as it is now; its books have no reading tabs.
                val base = ask.shelf?.let { shelfQuery(db, grant, it, asked, reading, finished, ask.wpm) } ?: asked
                val libs = view.libraries.keys
                // A shelf's books have no reading tabs (#135).
                val status = if (ask.shelf != null) "all" else ask.status
                val counts = if (at != null) null else catalog.counts(libs, view.age, base, listOf(reading, finished)).let { (all, r, f) ->
                    ShelfCounts(all, r, (all - r - f).coerceAtLeast(0), f)
                }
                val total = at?.total ?: when (status) { "reading" -> counts!!.reading; "finished" -> counts!!.finished; "unread" -> counts!!.unread; else -> counts!!.all }
                val (rows, next) = if (status == "reading") {
                    // The books being read come most recent first, as Home has them; there are few, so they page by number.
                    val page = at?.page ?: 1
                    val all = catalog.books(libs, view.age, base.copy(only = reading, limit = 1000)).rows.sortedByDescending { states[it.id]?.recency ?: 0 }
                    val more = page * pageSize < all.size && page < 1000
                    all.drop((page - 1) * pageSize).take(pageSize) to if (more) ShelfCursor(page + 1, total, null) else null
                } else {
                    val query = when (status) { "finished" -> base.copy(only = finished); "unread" -> base.copy(except = reading + finished); else -> base }
                    // One more than a page says whether another follows.
                    val found = catalog.books(libs, view.age, query.copy(after = at?.after, limit = pageSize + 1))
                    found.rows.take(pageSize) to if (found.rows.size > pageSize) ShelfCursor((at?.page ?: 1) + 1, total, found.keys[pageSize - 1]) else null
                }
                Shelf(view.libraries.values.sorted(), rows.map { shelfBook(it, view.libraries, states[it.id]) },
                    next?.let { encodeShelfCursor(grant, scope, it) }, total, counts, syncing(view))
            }
        }
    }

    /**
     * [query] narrowed to one of the reader's collections or smart shelves, or a collection shared with them (#135). A
     * collection is its books, in its own order unless another is asked for; a smart shelf is its rules, with read state
     * from the reader's own [reading] and [finished]. Each is read as the catalog is now, within the reader's libraries.
     */
    private fun shelfQuery(db: Connection, grant: Grant, id: String, query: BookQuery, reading: Set<String>, finished: Set<String>, wpm: Int?): BookQuery {
        val shelf = ShelfStore.get(db, grant.id, connection, id)
        val sort = if (query.sort == "shelf") (if (shelf.sort == "manual") "shelf" else shelf.sort) else query.sort
        if (!shelf.smart) return query.copy(only = ShelfStore.books(db, id), collection = id, sort = sort)
        val rules = shelf.rules ?: wordperch.reader.ShelfRules()
        return rulesQuery(rules, grant.id, query.copy(sort = sort), reading, finished, wpm)
    }

    /** [query] narrowed by smart-shelf [rules] for [reader]: read state from their own books, the rest in SQL. */
    private fun rulesQuery(rules: wordperch.reader.ShelfRules, reader: String, query: BookQuery, reading: Set<String>, finished: Set<String>, wpm: Int?): BookQuery {
        val states = rules.states.toSet()
        var only: Set<String>? = null
        var except: Set<String>? = null
        if (states.isNotEmpty() && states.size < 3) {
            if ("unread" in states) except = (if ("reading" in states) emptySet() else reading) + (if ("finished" in states) emptySet() else finished)
            else only = (if ("reading" in states) reading else emptySet()) + (if ("finished" in states) finished else emptySet())
        }
        val speed = wpm?.takeIf { it in 60..2400 } ?: HomeShelves.DEFAULT_WPM
        return query.copy(only = only, except = except, rules = catalog.ruleCondition(rules, reader, speed, clock.instant()))
    }

    /** How many books a smart shelf's [rules] would hold now, with the first few, while the reader edits them (#135). */
    suspend fun previewShelf(token: String?, rules: wordperch.reader.ShelfRules, wpm: Int?): wordperch.reader.ShelfPreview {
        if (!rules.valid) throw ReaderFailure("invalid_shelf")
        val grant = grant(token)
        val view = readerView(grant)
        if (!view.ready) return wordperch.reader.ShelfPreview(0)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val states = readingStates(db, grant.id)
                val query = rulesQuery(rules, grant.id, BookQuery(limit = 6), states.filterValues { it.status == "reading" }.keys,
                    states.filterValues { it.status == "finished" }.keys, wpm)
                val page = catalog.books(view.libraries.keys, view.age, query.copy(counted = true))
                wordperch.reader.ShelfPreview(page.total ?: 0, page.rows.map { it.id })
            }
        }
    }

    /** Kavita series with more than one book, with where the reader is in each. */
    private suspend fun catalogSeries(grant: Grant): List<SeriesGroup>? {
        val view = readerView(grant)
        if (!view.ready) return null
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> catalogSeriesOf(readingStates(db, grant.id), catalog.series(view.libraries.keys, view.age)) }
        }
    }

    /** [series] with where the reader is in each. */
    private fun catalogSeriesOf(states: Map<String, BookState>, series: List<CatalogSeries>): List<SeriesGroup> {
        val bySeries = catalog.seriesOf(states.keys).entries.groupBy({ it.value }, { it.key })
        return series.map { s ->
            val mine = bySeries[s.id].orEmpty().mapNotNull { id -> states[id]?.let { id to it } }
            val read = mine.count { it.second.status == "finished" }
            val current = mine.filter { it.second.status == "reading" }.maxByOrNull { it.second.recency }
            SeriesGroup(s.id, s.name, s.books, s.author, current?.first ?: s.firstBook, s.firstYear, s.lastYear, read,
                when { read >= s.books -> "finished"; current != null || read > 0 -> "reading"; else -> "unread" })
        }
    }

    suspend fun seriesDetail(token: String?, id: String): SeriesDetail = seriesDetailFor(grant(token), id)
    suspend fun displaySeriesDetail(token: String?, id: String): SeriesDetail = seriesDetailFor(displayGrant(token).second, id)

    private suspend fun seriesDetailFor(grant: Grant, id: String): SeriesDetail {
        val view = readerView(grant)
        if (!view.ready) throw ReaderFailure("catalog_not_ready")
        var hide = false
        val detail = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val states = readingStates(db, grant.id)
                hide = ReaderAccountStore.hidesMissing(db, grant.id)
                val rows = inSeriesOrder(catalog.books(view.libraries.keys, view.age, BookQuery(series = id, sort = "series", limit = 500)).rows)
                if (rows.isEmpty()) throw ReaderFailure("series_not_found")
                val books = rows.map { shelfBook(it, view.libraries, states[it.id]) }
                val author = rows.flatMap { it.writers }.groupingBy { it }.eachCount().maxByOrNull { it.value }?.key
                val next = books.filter { it.status == "reading" }.maxByOrNull { states[it.id]?.recency ?: 0 }?.id
                    ?: books.firstOrNull { it.status != "finished" }?.id
                SeriesDetail(id, rows.first().seriesName ?: rows.first().title, author?.name, author?.id, books,
                    rows.firstNotNullOfOrNull { it.summary }, rows.flatMap { it.genres }.distinct().take(5),
                    rows.mapNotNull { it.year }.minOrNull(), rows.mapNotNull { it.year }.maxOrNull(), next, books.count { it.status == "finished" })
            }
        }
        // The volumes the reader's libraries lack (#136), from the numbering they have and the series' expected count.
        if (hide) return detail
        return detail.copy(missing = SeriesVolumes.missing(detail.books.map { it.number }, seriesTotal(grant, id)))
    }

    /**
     * Series [id]'s expected book count from its library's metadata (#136), such as a comic's ComicInfo Count. Read
     * when the series changed since it was last read, or a week on, and only from this server's own library, with the
     * reader's own key; a slow or failed answer leaves the last count known.
     */
    private suspend fun seriesTotal(grant: Grant, id: String): Int? {
        val now = clock.instant().epochSecond
        val known = withContext(Dispatchers.IO) { catalog.seriesTotal(id, now) } ?: return null
        if (known.fresh || known.connection != connection) return known.total
        val read = withTimeoutOrNull(SERIES_TOTAL_WAIT_MS) {
            try { Result.success(provider.seriesMetadata(ReaderLink(keyOf(grant)), known.upstream).totalCount) }
            catch (e: CancellationException) { throw e } catch (_: Exception) { null }
        } ?: return known.total
        val total = read.getOrNull()
        withContext(Dispatchers.IO) { catalog.keepSeriesTotal(known.connection, known.upstream, total, now) }
        return total
    }

    /*
     * Reading lists (F-05). Kavita owns them: these read and change the reader's own lists in Kavita, with their
     * own Kavita key, so they show in Kavita's reader too. A paired TV only reads them.
     */
    private fun upstreamOf(id: String): Pair<String, String> = store.dataSource.connection.use { db ->
        Copies.of(db, connection, id)?.let { it.series to it.chapter } ?: throw ReaderFailure("book_not_found")
    }

    /** Whether a Kavita list item is this book: the same series and, for a book in a series of several, the same chapter. */
    private fun ReadingListItem.isBook(series: String, chapter: String) = this.series == series && (chapter == WHOLE_SERIES || book == chapter)

    suspend fun readingLists(token: String?, bookId: String?, display: Boolean = false): ReadingLists {
        val grant = if (display) displayGrant(token).second else grant(token)
        val target = bookId?.let { withContext(Dispatchers.IO) { upstreamOf(it) } }
        return withUpstream(grant) { key, _, _ ->
            // A library without reading lists has none to show; its books open as usual.
            if (LibraryCapability.READING_LISTS !in provider.capabilities) return@withUpstream ReadingLists(emptyList())
            val link = ReaderLink(key)
            val lists = provider.readingLists(link).sortedWith(compareBy({ it.promoted }, { it.title.lowercase() })).take(100)
            ReadingLists(lists.map { l ->
                val has = target != null && l.itemCount > 0 && provider.readingListItems(link, l.id).any { it.isBook(target.first, target.second) }
                ReadingListSummary(upstreamId(l.id), l.title, l.itemCount, l.promoted, has)
            })
        }
    }

    /** A reading list's books in Kavita's order, as WordPerch books the reader may open. */
    suspend fun readingList(token: String?, id: String, display: Boolean = false): ReadingListDetail {
        val grant = if (display) displayGrant(token).second else grant(token)
        val view = readerView(grant)
        return withUpstream(grant) { key, libraries, account ->
            val link = ReaderLink(key)
            val list = provider.readingLists(link).firstOrNull { upstreamId(it.id) == id } ?: throw ReaderFailure("list_not_found")
            val items = provider.readingListItems(link, list.id).sortedBy { it.order }
            withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    val states = readingStates(db, grant.id)
                    // Kavita lists books by series and chapter; WordPerch knows each book by either.
                    val byPlace = HashMap<Pair<String, String>, String>()
                    Copies.all(db, connection).forEach { byPlace[it.series to it.chapter] = it.work }
                    val books = items.mapNotNull { item -> byPlace[item.series to item.book] ?: byPlace[item.series to WHOLE_SERIES] }.distinct()
                        .mapNotNull { catalog.book(it) }.filter { catalog.allows(it, libraries.keys, account.ageLimit) }
                        .map { shelfBook(it, view.libraries, states[it.id]) }
                    ReadingListDetail(id, list.title, books)
                }
            }
        }
    }

    /** Adds a book to one of the reader's Kavita lists, or to a new list named [ReadingListAdd.title]. */
    suspend fun addToReadingList(token: String?, bookId: String, input: ReadingListAdd): ReadingLists {
        val grant = grant(token)
        val title = input.title?.trim()?.takeIf { it.isNotEmpty() }
        if ((input.listId == null) == (title == null) || (title != null && (title.length > 120 || title.any(Char::isISOControl)))) throw ReaderFailure("invalid_list")
        withBook(grant, bookId) { _, _, _, _ -> Unit }
        val (series, chapter) = withContext(Dispatchers.IO) { upstreamOf(bookId) }
        withUpstream(grant) { key, _, _ ->
            val link = ReaderLink(key)
            val list = input.listId ?: provider.createReadingList(link, title!!).id
            if (provider.readingListItems(link, list).none { it.isBook(series, chapter) })
                provider.addToReadingList(link, list, series, chapter.takeIf { it != WHOLE_SERIES })
        }
        return readingLists(token, bookId)
    }

    suspend fun removeFromReadingList(token: String?, bookId: String, listId: String): ReadingLists {
        val grant = grant(token)
        val (series, chapter) = withContext(Dispatchers.IO) { upstreamOf(bookId) }
        withUpstream(grant) { key, _, _ ->
            val link = ReaderLink(key)
            provider.readingListItems(link, listId.toString()).filter { it.isBook(series, chapter) }
                .forEach { provider.removeFromReadingList(link, listId.toString(), it.id) }
        }
        return readingLists(token, bookId)
    }

    suspend fun authorDetail(token: String?, id: String): AuthorDetail = authorDetailFor(grant(token), id)
    suspend fun displayAuthorDetail(token: String?, id: String): AuthorDetail = authorDetailFor(displayGrant(token).second, id)

    private suspend fun authorDetailFor(grant: Grant, id: String): AuthorDetail {
        val view = readerView(grant)
        if (!view.ready) throw ReaderFailure("catalog_not_ready")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val states = readingStates(db, grant.id)
                val (rows, _) = catalog.books(view.libraries.keys, view.age, BookQuery(author = id, sort = "title", limit = 1000))
                if (rows.isEmpty()) throw ReaderFailure("author_not_found")
                // Series first, each in its own order, then single books by year.
                val ordered = rows.sortedWith(compareBy<CatalogBook>({ it.seriesName == null }, { it.seriesName?.lowercase() }, { it.position },
                    { it.year ?: Int.MAX_VALUE }, { it.title.lowercase() }))
                val books = ordered.map { shelfBook(it, view.libraries, states[it.id]) }
                val name = rows.first().writers.firstOrNull { it.id == id }?.name ?: rows.first().author.orEmpty()
                AuthorDetail(id, name, books, books.count { it.status == "finished" }, books.count { it.status == "reading" },
                    rows.mapNotNull { r -> r.upstreamSeries.takeIf { r.seriesBooks > 1 } }.distinct().size)
            }
        }
    }

    suspend fun search(token: String?, query: String): SearchResults = searchFor(grant(token), query)
    suspend fun displaySearch(token: String?, query: String): SearchResults = searchFor(displayGrant(token).second, query)

    /** Books, series and authors that match, the best book first. */
    private suspend fun searchFor(grant: Grant, query: String): SearchResults {
        val q = query.trim()
        if (q.isEmpty()) return SearchResults(q)
        val view = readerView(grant)
        if (!view.ready) {
            val shelf = kavitaShelf(grant, ShelfAsk(query = q), null, "")
            return SearchResults(q, shelf.books.firstOrNull(), shelf.books)
        }
        // Books, series and writers come from the search index (#77): only what matches is read, never the whole library.
        val (found, started) = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val states = readingStates(db, grant.id)
                val series = catalogSeriesOf(states, catalog.series(view.libraries.keys, view.age, Catalog.ftsQuery(q, "series writers"))).take(8)
                val (rows, _) = catalog.books(view.libraries.keys, view.age, BookQuery(text = q, sort = "title", limit = 30))
                val books = rows.map { shelfBook(it, view.libraries, states[it.id]) }
                val authors = catalog.authorsMatching(view.libraries.keys, view.age, q)
                    .sortedByDescending { it.books }.take(8).map { Author(it.id, it.name, it.books, it.series, it.cover) }
                // Nothing matched: offer the nearest spelling among what this reader can see.
                val suggestion = if (books.isEmpty() && series.isEmpty() && authors.isEmpty() && q.length >= 3) {
                    nearestSpelling(q, catalog.names(view.libraries.keys, view.age))
                } else null
                SearchResults(q, books.firstOrNull(), books, series, authors, suggestion) to
                    states.filterValues { it.status != "unread" }.entries.sortedByDescending { it.value.recency }.map { it.key }
            }
        }
        return found.copy(people = peopleNamed(grant, q, started, view))
    }

    /**
     * People and places whose names match, from the books this reader has started, each counted only up to
     * where they are in that book (F-04): someone met past their place is left out, and so is their count.
     */
    private suspend fun peopleNamed(grant: Grant, q: String, started: List<String>, view: ReaderView): List<PersonResult> {
        if (q.length < 3) return emptyList()
        // The books are searched at once (#77). A book the catalog lists is checked against the reader's libraries and age
        // limit there, as search's own books are; only one it doesn't know is checked with the library itself.
        val hits = coroutineScope {
            started.take(6).map { id ->
                async {
                    runCatching {
                        val (title, scope) = catalogScope(grant, id, view) ?: run {
                            withBook(grant, id) { _, row, _, _ -> row.name } to readScope(grant, id)
                        }
                        withContext(Dispatchers.Default) { peopleMatching(scope, q, id, title) }
                    }.getOrElse { if (it is kotlinx.coroutines.CancellationException) throw it else emptyList() }
                }
            }.awaitAll().flatten()
        }
        return hits.sortedByDescending { it.mentions }.take(8)
    }

    /**
     * A started book's title and what the reader has read of it, when the catalog lists the book and it has a prepared
     * copy; null when the library itself must be asked. A book outside the reader's libraries or age limit is refused.
     */
    private suspend fun catalogScope(grant: Grant, id: String, view: ReaderView): Pair<String, wordperch.server.assistant.AskScope>? {
        if (!view.ready) return null
        return withContext(Dispatchers.IO) {
            val listed = catalog.book(id) ?: return@withContext null
            if (!catalog.allows(listed, view.libraries.keys, view.age)) throw ReaderFailure("book_not_found")
            store.dataSource.connection.use { db ->
                val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: return@use null
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                listed.title to wordperch.server.assistant.askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
            }
        }
    }

    /** The catalog's facts about one book, for its detail page: its series and what Kavita read from its file. */
    private suspend fun catalogFacts(grant: Grant, id: String): Pair<CatalogBook, List<ShelfBook>>? {
        val book = withContext(Dispatchers.IO) { catalog.book(id) } ?: return null
        if (book.seriesBooks <= 1) return book to emptyList()
        val view = readerView(grant)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val states = readingStates(db, grant.id)
                val (rows, _) = catalog.books(view.libraries.keys, view.age, BookQuery(series = book.upstreamSeries, sort = "series", limit = 500))
                book to rows.map { shelfBook(it, view.libraries, states[it.id]) }
            }
        }
    }

    private fun cursorContext(grant: Grant, query: String) =
        "catalog/$connection/${grant.id}/${if (grant.app) "app" else grant.sessionVerifier?.toHexString() ?: "display"}/$query".encodeToByteArray()

    private fun encodeCursor(grant: Grant, query: String, page: Int): String {
        val deadline = clock.instant().epochSecond + 15 * 60
        return Base64.getUrlEncoder().withoutPadding()
            .encodeToString(cipher.encrypt("$page:$deadline".encodeToByteArray(), cursorContext(grant, query)))
    }

    /** Where a catalog shelf continues: the next page's number, the shelf's count, and the last book's place in the order. */
    private data class ShelfCursor(val page: Int, val total: Int, val after: List<Any>?)

    private fun encodeShelfCursor(grant: Grant, query: String, cursor: ShelfCursor): String {
        val deadline = clock.instant().epochSecond + 15 * 60
        val keys = cursor.after?.let { JsonArray(it.map { v -> if (v is Number) JsonPrimitive(v) else JsonPrimitive(v.toString()) }) }
        val body = buildJsonObject { put("p", cursor.page); put("t", cursor.total); keys?.let { put("k", it) } }
        return Base64.getUrlEncoder().withoutPadding()
            .encodeToString(cipher.encrypt("$deadline:$body".encodeToByteArray(), cursorContext(grant, query)))
    }

    private fun decodeShelfCursor(value: String, grant: Grant, query: String): ShelfCursor {
        if (!value.matches(Regex("[A-Za-z0-9_-]{24,$MAX_CURSOR}"))) throw ReaderFailure("invalid_catalog_cursor")
        val text = try {
            cipher.decrypt(Base64.getUrlDecoder().decode(value), cursorContext(grant, query)).decodeToString()
        } catch (_: GeneralSecurityException) {
            throw ReaderFailure("invalid_catalog_cursor")
        } catch (_: IllegalArgumentException) {
            throw ReaderFailure("invalid_catalog_cursor")
        }
        val deadline = text.substringBefore(':').toLongOrNull()
        if (deadline == null || deadline <= clock.instant().epochSecond) throw ReaderFailure("invalid_catalog_cursor")
        return try {
            val body = Json.parseToJsonElement(text.substringAfter(':')).jsonObject
            val page = body.getValue("p").jsonPrimitive.int
            if (page !in 2..1000) throw ReaderFailure("invalid_catalog_cursor")
            val after = (body["k"] as? JsonArray)?.map { v -> val p = v.jsonPrimitive; if (p.isString) p.content else p.longOrNull ?: p.double }
            ShelfCursor(page, body.getValue("t").jsonPrimitive.int, after)
        } catch (e: ReaderFailure) { throw e } catch (_: Exception) { throw ReaderFailure("invalid_catalog_cursor") }
    }

    private fun decodeCursor(value: String, grant: Grant, query: String): Int {
        if (!value.matches(Regex("[A-Za-z0-9_-]{24,200}"))) throw ReaderFailure("invalid_catalog_cursor")
        val bytes = try {
            cipher.decrypt(Base64.getUrlDecoder().decode(value), cursorContext(grant, query))
        } catch (_: GeneralSecurityException) {
            throw ReaderFailure("invalid_catalog_cursor")
        } catch (_: IllegalArgumentException) {
            throw ReaderFailure("invalid_catalog_cursor")
        }
        val text = bytes.decodeToString()
        val page = text.substringBefore(':').toIntOrNull()
        val deadline = text.substringAfter(':').toLongOrNull()
        if (page == null || page !in 2..1000 || deadline == null || deadline <= clock.instant().epochSecond) {
            throw ReaderFailure("invalid_catalog_cursor")
        }
        return page
    }

    /** One book with the reader's place in it, from WordPerch or Kavita, so its page can offer "Resume". */
    suspend fun detail(token: String?, id: String): ShelfBook {
        val grant = grant(token)
        val book = withBook(grant, id) { _, row, label, _ -> ShelfBook(id, row.name, label) }
        val (facts, state) = withContext(Dispatchers.IO) {
            catalog.book(id) to store.dataSource.connection.use { db -> readingStates(db, grant.id)[id] }
        }
        return book.copy(author = book.author ?: facts?.author, progressPercent = state?.percent ?: 0, status = state?.status ?: "unread")
    }

    suspend fun cover(token: String?, id: String): Cover = withBook(token, id) { source, row, _, _ -> coverOf(source, row) }.also { showOnWall(id, it) }

    /** A book's own cover when it is one of several in its series, otherwise the series' cover. */
    private suspend fun coverOf(source: BookSource, row: UpstreamSeries): Cover =
        source.provider.cover(source.link, row.id, row.chapter.takeIf { it != WHOLE_SERIES })

    /**
     * Streams one book from the library into [path], at most [MAX_ORIGINAL_BYTES], and returns its SHA-256 in lowercase
     * hex. Core hashes what it wrote itself and refuses a copy whose length or hash differs from the provider's receipt.
     */
    private suspend fun acquire(source: BookSource, book: String, path: Path): String = try {
        withContext(Dispatchers.IO) {
            val digest = MessageDigest.getInstance("SHA-256")
            var written = 0L
            val receipt = Files.newOutputStream(path).use { out ->
                source.provider.content(source.link, book, MAX_ORIGINAL_BYTES) { bytes, offset, length ->
                    out.write(bytes, offset, length)
                    digest.update(bytes, offset, length)
                    written += length
                }
            }
            val sha256 = digest.digest().toHexString()
            if (written != receipt.bytes || !sha256.equals(receipt.sha256, ignoreCase = true)) throw LibraryFailure(LibraryFailure.INCOMPLETE)
            sha256
        }
    } catch (error: CancellationException) {
        throw error
    } catch (error: LibraryFailure) {
        throw error
    } catch (_: Exception) {
        throw LibraryFailure(LibraryFailure.UNAVAILABLE)
    }

    /** Keeps an opened cover for the sign-in wall, unless the owner turned the wall off. Never fails the cover. */
    private suspend fun showOnWall(id: String, cover: Cover) = withContext(Dispatchers.IO) {
        try {
            if (wordperch.server.admin.ServerSettings.signInCovers(store)) showcase.remember(id, cover)
        } catch (e: Exception) {
            if (e is CancellationException) throw e
        }
    }

    suspend fun prepare(token: String?, id: String): ReadingCopy = prepareForGrant(grant(token), id)

    /** A book's file as last fetched and checked: its edition and digest, its series' revision then, and when. */
    private data class VerifiedCopy(val edition: String, val digest: String, val revision: String, val at: Long, val textVersion: String = EPUB_TEXT_VERSION)

    /** The books opened since the server started, by book ID, each as its file was last fetched. */
    private val verifiedCopies = java.util.concurrent.ConcurrentHashMap<String, VerifiedCopy>()

    /** When each reused copy was last checked against the library in the background, by book ID, in [System.nanoTime]. */
    private val copyChecks = java.util.concurrent.ConcurrentHashMap<String, Long>()

    /**
     * Checks a reused copy of book [id] against the library behind the reader's back: the open stays instant, and a file
     * the library replaced (a rescan, say) is noticed on the next open rather than after the catalog's next sync. At most
     * one check a book every [COPY_CHECK_SECONDS].
     */
    private fun checkReusedCopy(source: BookSource, row: UpstreamSeries, id: String, digest: String) {
        // Measured on the monotonic clock: this spaces out the server's own work, whatever time the library keeps.
        val now = System.nanoTime()
        var due = false
        copyChecks.compute(id) { _, last -> if (last == null || now - last >= COPY_CHECK_SECONDS * 1_000_000_000L) now.also { due = true } else last }
        if (!due) return
        inBackground {
            // Asked again: the request's own answer belonged to the request.
            val files = source.provider.readingOrder(source.link, row.id).map { upstreamId(it.id) }
            val pick = if (row.chapter != WHOLE_SERIES) files.firstOrNull { it == row.chapter } else files.firstOrNull()
            if (pick == null) { verifiedCopies.remove(id); return@inBackground }
            val fetched = withContext(Dispatchers.IO) {
                val path = Files.createTempFile(staging, "check-", ".part")
                try { acquire(source, pick, path) } finally { Files.deleteIfExists(path) }
            }
            if (fetched != digest) verifiedCopies.computeIfPresent(id) { _, v -> v.takeIf { it.digest != digest } }
        }
    }

    /**
     * The edition of book [id] prepared from the file with [digest], as text read the current way, and that text's version;
     * null if there is none. The file's format needn't be read again: a KEPUB prepared before #126 as a plain EPUB keeps
     * that edition, whose text is the same, and its pages are drawn from the converted copy all the same.
     */
    private fun preparedFrom(id: String, digest: String): Pair<String, String>? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT id, text_version FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version IN (?,?,?)").use {
            it.setString(1, id); it.setString(2, digest)
            REUSABLE_TEXT_VERSIONS.forEachIndexed { i, version -> it.setString(3 + i, version) }
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) to rows.getString(2) else null }
        }
    }

    private suspend fun prepareForGrant(grant: Grant, id: String, next: Boolean = true): ReadingCopy {
        val staged = try { withReadableBook(grant, id, order = true) { source, row, _, account ->
            if (!account.canDownload) throw ReaderFailure("download_denied")
            // Resuming a book (#77): while the catalog's revision of its series is the one its file was fetched at, and
            // for an hour at most, the copy prepared then is the book. A changed series is fetched and checked again.
            val revision = if (source.own) withContext(Dispatchers.IO) { catalog.revision(row.id) } else null
            verifiedCopies[id]?.takeIf { v ->
                revision != null && v.revision == revision && clock.instant().epochSecond - v.at < VERIFIED_SECONDS &&
                    withContext(Dispatchers.IO) { Files.isRegularFile(staging.resolve("originals").resolve("${v.digest}.epub"), NOFOLLOW_LINKS) }
            }?.let { v ->
                checkReusedCopy(source, row, id, v.digest)
                return@withReadableBook Staged(v.digest, row.name, null, v.textVersion, existing = v.edition, revision = revision, reused = true)
            }
            val files = source.readingOrder(row.id).map { upstreamId(it.id) }
            // A book is one Kavita chapter. Chapter "0" is a series' only book; an ID from before the catalog that names
            // a series with several books reads its first until the catalog gives each book its own ID.
            val pick = when {
                row.chapter != WHOLE_SERIES -> files.firstOrNull { it == row.chapter } ?: throw ReaderFailure("book_not_found")
                files.isEmpty() -> throw ReaderFailure("edition_selection_required")
                else -> files.first()
            }
            val title = row.name
            withContext(Dispatchers.IO) {
                val path = Files.createTempFile(staging, "epub-", ".part")
                try {
                    val digest = try {
                        acquire(source, pick, path)
                    } catch (e: LibraryFailure) {
                        // A failure about this one file reaches the reader as it is; one about the library stays a library failure.
                        throw if (e.reason in LibraryFailure.CONTENT) ReaderFailure(e.reason) else e
                    }
                    // A text PDF becomes the same reading model as an EPUB (#124), a comic a run of pages (#125), and a
                    // KEPUB or FB2 the EPUB made from it (#126); anything else must be an EPUB. Only a comic may be larger
                    // than an EPUB. A Kindle book is refused here.
                    val isPdf = Pdf.isPdf(path)
                    val isComic = !isPdf && Comic.kind(path) != null
                    if (!isComic && Files.size(path) > MAX_EPUB_BYTES) throw ReaderFailure(LibraryFailure.TOO_LARGE)
                    // Reopening a book (#77): the EPUB Kavita sent is the one already prepared, so its text and blocks are
                    // in place and it needs no second reading. The bytes just fetched, which match the digest, replace
                    // the kept original, so one changed or damaged on disk is whole again. A KEPUB's or FB2's converted
                    // copy is made again from it when next read.
                    if (!isPdf && !isComic) preparedFrom(id, digest)?.let { (edition, textVersion) ->
                        val kept = staging.resolve("originals").resolve("$digest.epub")
                        if (Files.isRegularFile(kept, NOFOLLOW_LINKS)) {
                            FileChannel.open(path, WRITE).use { it.force(true) }
                            synchronized(originalsLock) { Files.move(path, kept, ATOMIC_MOVE, REPLACE_EXISTING) }
                            return@withContext Staged(digest, title, null, textVersion, existing = edition, revision = revision)
                        }
                    }
                    val ebook = if (isPdf || isComic) null else Ebooks.format(path)
                    val pdf = if (isPdf) Pdf.read(path) else null
                    val comic = if (isComic) Comic.read(path, Files.createDirectories(pageCache(digest).resolve("src"))) else null
                    val converted = ebook?.let { convertedCopy(digest).also { target -> Ebooks.convert(path, it, target) } }
                    val publication = pdf?.publication ?: comic?.publication ?: Epub.readPublication(converted ?: path)
                    val originals = Files.createDirectories(staging.resolve("originals"))
                    FileChannel.open(path, WRITE).use { it.force(true) }
                    // The same content digest always names the same verified bytes. Every original keeps the
                    // ".epub" name that backups and restores look for; a PDF is told apart by its own first bytes.
                    synchronized(originalsLock) {
                        val target = originals.resolve("$digest.epub")
                        Files.move(path, target, ATOMIC_MOVE)
                        store.transaction { db -> OfflineCopies.kept(db, digest, Files.size(target), clock.instant().epochSecond) }
                    }
                    val layout = pdf?.layout ?: comic?.layout
                    layout?.let { keepLayout(digest, it) }
                    val version = when { pdf != null -> PDF_TEXT_VERSION; comic != null -> COMIC_TEXT_VERSION; else -> ebook?.textVersion ?: EPUB_TEXT_VERSION }
                    Staged(digest, title, publication, version, layout, revision = revision)
                } finally {
                    // A cancelled client still releases its private temporary bytes.
                    withContext(NonCancellable + Dispatchers.IO) { Files.deleteIfExists(path) }
                }
            }
        } } catch (e: LibraryFailure) {
            // The library can't be reached: a book the reader opened before opens from the copy kept for it.
            if (e.reason !in OfflineCopies.DOWN) throw e
            return offlineCopy(grant, id) ?: throw e
        }
        val blockDescriptors = staged.publication?.let { withContext(Dispatchers.Default) { readingBlocks(it.resources) } }.orEmpty()
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val textVersion = staged.textVersion
                // The original read again counts as read now, in the same transaction as the rest.
                if (staged.existing != null) staging.resolve("originals").resolve("${staged.digest}.epub").let { kept ->
                    OfflineCopies.kept(db, staged.digest, Files.size(kept), clock.instant().epochSecond)
                }
                val edition = staged.existing ?: run {
                    val publication = requireNotNull(staged.publication)
                    db.prepareStatement("INSERT OR IGNORE INTO reading_edition VALUES(?,?,?,?)").use {
                        it.setString(1, UUID.randomUUID().toString())
                        it.setString(2, id)
                        it.setString(3, staged.digest)
                        it.setString(4, textVersion)
                        it.executeUpdate()
                    }
                    val inserted = db.prepareStatement("""
                        SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?
                    """).use {
                        it.setString(1, id)
                        it.setString(2, staged.digest)
                        it.setString(3, textVersion)
                        it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
                    }
                    db.prepareStatement("INSERT OR IGNORE INTO reading_resource VALUES(?,?,?,?)").use { insert ->
                        for (resource in publication.resources) {
                            insert.setString(1, inserted)
                            insert.setString(2, resource.href)
                            insert.setString(3, resource.text)
                            insert.setString(4, resource.textSha256)
                            insert.addBatch()
                        }
                        insert.executeBatch()
                    }
                    db.prepareStatement("INSERT OR IGNORE INTO reading_block VALUES(?,?,?,?,?,?,?)").use { insert ->
                        for (block in blockDescriptors) {
                            insert.setString(1, inserted)
                            insert.setString(2, block.id)
                            insert.setString(3, block.href)
                            insert.setInt(4, block.spineIndex)
                            insert.setInt(5, block.start)
                            insert.setInt(6, block.end)
                            insert.setString(7, block.sha256)
                            insert.addBatch()
                        }
                        insert.executeBatch()
                    }
                    db.prepareStatement("INSERT OR IGNORE INTO edition_metadata VALUES(?,?)").use {
                        it.setString(1, inserted)
                        it.setString(2, Json.encodeToString(publication.metadata))
                        it.executeUpdate()
                    }
                    inserted
                }
                // A replaced file: the reader's notes follow their passages into it, or wait for them to review.
                NoteCarryOver.carryOver(db, grant.id, id, edition, clock.instant().epochSecond)
                val carried = NoteCarryOver.carryPlaces(db, grant.id, id, edition)
                ReadingCopy(edition, staged.title, staged.digest, textVersion, staged.layout?.let { layoutName(it) },
                    placeNotice = "another_edition".takeIf { carried.lostPlace })
            }
        }.also { copy ->
            // A fresh fetch starts the hour again; reusing the copy leaves its entry as it is, or gone if the check
            // behind the open found the library's file changed meanwhile.
            // A copy without pages (an EPUB, or the EPUB made from a KEPUB or FB2) needs nothing more to be reused.
            if (copy.textVersion in REUSABLE_TEXT_VERSIONS && staged.revision != null && !staged.reused) {
                verifiedCopies[id] = VerifiedCopy(copy.editionId, copy.sourceSha256, staged.revision, clock.instant().epochSecond, copy.textVersion)
            }
            // A copy reused within the hour (#77) wrote no file, and the open that verified it already fetched the next book.
            if (next && !staged.reused) prepareNext(grant, id)
            if (staged.existing == null) inBackground { evictOriginals(keep = copy.sourceSha256) }
        }
    }

    /** Chapters' markup, kept for the books read lately: a book's chapters are asked for again and again. */
    private val markups = object : LinkedHashMap<String, ChapterMarkup>(64, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ChapterMarkup>) = size > 400
    }

    /** The prepared book's file, for a reader who may read [edition]; named by the digest it was checked against. */
    private suspend fun preparedFile(token: String?, edition: String, display: Boolean = false): Pair<String, Path> {
        // A paired TV reads its reader's books with the TV's own token.
        val grant = if (display) displayGrant(token).second else grant(token)
        val digest = withEdition(grant, edition) { db, _ ->
            db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
                it.setString(1, edition)
                it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
            }
        }
        check(digest.matches(Regex("[a-f0-9]{64}")))
        val path = staging.resolve("originals").resolve("$digest.epub")
        if (!withContext(Dispatchers.IO) { Files.isRegularFile(path, NOFOLLOW_LINKS) }) throw ReaderFailure("edition_requires_prepare")
        return digest to path
    }

    /** Headings, emphasis, notes and pictures in one chapter (rich typography); the text itself is unchanged. */
    suspend fun markup(token: String?, edition: String, href: String, display: Boolean = false): ChapterMarkup {
        val (digest, path) = preparedFile(token, edition, display)
        val key = "$digest\n$href"
        synchronized(markups) { markups[key] }?.let { return it }
        val found = withContext(Dispatchers.IO) { ChapterMarkup(href, if (Pdf.isPdf(path)) Pdf.markup(path, href) else Epub.markup(readable(digest, path), href)) }
        synchronized(markups) { markups[key] = found }
        return found
    }

    /** A picture from the book, when the book lists it as one. */
    suspend fun image(token: String?, edition: String, entry: String, display: Boolean = false): Pair<ByteArray, String> {
        val (digest, path) = preparedFile(token, edition, display)
        return withContext(Dispatchers.IO) { Epub.image(readable(digest, path), entry) } ?: throw ReaderFailure("image_not_found")
    }

    /** Where the EPUB made from a KEPUB or FB2 original is kept (#126): a cache beside the originals, never backed up. */
    private fun convertedCopy(digest: String): Path = staging.resolve("converted").resolve("$digest.epub")
    private val formats = java.util.concurrent.ConcurrentHashMap<String, java.util.Optional<Ebooks.Format>>()

    /**
     * The EPUB to read [original] through: the original itself, or the EPUB made from a KEPUB or FB2. One that has gone
     * (a restore, a cleared cache) is made again from the original; the conversion gives the same bytes every time.
     */
    private fun readable(digest: String, original: Path): Path {
        val format = formats.getOrPut(digest) { java.util.Optional.ofNullable(runCatching { Ebooks.format(original) }.getOrNull()) }.orElse(null)
            ?: return original
        val target = convertedCopy(digest)
        if (!Files.isRegularFile(target, NOFOLLOW_LINKS)) synchronized(formats) { if (!Files.isRegularFile(target, NOFOLLOW_LINKS)) Ebooks.convert(original, format, target) }
        return target
    }

    suspend fun original(token: String?, edition: String): OriginalEpub = originalFor(grant(token), edition)

    private val originalTickets = java.util.concurrent.ConcurrentHashMap<String, Triple<Grant, String, Long>>()

    /**
     * A one-time link to the book's original file for the next five minutes, for a phone's or tablet's own browser
     * to download, which doesn't share the app's sign-in (#124). The reader must be able to open the book now.
     */
    suspend fun originalTicket(token: String?, edition: String): String {
        val grant = grant(token)
        originalFor(grant, edition)
        val now = clock.instant().epochSecond
        originalTickets.entries.removeIf { it.value.third < now }
        val ticket = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also { java.security.SecureRandom().nextBytes(it) })
        originalTickets[ticket] = Triple(grant, edition, now + 300)
        return ticket
    }

    /** The original a [ticket] was issued for, once; the reader's access is checked again. */
    suspend fun originalByTicket(ticket: String, edition: String): OriginalEpub {
        val (grant, wanted, expires) = originalTickets.remove(ticket) ?: throw ReaderFailure("sign_in_required")
        if (wanted != edition || expires < clock.instant().epochSecond) throw ReaderFailure("sign_in_required")
        return originalFor(grant, edition)
    }

    /** Where a PDF's drawn pages and layout are kept: derived from the original, so they can always be made again. */
    private fun pageCache(digest: String): Path = staging.resolve("pages").resolve(digest)

    private val layouts = object : LinkedHashMap<String, PdfLayout>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, PdfLayout>) = size > 32
    }

    private fun keepLayout(digest: String, layout: PdfLayout) {
        synchronized(layouts) { layouts[digest] = layout }
        runCatching { writeAtomically(pageCache(digest).resolve("layout-1.json"), Json.encodeToString(layout).encodeToByteArray()) }
    }

    private fun writeAtomically(target: Path, bytes: ByteArray) {
        Files.createDirectories(target.parent)
        val part = Files.createTempFile(target.parent, "page-", ".part")
        try {
            Files.write(part, bytes)
            Files.move(part, target, ATOMIC_MOVE)
        } finally {
            Files.deleteIfExists(part)
        }
    }

    /** A prepared PDF's pages, for reading it in its original layout (#124). An EPUB has none. */
    suspend fun pdfLayout(token: String?, edition: String, display: Boolean = false): PdfLayout {
        val (digest, path) = preparedFile(token, edition, display)
        return layoutOf(digest, path)
    }

    private suspend fun layoutOf(digest: String, path: Path): PdfLayout {
        synchronized(layouts) { layouts[digest] }?.let { return it }
        return withContext(Dispatchers.IO) {
            val pdf = Pdf.isPdf(path)
            if (!pdf && Comic.kind(path) == null) throw ReaderFailure("not_a_pdf")
            val kept = pageCache(digest).resolve("layout-1.json")
            val layout = runCatching { Json.decodeFromString<PdfLayout>(Files.readString(kept)) }.getOrNull()
                ?: pageGate.withPermit {
                    if (pdf) Pdf.read(path).layout
                    else Comic.read(path, Files.createDirectories(pageCache(digest).resolve("src"))).layout
                }
            keepLayout(digest, layout)
            layout
        }
    }

    /** At most two pages are drawn at once: drawing takes memory in proportion to the page. */
    private val pageGate = kotlinx.coroutines.sync.Semaphore(2)

    /**
     * Draws every page of a PDF at one width ahead of the reader (#150), so turning a page doesn't wait for it. The
     * pages drawn are kept as files, so a resumed or restarted job continues with the first page not drawn yet.
     */
    private val pdfPages = object : JobKind {
        override val id = PDF_PAGES_JOB

        override suspend fun run(job: JobRun) {
            val digest = job.subject.substringBefore('/')
            val width = job.subject.substringAfter('/').toIntOrNull()?.takeIf { it in PDF_PAGE_WIDTHS } ?: throw JobFailure("original_missing")
            check(digest.matches(Regex("[a-f0-9]{64}")))
            val path = staging.resolve("originals").resolve("$digest.epub")
            if (!withContext(Dispatchers.IO) { Files.isRegularFile(path, NOFOLLOW_LINKS) }) throw JobFailure("original_missing")
            val layout = layoutOf(digest, path)
            val pages = layout.pages.size
            fun kept(page: Int) = pageCache(digest).resolve("$page-$width.${if (layout.text) "png" else "jpg"}")
            var done = withContext(Dispatchers.IO) { (1..pages).count { Files.isRegularFile(kept(it)) } }
            job.progress(done.toLong(), pages.toLong())
            for (page in 1..pages) {
                val target = kept(page)
                val drew = withContext(Dispatchers.IO) {
                    pageGate.withPermit {
                        if (Files.isRegularFile(target)) false
                        else { writeAtomically(target, drawPage(layout, digest, path, page, width)); true }
                    }
                }
                if (drew) {
                    done++
                    job.progress(done.toLong(), pages.toLong(), checkpoint = page.toString())
                }
            }
        }

        override fun advice(reason: String) = when (reason) {
            "original_missing" -> "The book's file is no longer on the server. Its pages are drawn again the next time a reader opens it."
            else -> Jobs.advice(reason)
        }
    }

    /** Draws page [page] (from 1) of a prepared PDF or comic, [width] pixels wide. */
    private fun drawPage(layout: PdfLayout, digest: String, path: Path, page: Int, width: Int): ByteArray =
        if (layout.comic) Comic.render(path, page - 1, width, pageCache(digest).resolve("src"))
        else Pdf.render(path, page - 1, width, layout.text)

    /**
     * Page [page] (from 1) of a prepared PDF, [width] pixels wide, drawn once and then kept. Its tag names the
     * original, the page and the width, so a reader that already has [known] gets no bytes back.
     */
    suspend fun pdfPage(token: String?, edition: String, page: Int, width: Int, known: String?, display: Boolean = false): PageImage {
        if (width !in PDF_PAGE_WIDTHS) throw ReaderFailure("invalid_page_request")
        val (digest, path) = preparedFile(token, edition, display)
        val layout = layoutOf(digest, path)
        if (page !in 1..layout.pages.size) throw ReaderFailure("page_not_found")
        val type = if (layout.text) "image/png" else "image/jpeg"
        val tag = "\"$digest-$page-$width-1\""
        if (known == tag) return PageImage(tag, type, null)
        val kept = pageCache(digest).resolve("$page-$width.${if (layout.text) "png" else "jpg"}")
        var drawn = false
        val bytes = withContext(Dispatchers.IO) {
            runCatching { Files.readAllBytes(kept) }.getOrNull() ?: pageGate.withPermit {
                runCatching { Files.readAllBytes(kept) }.getOrNull()
                    ?: drawPage(layout, digest, path, page, width).also { drawn = true; runCatching { writeAtomically(kept, it) } }
            }
        }
        // A page drawn on demand means the rest aren't yet: the queue draws them ahead of the reader, once a day at most,
        // so a job the owner cancelled isn't started again by the next page turn.
        val queue = jobs
        if (drawn && queue != null && layout.pages.size > 1 &&
            withContext(Dispatchers.IO) { queue.wants(PDF_PAGES_JOB, "$digest/$width", 86_400) }) runCatching {
            val grant = if (display) displayGrant(token).second else grant(token)
            val title = runCatching { withNamedEdition(grant, edition) { _, _, name -> name } }.getOrNull()
            withContext(Dispatchers.IO) {
                queue.submit(PDF_PAGES_JOB, "$digest/$width", title?.let { "Draw the pages of “$it”" } ?: "Draw a book's pages", grant.id,
                    unlessFinishedWithin = 86_400)
            }
        }
        return PageImage(tag, type, bytes)
    }

    /**
     * The words on page [page] (from 1) of a prepared PDF and where each is in its chapter's text, for drawing
     * highlights over the page and choosing words on it (#124). Found once a chapter at a time, then kept with the
     * page's pictures. A scan's pages have no words.
     */
    suspend fun pdfWords(token: String?, edition: String, page: Int, display: Boolean = false): PdfWords {
        val (digest, path) = preparedFile(token, edition, display)
        val layout = layoutOf(digest, path)
        val at = layout.pages.getOrNull(page - 1) ?: throw ReaderFailure("page_not_found")
        if (!layout.text) return PdfWords(at.href, emptyList())
        fun kept(n: Int) = pageCache(digest).resolve("words-$n-$PDF_WORDS_VERSION.json")
        fun read() = runCatching { Json.decodeFromString<PdfWords>(Files.readString(kept(page))) }.getOrNull()
        return withContext(Dispatchers.IO) {
            read() ?: pageGate.withPermit {
                read() ?: Pdf.words(path, page - 1).let { chapter ->
                    for ((n, words) in chapter) runCatching { writeAtomically(kept(n + 1), Json.encodeToString(words).encodeToByteArray()) }
                    chapter.getValue(page - 1)
                }
            }
        }
    }

    private suspend fun originalFor(grant: Grant, edition: String): OriginalEpub {
        // A borrowed book is read here, never downloaded (#100).
        val borrowed = withContext(Dispatchers.IO) {
            store.transaction { db ->
                val work = db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
                    it.setString(1, edition); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
                }
                work != null && Loans.open(db, grant.id, work, clock.instant().epochSecond) != null
            }
        }
        if (borrowed) throw ReaderFailure("download_denied")
        val (digest, title) = withEdition(grant, edition) { db, _ ->
            val digest = db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
                it.setString(1, edition)
                it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
            }
            // The file is named after the book, as its own metadata gives the title.
            val title = db.prepareStatement("SELECT fields FROM edition_metadata WHERE edition_id=?").use {
                it.setString(1, edition)
                it.executeQuery().use { rows -> if (rows.next()) runCatching { Json.decodeFromString<PublicationMetadata>(rows.getString(1)).title }.getOrNull() else null }
            }
            digest to title
        }
        check(digest.matches(Regex("[a-f0-9]{64}")))
        // A kept original that is gone or no longer matches its digest must be fetched again: the next prepare can't
        // reuse the copy verified earlier (#77) without checking it.
        fun stale(): Nothing {
            verifiedCopies.values.removeIf { it.digest == digest }
            throw ReaderFailure("edition_requires_prepare")
        }
        return withContext(Dispatchers.IO) {
            val path = staging.resolve("originals").resolve("$digest.epub")
            if (!Files.isRegularFile(path, NOFOLLOW_LINKS)) stale()
            val size = Files.size(path)
            if (size !in 1..MAX_ORIGINAL_BYTES) stale()
            val checksum = MessageDigest.getInstance("SHA-256")
            DigestInputStream(Files.newInputStream(path), checksum).use { bytes ->
                var total = 0L
                val buffer = ByteArray(32 * 1024)
                while (total <= size) {
                    val count = bytes.read(buffer)
                    if (count < 0) break
                    total += count
                }
                if (total != size) stale()
            }
            if (checksum.digest().toHexString() != digest) stale()
            val pdf = Pdf.isPdf(path)
            val comic = if (pdf) null else Comic.kind(path)
            OriginalEpub(path, digest, pdf = pdf, title = title, comic = comic,
                ebook = if (pdf || comic != null) null else runCatching { Ebooks.format(path) }.getOrNull())
        }
    }

    suspend fun manifest(token: String?, edition: String): ReadingManifest = withEdition(token, edition) { db, _ ->
        val identity = db.prepareStatement("SELECT source_sha256,text_version FROM reading_edition WHERE id=?").use {
            it.setString(1, edition)
            it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) to rows.getString(2) }
        }
        val blocks = db.prepareStatement("""
            SELECT id,href,spine_index,start_utf16,end_utf16,sha256 FROM reading_block
            WHERE edition_id=? ORDER BY spine_index,start_utf16
        """).use {
            it.setString(1, edition)
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) add(BlockDescriptor(rows.getString(1), rows.getString(2), rows.getInt(3),
                        rows.getInt(4), rows.getInt(5), rows.getString(6)))
                }
            }
        }
        if (blocks.isEmpty()) throw ReaderFailure("edition_requires_prepare")
        ReadingManifest(edition, identity.first, identity.second, blocks)
    }

    suspend fun block(token: String?, edition: String, id: String): TextBlock = withEdition(token, edition) { db, _ ->
        db.prepareStatement("""
            SELECT b.id,b.href,b.spine_index,b.start_utf16,b.end_utf16,b.sha256,r.text
            FROM reading_block b JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
            WHERE b.edition_id=? AND b.id=?
        """).use {
            it.setString(1, edition)
            it.setString(2, id)
            it.executeQuery().use { rows ->
                if (!rows.next()) throw ReaderFailure("book_not_found")
                val descriptor = BlockDescriptor(rows.getString(1), rows.getString(2), rows.getInt(3),
                    rows.getInt(4), rows.getInt(5), rows.getString(6))
                val text = rows.getString(7).substring(descriptor.start, descriptor.end)
                check(sha256(text.encodeToByteArray()) == descriptor.sha256) { "Stored block digest mismatch." }
                TextBlock(descriptor, text)
            }
        }
    }

    suspend fun editionMetadata(token: String?, edition: String): PublicationMetadata? =
        withEdition(token, edition) { db, _ ->
            publicationPackage(db, edition)?.publication
        }

    suspend fun exportPublicationMetadata(token: String?, edition: String): PublicationMetadataExport? =
        withEdition(token, edition) { db, _ -> publicationPackage(db, edition) }

    private fun publicationPackage(db: Connection, edition: String): PublicationMetadataExport? =
        db.prepareStatement("""
            SELECT e.source_sha256,e.text_version,m.fields FROM reading_edition e
            JOIN edition_metadata m ON m.edition_id=e.id WHERE e.id=?
        """).use {
            it.setString(1, edition)
            it.executeQuery().use { rows ->
                if (rows.next()) PublicationMetadataExport("wordperch-publication-v1", rows.getString(1), rows.getString(2),
                    Json.decodeFromString<PublicationMetadata>(rows.getString(3))) else null
            }
        }

    suspend fun readCheckpoint(token: String?, edition: String): Checkpoint? {
        val grant = grant(token)
        // Kavita's live place is read in the same check of the reader's access as the edition itself (#77).
        return withCheckedEdition(grant, edition, live = true) { db, user, _, live ->
            val ours = checkpoint(db, user, edition)
            val place = openingPlace(db, user, edition, live) ?: return@withCheckedEdition ours
            // Kavita's place carries this device's revision, so the next save still checks it.
            if (ours != null && ours.href == place.href && ours.offset == place.offset) ours
            else Checkpoint(place.href, place.offset, ours?.revision ?: 0)
        }
    }

    /** Kavita's live position in a book, read from Kavita now; null when it has none or can't be reached. */
    private suspend fun kavitaLive(grant: Grant, book: String): ProgressLocator? = try {
        val chapter = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> Copies.of(db, connection, book)?.chapter }?.takeIf { c -> c != WHOLE_SERIES }
        }
            // A book the catalog knows but the reader hasn't prepared has its Kavita chapter there.
            ?: withContext(Dispatchers.IO) { catalog.book(book)?.upstreamChapter?.takeIf { it != WHOLE_SERIES } }
        chapter?.let { c -> withBook(grant, book) { source, _, _, _ -> if (source.own) source.provider.progress(source.link, c) else null } }
    } catch (e: CancellationException) { throw e } catch (_: Exception) { null }

    /** Kavita's place in an edition: the synced page, brought up to date and to the paragraph by [live]. */
    private fun kavitaPlaceIn(db: Connection, principal: String, edition: String, hrefs: List<String>, live: ProgressLocator?): ReadPlace? {
        val book = bookOfEdition(db, edition) ?: return null
        val stored = kavitaProgressFor(principal, book)
        // The library reports Kavita's page as the section and its scroll anchor as the anchor.
        val page = live?.section ?: 0
        val progress = if (live != null && page > 0) KavitaProgress(page, stored?.pages ?: hrefs.size, live.updatedAt ?: stored?.lastReadAt)
        else stored
        val place = kavitaPlace(hrefs, progress) ?: return null
        if (place.whole || live?.anchor.isNullOrBlank() || live?.section != progress?.pagesRead) return place
        val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition)
            it.setString(2, place.href)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        } ?: return place
        return place.copy(offset = anchorOffset(text, live?.anchor))
    }

    /** Kavita's progress for this reader in a book, when the catalog has it. */
    private fun kavitaProgressFor(principal: String, book: String): KavitaProgress? = try {
        if (catalog.ready(principal)) catalog.kavitaProgress(principal)[book] else null
    } catch (_: Exception) { null }

    /** Where to open an edition: the place saved most recently, here or in Kavita's reader. */
    private fun openingPlace(db: Connection, principal: String, edition: String, live: ProgressLocator?): ReadPlace? {
        val hrefs = sectionHrefs(db, edition)
        return latestPlace(hrefs, ourPlace(db, principal, edition), kavitaPlaceIn(db, principal, edition, hrefs, live))
    }

    /** How far the reader has read an edition in either reader, so answers stop there. */
    suspend fun writeCheckpoint(token: String?, edition: String, principal: String, operation: String, expected: Int,
                                request: CheckpointRequest): CheckpointWrite {
        val grant = grant(token)
        if (grant.id != principal) throw ReaderFailure("checkpoint_reader_changed")
        return withEdition(grant, edition) { db, user ->
            saveCheckpoint(db, user, edition, operation, expected, request)
        }
    }

    suspend fun sendDisplayReading(token: String?, edition: String, input: DisplayReadingInput): DisplayRevision {
        val grant = grant(token)
        return withNamedEdition(grant, edition) { db, user, title ->
            shareReading(db, user, edition, title, grant.session, input, clock.instant().epochSecond)
        }
    }

    suspend fun updateDisplayReading(token: String?, edition: String, input: DisplayCommand): DisplayRevision {
        val grant = grant(token)
        return withEdition(grant, edition) { db, user ->
            applyDisplayCommand(db, user, edition, grant.session, input, clock.instant().epochSecond)
        }
    }

    suspend fun readDisplay(token: String): DisplayReading? {
        val attachment = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> displayAttachment(db, token, clock.instant().epochSecond) }
        } ?: return null
        val grant = grantForDigest(attachment.readerSession)
        return withEdition(grant, attachment.edition) { db, _ ->
            val current = displayAttachment(db, token, clock.instant().epochSecond) ?: return@withEdition null
            if (current.edition != attachment.edition || !current.readerSession.contentEquals(attachment.readerSession))
                return@withEdition null
            DisplayReading(current.title, displayWord(db, current.edition, current.href, current.offset), current.revision)
        }
    }

    /** The reader [token] is signed in as, or with [display], the reader a paired TV reads for. */
    suspend fun readerId(token: String?, display: Boolean = false): String = (if (display) displayGrant(token).second else grant(token)).id

    private suspend fun displayGrant(token: String?): Pair<DisplayDevice, Grant> {
        if (token == null || !Regex("[A-Za-z0-9_-]{43}").matches(token)) throw ReaderFailure("sign_in_required")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val now = clock.instant().epochSecond
                db.prepareStatement("""
                    SELECT d.id, d.name, d.expires_at, r.id, r.upstream_id, r.name, r.key_ciphertext, r.upstream_created_utc, r.key_in_vault
                    FROM display_device d
                    JOIN library_reader r ON r.id = d.principal_id
                    JOIN library_active_source a ON a.connection_id = r.connection_id
                    WHERE d.verifier = ? AND d.expires_at > ? AND r.active = 1 AND a.connection_id = ?
                """).use {
                    it.setBytes(1, verifier(token))
                    it.setLong(2, now)
                    it.setString(3, connection)
                    it.executeQuery().use { rows ->
                        if (!rows.next()) throw ReaderFailure("sign_in_required")
                        val device = DisplayDevice(rows.getString(1), rows.getString(2), rows.getLong(3))
                        val grant = Grant(rows.getString(4), rows.getString(5), rows.getString(6), rows.getBytes(7), null, rows.getString(8), verifier(token),
                            inVault = rows.getInt(9) == 1)
                        device to grant
                    }
                }
            }
        }
    }

    suspend fun gradeCard(token: String?, display: Boolean, input: CardGrade, expectedOwner: String? = null): CardReview {
        val pairing = if (display) displayGrant(token) else null
        val who = pairing?.second ?: grant(token)
        if (expectedOwner != null && expectedOwner != (pairing?.first?.id ?: who.id))
            throw ReaderFailure("checkpoint_reader_changed")
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, who)) throw ReaderFailure("sign_in_required")
                CardReviews.apply(db, who.id, input, clock.instant().epochSecond)
            }
        }
    }

    /** Read notes without reloading Kavita or preparing an edition. Tie-break on id when edits share a second. */
    suspend fun notebook(token: String?, display: Boolean, before: String?, afterId: String?): NotebookPage {
        val who = if (display) displayGrant(token).second else grant(token)
        val until = before?.toLongOrNull() ?: Long.MAX_VALUE
        if ((before == null) != (afterId == null) || (before != null && before.toLongOrNull() == null) ||
            afterId != null && afterId.length !in 1..256) throw ReaderFailure("invalid_catalog_query")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, who)) throw ReaderFailure("sign_in_required")
                val rows = loadDisplayNotes(db, who.id, 61, until, afterId.orEmpty(), full = true, now = clock.instant().epochSecond)
                NotebookPage(rows.take(60), rows.size > 60,
                    if (!display && before == null) wordperch.server.assistant.ReadingUi.forms else emptyMap())
            }
        }
    }

    /** The reader's own highlights across every book (#143), searched and filtered here, a page at a time. */
    suspend fun highlights(token: String?, display: Boolean, filter: HighlightFilter, cursor: String?): HighlightPage {
        val who = if (display) displayGrant(token).second else grant(token)
        val checked = filter.checked()
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, who)) throw ReaderFailure("sign_in_required")
                HighlightStore.page(db, who.id, checked, cursor)
            }
        }
    }

    /** The highlights [request] picks, as a Markdown or CSV file: for the reader's own devices, never a shared TV. */
    suspend fun highlightExport(token: String?, request: HighlightExportRequest): ExportFile = highlightFile(grant(token).id, request.checked())

    // As for the account export: a browser or phone downloads through a five-minute, one-use link.
    private val highlightTickets = java.util.concurrent.ConcurrentHashMap<String, Triple<String, Long, HighlightExportRequest>>()

    suspend fun highlightExportTicket(token: String?, request: HighlightExportRequest): String {
        val checked = request.checked()
        val grant = grant(token)
        val now = clock.instant().epochSecond
        highlightTickets.entries.removeIf { it.value.second < now }
        val bytes = ByteArray(32).also { java.security.SecureRandom().nextBytes(it) }
        val ticket = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
        highlightTickets[ticket] = Triple(grant.id, now + 300, checked)
        return ticket
    }

    suspend fun highlightExportByTicket(ticket: String): ExportFile {
        val (principal, expires, request) = highlightTickets.remove(ticket) ?: throw ReaderFailure("sign_in_required")
        if (expires < clock.instant().epochSecond) throw ReaderFailure("sign_in_required")
        return highlightFile(principal, request)
    }

    private suspend fun highlightFile(principal: String, request: HighlightExportRequest): ExportFile = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            val active = db.prepareStatement("SELECT 1 FROM library_reader WHERE id=? AND active=1").use {
                it.setString(1, principal); it.executeQuery().use { r -> r.next() }
            }
            if (!active) throw ReaderFailure("sign_in_required")
            val now = clock.instant().epochSecond
            val rows = HighlightStore.matching(db, principal, request.filter)
            val day = java.time.LocalDate.ofInstant(clock.instant(), java.time.ZoneOffset.UTC)
            if (request.format == "csv") ExportFile(HighlightStore.csv(rows).encodeToByteArray(), "WordPerch highlights $day.csv", false)
            else ExportFile(HighlightStore.markdown(rows, request.filter, now).encodeToByteArray(), "WordPerch highlights $day.md", false)
        }
    }

    /**
     * [wpm] is the reader's Reading speed on the asking device, for Home's short reads (#99). [utcOffset] is its clock's
     * minutes ahead of UTC, so "the same all day" follows the reader's day; without it, the server's.
     */
    suspend fun displayHome(token: String?, query: String, wpm: Int? = null, utcOffset: Int? = null): DisplayCinemaHome {
        val (device, grant) = displayGrant(token)
        return home(grant, query, device, wpm, utcOffset)
    }

    /** The same home a paired TV shows, for a signed-in reader on a phone, tablet or the web. */
    suspend fun readerHome(token: String?, query: String, wpm: Int? = null, utcOffset: Int? = null): DisplayCinemaHome =
        home(grant(token), query, null, wpm, utcOffset)

    /** The reader's date now: from their clock's [utcOffset] when it is a real one (UTC-14 to UTC+14), else the server's. */
    internal fun readerDay(utcOffset: Int?): java.time.LocalDate {
        val zone = utcOffset?.takeIf { it in -840..840 }?.let { java.time.ZoneOffset.ofTotalSeconds(it * 60) } ?: java.time.ZoneId.systemDefault()
        return java.time.LocalDate.ofInstant(clock.instant(), zone)
    }

    private suspend fun home(grant: Grant, query: String, device: DisplayDevice?, wpm: Int? = null, utcOffset: Int? = null): DisplayCinemaHome {
        val trimmed = query.trim()
        // Books the reader has a place in, wherever they fall in the library's own order.
        val inProgress = if (trimmed.isNotEmpty()) emptyList() else withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("""
                    SELECT s.upstream_series FROM reading_checkpoint c
                    JOIN reading_edition e ON e.id = c.edition_id
                    JOIN library_copy s ON s.work_id = e.series_id
                    WHERE c.principal_id = ? AND s.connection_id = ?
                    GROUP BY s.upstream_series ORDER BY MAX(c.rowid) DESC LIMIT 12
                """).use {
                    it.setString(1, grant.id)
                    it.setString(2, connection)
                    it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
                }
            }
        }
        // Once the reader's catalog is in, Home's newest series and those being read come from it (#77): Kavita is asked
        // only who the reader is and what they may see, and the snapshot keeps itself fresh in the background.
        val snapshot = trimmed.isEmpty() && withContext(Dispatchers.IO) { catalog.ready(grant.id) }
        val (upstream, authors, ageOf) = try { withUpstream(grant) { key, libraries, account ->
            var known: Map<String, String?>? = null
            val rows = when {
                libraries.isEmpty() -> emptyList()
                snapshot -> withContext(Dispatchers.IO) {
                    val recent = catalog.newestSeries(libraries.keys, account.ageLimit, 48)
                    val missing = inProgress.filter { id -> recent.none { it.first.id == id } }
                    val reading = catalog.newestSeries(libraries.keys, account.ageLimit, missing.size, only = missing)
                        .sortedBy { missing.indexOf(it.first.id) }
                    (reading + recent).filter { it.first.libraryId in libraries }.also { all -> known = all.associate { it.first.id to it.second } }.map { it.first }
                }
                trimmed.isEmpty() -> {
                    val link = ReaderLink(key)
                    val recent = provider.series(link, PageRequest(1, 48)).rows.map { it.upstream() }.filter { it.libraryId in libraries }
                    val missing = inProgress.filter { id -> recent.none { it.id == id } }.mapNotNull { id ->
                        try { provider.seriesDetail(link, id.toString()).upstream() } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
                    }.filter { it.libraryId in libraries }
                    missing + recent
                }
                else -> provider.search(ReaderLink(key), trimmed).map { it.upstream() }.filter { it.libraryId in libraries }.take(48)
            }
            Triple(Triple(libraries, rows, account.canDownload), known ?: writersOf(key, rows.map { it.id }), account.ageLimit)
        } } catch (e: LibraryFailure) {
            // The library can't be reached: Home shows what the reader can still read here.
            if (e.reason !in OfflineCopies.DOWN || trimmed.isNotEmpty()) throw e
            return offlineHome(grant, device)
        }
        // Books being read in Kavita's own reader count as being read here too, latest first.
        val elsewhere = if (trimmed.isNotEmpty()) emptyList() else withContext(Dispatchers.IO) {
            if (!catalog.ready(grant.id)) return@withContext emptyList()
            catalog.kavitaProgress(grant.id).entries
                .filter { (_, p) -> p.pages > 0 && p.pagesRead < p.pages }
                .sortedByDescending { it.value.lastReadAt.orEmpty() }
                .mapNotNull { (id, p) -> catalog.book(id)?.takeIf { catalog.allows(it, upstream.first.keys, ageOf) }?.let { it to p.pagesRead * 100 / p.pages } }
        }
        // The day's household edition, made and kept on its own connection before Home's transaction opens: the first
        // Home of the day saves it, and SQLite allows one writer. Without one, Home leaves out the themed rows.
        val edition = if (trimmed.isNotEmpty()) null else withContext(Dispatchers.IO) {
            if (!catalog.ready(grant.id)) null
            else try { homeEditions.forDay(readerDay(utcOffset)) } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                // A Kavita series of several books stands for each of its books, in series order, once the catalog knows them.
                val ready = catalog.ready(grant.id)
                val (listedById, listedBySeries) = if (ready) catalog.snapshotIndex() else emptyMap<String, CatalogBook>() to emptyMap()
                val paired = upstream.second.flatMap { row ->
                    val first = seriesId(db, row.id)
                    val all = listedBySeries[ids.qualify(connection, row.id)].orEmpty().asSequence()
                        .filter { catalog.allows(it, upstream.first.keys, ageOf) }.take(60).map { it.id }.toList()
                    (if (all.size > 1) all else listOf(first)).map { it to row }
                }.distinctBy { it.first }
                val summaries = loadEditionSummaries(db, grant.id, paired.map { it.first })
                val books = paired.map { (sid, row) ->
                    // Each book under its own title, not the series'.
                    val title = (listedById[sid] ?: if (ready) null else catalog.book(sid))?.title?.takeIf { it.isNotBlank() } ?: row.name
                    val book = cinemaBook(sid, title, upstream.first.getValue(row.libraryId), summaries[sid], coverPath(sid, device))
                    if (book.author == null) book.copy(author = authors[row.id]) else book
                }
                // Books read here and books read in Kavita's own reader, latest first by when each was last read.
                val kavitaRead = if (trimmed.isNotEmpty() || !catalog.ready(grant.id)) emptyMap()
                    else runCatching { catalog.kavitaProgress(grant.id) }.getOrDefault(emptyMap())
                // Where a book was read last in Kavita's own reader, Home shows that place, as opening the book does.
                fun newerInKavita(book: DisplayCinemaBook): DisplayCinemaBook {
                    val s = summaries[book.id] ?: return book
                    val p = kavitaRead[book.id]?.takeIf { it.pages > 0 && kavitaTime(it.lastReadAt) > (s.savedAt ?: 0L) } ?: return book
                    val place = kavitaPlace(sectionHrefs(db, s.editionId), p) ?: return book
                    val at = readingPosition(db, s.editionId, place.href, 0)
                    return book.copy(sectionHref = place.href, chapter = at.chapter, chapters = at.chapters, minutesLeft = at.minutesLeft,
                        minutes = at.minutes, wordsLeft = at.wordsLeft, words = at.words, progressPercent = at.percent.coerceIn(1, 99))
                }
                val started = books.filter { summaries[it.id]?.hasCheckpoint == true && it.progressPercent < 100 }
                    .map { newerInKavita(it) to maxOf(summaries[it.id]?.savedAt ?: 0L, kavitaTime(kavitaRead[it.id]?.lastReadAt)) }
                val kavitaOnly = elsewhere.filter { (b, _) -> started.none { it.first.id == b.id } }.map { (b, percent) ->
                    val summary = summaries[b.id]
                    var book = cinemaBook(b.id, b.title, upstream.first[b.libraryId].orEmpty(), summary, coverPath(b.id, device))
                        .copy(author = b.author, progressPercent = percent.coerceIn(1, 99))
                    // With a prepared copy, Kavita's page names the chapter and the time left.
                    summary?.let { s ->
                        kavitaPlace(sectionHrefs(db, s.editionId), kavitaRead[b.id])?.let { place ->
                            val at = readingPosition(db, s.editionId, place.href, 0)
                            book = book.copy(sectionHref = place.href, chapter = at.chapter, chapters = at.chapters,
                                minutesLeft = at.minutesLeft, minutes = at.minutes, wordsLeft = at.wordsLeft, words = at.words, progressPercent = at.percent.coerceIn(1, 99))
                        }
                    }
                    book to kavitaTime(kavitaRead[b.id]?.lastReadAt)
                }
                // Positions saved before times were kept sort after dated ones, in their saved order.
                // Books the reader finished or hid from Home stay off it.
                val leaveOff = ReaderAccountStore.marked(db, grant.id, "finished").toSet() + ReaderAccountStore.marked(db, grant.id, "hidden")
                // Home's curated rows (#99): plain rules over the reader's own library and history.
                val curated = if (trimmed.isNotEmpty() || !ready) emptyList() else {
                    val finished = ReaderAccountStore.marked(db, grant.id, "finished").toSet() +
                        kavitaRead.filter { (_, p) -> p.pages > 0 && p.pagesRead >= p.pages }.keys
                    val touched = (started + kavitaOnly).associate { it.first.id to it.second }
                    val day = readerDay(utcOffset)
                    // The household edition's themed rows, narrowed below to the books this reader may open.
                    val themes = edition?.rows.orEmpty().map { HomeShelves.Theme(it.theme, it.title, it.why, it.accent, it.books, it.lead, it.pinned) }
                    // The book finished last: from the reader's own finishes, else Kavita's last reading of a finished book.
                    val lastFinished = ReaderAccountStore.finishes(db, grant.id).lastOrNull { it.first in finished }?.first
                        ?: finished.filter { kavitaTime(kavitaRead[it]?.lastReadAt) > 0 }.maxByOrNull { kavitaTime(kavitaRead[it]?.lastReadAt) }
                    val missingNotes = !ReaderAccountStore.hidesMissing(db, grant.id)
                    val history = HomeShelves.History(finished, touched.keys, touched,
                        ReaderAccountStore.marked(db, grant.id, "hidden").toSet() + ReaderAccountStore.marked(db, grant.id, "next"), lastFinished)
                    val now = clock.instant().epochSecond
                    // The rows are worked out again only when something they depend on changed (#77): a reader coming back to
                    // Home with the same library, history, day and hour gets the rows it was shown, without a pass over every book.
                    val inputs = CuratedInputs(Catalog.version.get(), upstream.first.keys, ageOf, day, now / 3600, wpm, history, themes, missingNotes)
                    curatedRows[grant.id]?.takeIf { it.first == inputs }?.second ?: run {
                        val (byId, books) = homeBooks(upstream.first.keys, ageOf)
                        HomeShelves.curate(grant.id, day, now, wpm ?: HomeShelves.DEFAULT_WPM, books, history, themes, missingNotes = missingNotes)
                            .map { row -> row to row.books.mapNotNull(byId::get) }
                            .also { curatedRows[grant.id] = inputs to it }
                    }
                }
                // Books back on the shelf leave Continue reading for their own row.
                val shelved = curated.firstOrNull { it.first.id == "shelf" }?.first?.books.orEmpty().toSet()
                // Books another reader lent this one (#100), soonest due first. Started, they're in Continue reading too.
                val lent = if (trimmed.isNotEmpty()) emptyList() else borrowedBooks(db, grant.id)
                val lentSummaries = loadEditionSummaries(db, grant.id, lent.map { it.first })
                val borrowed = lent.mapNotNull { (id, loan) ->
                    val b = catalog.book(id) ?: return@mapNotNull null
                    cinemaBook(id, b.title, "Borrowed", lentSummaries[id], coverPath(id, device)).copy(author = b.author, loan = loan)
                }
                val borrowedStarted = borrowed.filter { lentSummaries[it.id]?.hasCheckpoint == true && it.progressPercent < 100 }
                    .map { it to (lentSummaries[it.id]?.savedAt ?: 0L) }
                val reading = (started + kavitaOnly + borrowedStarted).sortedWith(compareByDescending<Pair<DisplayCinemaBook, Long>> { it.second }
                    .thenByDescending { summaries[it.first.id]?.recency ?: 0L }).map { it.first }.filter { it.id !in leaveOff && it.id !in shelved }
                // Up next: the books the reader queued, newest first, that they haven't started.
                val upNext = ReaderAccountStore.marked(db, grant.id, "next").filter { id -> reading.none { it.id == id } }.take(12).mapNotNull { id ->
                    books.firstOrNull { it.id == id } ?: catalog.book(id)?.let { b ->
                        cinemaBook(b.id, b.title, upstream.first[b.libraryId].orEmpty(), summaries[b.id], coverPath(b.id, device)).copy(author = b.author)
                    }
                }
                val hidden = if (trimmed.isEmpty()) ReaderAccountStore.marked(db, grant.id, "hidden").toSet() else emptySet()
                // With nothing in progress, the hero is the next book the reader queued, then the newest; the rails below
                // never repeat it.
                val featured = reading.firstOrNull() ?: upNext.firstOrNull() ?: books.firstOrNull { it.id !in hidden && it.id !in leaveOff }
                val catchUp = featured?.takeIf { it.editionId != null }?.let { catchUpFor(loadBookDetail(db, grant.id, it, upstream.third)) }.orEmpty()
                val shelfSummaries = loadEditionSummaries(db, grant.id, curated.flatMap { it.first.books }.filter { it !in summaries })
                val borrowedShelf = borrowed.takeIf { it.isNotEmpty() }?.let { list ->
                    val lenders = list.mapNotNull { it.loan?.lender }.distinct()
                    val why = if (list.size == 1) "From ${lenders.single()} until ${loanDay(list.single().loan!!.dueAt)}"
                        else if (lenders.size == 1) "From ${lenders.single()}, each for 21 days" else "Lent to you by readers here, each for 21 days"
                    DisplayCinemaShelf("borrowed", "Borrowed", why, books = list)
                }
                val shelves = listOfNotNull(borrowedShelf) + curated.map { (row, picked) ->
                    DisplayCinemaShelf(row.id, row.title, row.why, row.theme, row.accent, row.lead, picked.map { b ->
                        (started + kavitaOnly).firstOrNull { it.first.id == b.id }?.first
                            ?: cinemaBook(b.id, b.title, upstream.first[b.libraryId].orEmpty(), summaries[b.id] ?: shelfSummaries[b.id], coverPath(b.id, device)).copy(author = b.author)
                    }.map { b -> row.notes[b.id]?.let { b.copy(note = it) } ?: b })
                }
                val presentation = device?.let { d ->
                    readDisplayPresentation(db, grant.id, d.id)?.let { acknowledgeDisplayPresentation(db, d.id, grant.id, it.revision) }
                }
                DisplayCinemaHome(
                    deviceName = device?.name,
                    readerName = grant.name,
                    canRead = upstream.third,
                    noLibrary = upstream.first.isEmpty(),
                    featured = featured,
                    books = books.filter { it.id !in hidden },
                    notes = loadDisplayNotes(db, grant.id),
                    presentation = presentation,
                    reading = reading.filter { it.id != featured?.id },
                    upNext = upNext.filter { it.id != featured?.id },
                    shelves = shelves,
                    catchUp = catchUp + listOfNotNull(CardReviews.dueCount(db, grant.id, clock.instant().epochSecond)
                        .takeIf { it > 0 }?.let { DisplayCatchUp("cards", if (it == 1) "1 card due" else "$it cards due", "Review flashcards") }),
                    passage = featured?.let { summaries[it.id] }?.takeIf { it.hasCheckpoint && it.sectionHref == featured.sectionHref }?.let { s ->
                        passageAt(db, s.editionId, s.sectionHref!!, s.offset)?.let { DisplayPassage(it, s.position?.chapter) }
                    },
                )
            }
        }
    }

    /** What Home's curated rows were worked out from, so the same reader with the same inputs gets them again. */
    private data class CuratedInputs(
        val catalog: Long, val libraries: Set<String>, val age: AgeLimit?, val day: java.time.LocalDate, val hour: Long, val wpm: Int?,
        val history: HomeShelves.History, val themes: List<HomeShelves.Theme>, val missingNotes: Boolean,
    )

    /** Each reader's last curated rows and what they came from. */
    private val curatedRows = java.util.concurrent.ConcurrentHashMap<String, Pair<CuratedInputs, List<Pair<HomeShelves.Row, List<CatalogBook>>>>>()

    /** Every book readers with these libraries and age limit may see, and the same as Home's rules read them, kept per catalog version. */
    private val homeBookSets = java.util.concurrent.ConcurrentHashMap<Pair<Set<String>, AgeLimit?>, Triple<Long, Map<String, CatalogBook>, List<HomeShelves.Book>>>()

    private fun homeBooks(libraries: Set<String>, age: AgeLimit?): Pair<Map<String, CatalogBook>, List<HomeShelves.Book>> {
        val version = Catalog.version.get()
        homeBookSets[libraries to age]?.takeIf { it.first == version }?.let { return it.second to it.third }
        // A work with copies in several libraries the reader sees counts once, as the first library's (#187).
        val order = (listOf(connection) + members.map { it.connection }).withIndex().associate { it.value to it.index }
        val all = catalog.everyBook().filter { catalog.allows(it, libraries, age) }
            .sortedBy { order[it.connection] ?: Int.MAX_VALUE }.distinctBy { it.id }
        val books = all.map { HomeShelves.Book(it.id, it.upstreamSeries, it.seriesBooks, it.position, it.wordCount, it.writers.map { w -> w.id }, it.genres + it.tags, it.title, it.number) }
        if (homeBookSets.size > 32) homeBookSets.clear()
        val byId = all.associateBy { it.id }
        homeBookSets[libraries to age] = Triple(version, byId, books)
        return byId to books
    }

    /**
     * The first writer of each series, from Kavita's series metadata. Kept for six hours, since a list
     * page would otherwise ask Kavita once per book. A lookup that fails leaves the author out and is
     * tried again next time. Callers pass only series the reader's libraries contain.
     */
    private suspend fun writersOf(key: String, ids: List<String>): Map<String, String?> = coroutineScope {
        val now = clock.millis()
        val gate = Semaphore(6)
        ids.distinct().map { id ->
            async {
                val cached = writers[id]?.takeIf { now - it.first < 6 * 60 * 60 * 1000L }
                id to (cached?.second ?: if (cached != null) null else gate.withPermit {
                    try {
                        provider.seriesMetadata(ReaderLink(key), id.toString()).writers.firstNotNullOfOrNull { it.trim().ifBlank { null } }
                            .also { writers[id] = now to it }
                    } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
                })
            }
        }.awaitAll().toMap()
    }

    private fun aboutOf(book: CatalogBook) = DisplayBookAbout(
        summary = book.summary, genres = book.genres.take(4), year = book.year, writers = book.writers.map { it.name }.take(4),
        language = book.language, isbn = book.isbn, pages = book.pages.takeIf { it > 0 }, words = book.wordCount.takeIf { it > 0 },
    )

    private fun aboutOf(meta: SeriesMetadata): DisplayBookAbout? {
        val summary = meta.summary?.let { Catalog.plainText(it) }?.take(1200)?.ifBlank { null }
        val genres = meta.genres.mapNotNull { Catalog.genreName(it) }.distinctBy { it.lowercase() }.take(4)
        val writers = meta.writers.mapNotNull { it.trim().ifBlank { null } }.take(4)
        val year = meta.releaseYear?.takeIf { it in 1..9999 }
        return DisplayBookAbout(summary, genres, year, writers).takeIf { summary != null || genres.isNotEmpty() || year != null || writers.isNotEmpty() }
    }

    private fun coverPath(id: String, device: DisplayDevice?) = if (device != null) "display/covers/$id" else "books/$id/cover"

    suspend fun displayCover(token: String?, id: String): Cover {
        val (_, grant) = displayGrant(token)
        return withBook(grant, id) { source, row, _, _ -> coverOf(source, row) }.also { showOnWall(id, it) }
    }

    /** The reader a paired display acts for. */
    suspend fun displayReader(token: String?): ReaderProfile {
        val (_, grant) = displayGrant(token)
        return ReaderProfile(grant.id, grant.name, "reader")
    }

    /** A book's title as the reader behind a paired display may see it. */
    suspend fun displayBookTitle(token: String?, id: String): String {
        val (_, grant) = displayGrant(token)
        return withBook(grant, id) { _, row, _, _ -> row.name }
    }

    suspend fun displayBookDetail(token: String?, id: String): DisplayBookDetail {
        val (device, grant) = displayGrant(token)
        return bookDetail(grant, id, device)
    }

    /**
     * The issue after book [id] in its series, for "Next issue" at the end of a comic (#125): the next in the
     * library's own series order, or, when the library keeps the book on its own, the next by the series and number
     * its ComicInfo.xml gives. Null when there is none the reader may open.
     */
    suspend fun nextIssue(token: String?, id: String, display: Boolean = false): NextIssue {
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        val facts = catalogFacts(grant, id)
        val hide = withContext(Dispatchers.IO) { store.dataSource.connection.use { ReaderAccountStore.hidesMissing(it, grant.id) } }
        if (facts != null && facts.second.size > 1) {
            val books = inSeriesOrder(facts.second) { it.number }
            val at = books.indexOfFirst { it.id == id }
            val next = books.getOrNull(at + 1)?.takeIf { at >= 0 }
            // Missing issues between this one and the next are skipped, and the end of the issue says so (#136).
            val skipped = if (hide || next == null) emptyList()
                else SeriesVolumes.skipped(books[at].number, next.number, SeriesVolumes.missing(books.map { it.number }))
            return NextIssue(next, skipped)
        }
        // ComicInfo, from the copy WordPerch prepared: Kavita had no series with this book in it.
        val digest = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: return@use null
                db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
                    it.setString(1, edition)
                    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
                }
            }
        }?.takeIf { it.matches(Regex("[a-f0-9]{64}")) } ?: return NextIssue(null)
        val path = staging.resolve("originals").resolve("$digest.epub")
        if (!Files.isRegularFile(path, NOFOLLOW_LINKS)) return NextIssue(null)
        val layout = try { layoutOf(digest, path) } catch (_: ReaderFailure) { return NextIssue(null) }
        val series = layout.series?.takeIf { layout.comic } ?: return NextIssue(null)
        val number = issueNumber(layout.number) ?: return NextIssue(null)
        val view = readerView(grant)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val states = readingStates(db, grant.id)
                val (rows, _) = catalog.books(view.libraries.keys, view.age, BookQuery(text = series, except = listOf(id), sort = "series", limit = 500))
                val numbered = rows.mapNotNull { book -> comicIssueNumber(book, series)?.let { book to it } }
                val next = numbered.filter { it.second > number }.minWithOrNull(compareBy({ it.second }, { it.first.position }))
                val skipped = if (hide || next == null) emptyList()
                    else SeriesVolumes.skipped(number, next.second, SeriesVolumes.missing(numbered.map { it.second } + number))
                NextIssue(next?.first?.let { shelfBook(it, view.libraries, states[it.id]) }, skipped)
            }
        }
    }

    /** The reader's highlights and notes in one book, in reading order. */
    suspend fun bookNotes(token: String?, id: String, display: Boolean = false): ReaderNotes {
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderNotes(ReaderNoteStore.forBook(db, grant.id, id), wordperch.server.assistant.ReadingUi.forms)
            }
        }
    }

    /** Keeps a highlight, with the reader's words if they wrote any, on their copy of the book. */
    /** How long a section of an edition is, in UTF-16 units, or null when the edition has no such section. */
    private fun sectionLength(db: java.sql.Connection, edition: String, href: String): Int? =
        db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, href); it.executeQuery().use { r -> if (r.next()) r.getString(1).orEmpty().length else null }
        }

    suspend fun addNote(token: String?, id: String, input: ReaderNoteInput, display: Boolean = false,
                        expectedReader: String? = null): ReaderNote {
        ReaderNoteStore.validate(input)
        val grant = if (display) displayGrant(token).second else grant(token)
        if (expectedReader != null && expectedReader != grant.id) throw ReaderFailure("checkpoint_reader_changed")
        withBook(grant, id) { _, _, _, _ -> }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                // A note sits on a passage of this book's own text.
                val known = sectionLength(db, edition, input.href)
                if (known == null || input.end > known) throw ReaderFailure("invalid_note")
                // The chapter is the server's to say, so a note reads the same whichever app made it.
                val chapter = readingPosition(db, edition, input.href, input.start).chapter
                ReaderNoteStore.insert(db, grant.id, id, edition, input.copy(chapter = chapter ?: input.chapter), clock.instant().epochSecond)
            }
        }
    }

    /**
     * The edition of a book [principal] reads: the one with their latest saved place, since a book can have an
     * edition in each library (#188), else the newest prepared one.
     */
    private fun newestEdition(db: java.sql.Connection, book: String, principal: String? = null): String? {
        if (principal != null) db.prepareStatement("""
            SELECT c.edition_id FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
            WHERE c.principal_id=? AND e.series_id=? ORDER BY c.saved_at DESC LIMIT 1
        """).use { st ->
            st.setString(1, principal); st.setString(2, book)
            st.executeQuery().use { r -> if (r.next()) return r.getString(1) }
        }
        return db.prepareStatement("SELECT id FROM reading_edition WHERE series_id=? ORDER BY rowid DESC LIMIT 1").use {
            it.setString(1, book); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
    }

    /** Notes on [id] whose passage the book's new file no longer has, each with the closest spot found. */
    suspend fun noteReviews(token: String?, id: String): NoteReviews {
        val grant = grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val edition = newestEdition(db, id, grant.id) ?: return@use NoteReviews(emptyList())
                NoteReviews(NoteCarryOver.reviews(db, grant.id, id, edition))
            }
        }
    }

    suspend fun placeNote(token: String?, note: String, place: NotePlace): ReaderNote {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val edition = newestEdition(db, NoteCarryOver.bookOf(db, note), grant.id) ?: throw ReaderFailure("note_not_found")
                NoteCarryOver.place(db, grant.id, note, edition, place, clock.instant().epochSecond)
            }
        }
    }

    suspend fun leaveNote(token: String?, note: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                NoteCarryOver.leave(db, grant.id, note)
            }
        }
    }

    /** A TV keeps a note it heard for the reader to finish on their phone; it shows in their Inbox there. */
    suspend fun addNoteDraft(token: String?, id: String, input: ReaderNoteInput): NoteDraft {
        ReaderNoteStore.validate(input)
        if (input.id == null) throw ReaderFailure("invalid_note")
        val (device, grant) = displayGrant(token)
        withBook(grant, id) { _, _, _, _ -> }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val known = sectionLength(db, edition, input.href)
                if (known == null || input.end > known) throw ReaderFailure("invalid_note")
                val chapter = readingPosition(db, edition, input.href, input.start).chapter
                ReaderNoteStore.saveDraft(db, grant.id, id, edition, input.copy(chapter = chapter ?: input.chapter), device.name, clock.instant().epochSecond)
            }
        }
    }

    suspend fun noteDrafts(token: String?): NoteDrafts {
        val grant = grant(token)
        val view = readerView(grant)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val drafts = ReaderNoteStore.drafts(db, grant.id)
                val seen = catalog.visibleBooks(view.libraries.keys, view.age, drafts.map { it.bookId })
                NoteDrafts(drafts.filter { it.bookId in seen })
            }
        }
    }

    suspend fun discardNoteDraft(token: String?, draft: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderNoteStore.discardDraft(db, grant.id, draft)
            }
        }
    }

    suspend fun changeNote(token: String?, note: String, change: ReaderNoteChange, expectedReader: String? = null): ReaderNote {
        val grant = grant(token)
        if (expectedReader != null && expectedReader != grant.id) throw ReaderFailure("checkpoint_reader_changed")
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderNoteStore.change(db, grant.id, note, change.body, clock.instant().epochSecond, change.expectedRevision)
            }
        }
    }

    /** Every revision of a note, newest first. */
    suspend fun noteRevisions(token: String?, note: String): NoteRevisions {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                NoteRevisions(NoteSuggestionStore.revisions(db, grant.id, note))
            }
        }
    }

    suspend fun restoreNote(token: String?, note: String, request: NoteRestore): ReaderNote {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                NoteSuggestionStore.restore(db, grant.id, note, request, clock.instant().epochSecond)
            }
        }
    }

    /** What WordPerch suggests for the reader's notebook, in the books they can still open; [book] narrows it to one. */
    suspend fun noteSuggestions(token: String?, book: String?): NoteSuggestions {
        val grant = grant(token)
        val view = readerView(grant)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val mine = ReaderNoteStore.placed(db, grant.id).map { it.first.bookId }.distinct()
                val seen = catalog.visibleBooks(view.libraries.keys, view.age, mine)
                val books = if (book != null) seen.filter { it == book }.toSet() else seen.toSet()
                // Suggestions only in visible books; a full pass (every book visible) also retires ones whose notes changed.
                NoteSuggestions(NoteSuggestionStore.suggestions(db, grant.id, if (book == null && books.size == mine.size) null else books, clock.instant().epochSecond)
                    .filter { it.bookId in books })
            }
        }
    }

    suspend fun acceptNoteSuggestions(token: String?, request: AcceptSuggestions): SuggestionsAccepted {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                NoteSuggestionStore.accept(db, grant.id, request.ids, request.operation, clock.instant().epochSecond)
            }
        }
    }

    suspend fun skipNoteSuggestion(token: String?, id: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                NoteSuggestionStore.skip(db, grant.id, id, clock.instant().epochSecond)
            }
        }
    }

    suspend fun deleteNote(token: String?, note: String, expectedReader: String? = null) {
        val grant = grant(token)
        if (expectedReader != null && expectedReader != grant.id) throw ReaderFailure("checkpoint_reader_changed")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderNoteStore.delete(db, grant.id, note)
            }
        }
    }

    private val voiceBookmarks = VoiceBookmarks(sharedBoot)

    private suspend fun <T> withVoiceBook(token: String?, book: String, action: (Connection, Grant, Long) -> T): T {
        val grant = grant(token)
        withBook(grant, book) { _, _, _, account ->
            if (!account.canDownload) throw ReaderFailure("book_not_found")
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                action(db, grant, clock.instant().epochSecond)
            }
        }
    }

    suspend fun prepareVoiceBookmark(token: String?, book: String, start: VoiceBookmarkStart) =
        withVoiceBook(token, book) { db, grant, now ->
            if (start.readerId != grant.id) throw ReaderFailure("checkpoint_reader_changed")
            voiceBookmarks.prepare(db, grant.id, grant.session, book, now)
        }

    suspend fun voiceBookmarkResult(token: String?, book: String, turn: VoiceBookmarkGrant, commit: Boolean) =
        withVoiceBook(token, book) { db, grant, now ->
            voiceBookmarks.result(db, grant.id, grant.session, book, turn.operationId, now, commit)
        }

    /** An explicit reader tap can undo only this session's completed action.
     * Verify the original receipt and remove its exact bookmark in one transaction.
     * Deletion also invalidates the grant, so a late commit cannot recreate it. */
    suspend fun undoVoiceBookmark(token: String?, book: String, turn: VoiceBookmarkGrant) {
        withVoiceBook(token, book) { db, grant, now ->
            val saved = voiceBookmarks.result(db, grant.id, grant.session, book, turn.operationId, now, commit = false)
            ReaderBookmarkStore.delete(db, grant.id, saved.id)
        }
    }

    suspend fun cancelVoiceBookmark(token: String?, book: String, turn: VoiceBookmarkGrant) {
        // Cancellation does not depend on a healthy upstream.
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db -> voiceBookmarks.cancel(db, grant.id, grant.session, book, turn.operationId) }
        }
    }

    /** The reader's bookmarks in one book, in reading order; a TV reads them for the reader it acts for. */
    suspend fun bookmarks(token: String?, id: String, display: Boolean = false): ReaderBookmarks {
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderBookmarks(ReaderBookmarkStore.forBook(db, grant.id, id))
            }
        }
    }

    /** Marks a place in the reader's copy of a book; marking it again returns the same bookmark. */
    suspend fun addBookmark(token: String?, id: String, input: ReaderBookmarkInput, display: Boolean = false): ReaderBookmark {
        ReaderBookmarkStore.validate(input)
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                // A bookmark marks a place in this book's own text, never a section it doesn't have. A scanned PDF's
                // page has no text: its bookmark is the page and how far down it, in ten-thousandths (#124).
                val known = sectionLength(db, edition, input.href)
                val limit = if (known == 0 && scanPage.matches(input.href)) SCAN_PAGE_DEPTH else known
                if (limit == null || input.offset > limit) throw ReaderFailure("invalid_bookmark")
                val chapter = readingPosition(db, edition, input.href, input.offset).chapter
                ReaderBookmarkStore.insert(db, grant.id, id, edition, input, chapter, clock.instant().epochSecond)
            }
        }
    }

    suspend fun deleteBookmark(token: String?, bookmark: String, display: Boolean = false) {
        val grant = if (display) displayGrant(token).second else grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderBookmarkStore.delete(db, grant.id, bookmark)
            }
        }
    }

    /** A book's detail, chapters and reading position for a signed-in reader. */
    suspend fun readerBookDetail(token: String?, id: String): DisplayBookDetail = bookDetail(grant(token), id, null)

    private suspend fun bookDetail(grant: Grant, id: String, device: DisplayDevice?): DisplayBookDetail {
        val facts = catalogFacts(grant, id)
        val (book, about) = withBook(grant, id) { source, row, label, account ->
            // The catalog has what Kavita read from this book's own file; a series' metadata describes the whole series,
            // so it is asked for only for a book the catalog hasn't read yet. Either is a nicety: the book shows without.
            val meta = if (facts != null) null else try { source.provider.seriesMetadata(source.link, row.id) } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
            Triple(row.name, label, account.canDownload) to (facts?.first?.let(::aboutOf) ?: meta?.let(::aboutOf))
        }
        val (title, libraryLabel, canRead) = book
        // Chapters, lengths and the book's own author come from the prepared copy, so a book nobody has
        // opened yet is prepared now rather than showing an empty chapter list. A failure leaves it as it was.
        val prepared = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id] != null }
        }
        if (!prepared && canRead) {
            try { prepareForGrant(grant, id) } catch (e: CancellationException) { throw e } catch (_: Exception) {}
        }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val summary = loadEditionSummaries(db, grant.id, listOf(id))[id]
                var cinema = cinemaBook(id, title, libraryLabel, summary, coverPath(id, device))
                // Kavita's writer list is the book's own; the EPUB's creator is the fallback.
                about?.writers?.firstOrNull()?.let { cinema = cinema.copy(author = it) }
                // A book read only in Kavita's own reader shows that place, as Home does, so its page offers "Resume".
                // So does one read more recently there than here.
                kavitaProgressFor(grant.id, id)?.takeIf { it.pages > 0 && it.pagesRead > 0 }
                    ?.takeIf { summary?.hasCheckpoint != true || kavitaTime(it.lastReadAt) > (summary.savedAt ?: 0L) }?.let { p ->
                    cinema = cinema.copy(progressPercent = (p.pagesRead * 100 / p.pages).coerceIn(1, 100))
                    summary?.let { s ->
                        kavitaPlace(sectionHrefs(db, s.editionId), p)?.let { place ->
                            val at = readingPosition(db, s.editionId, place.href, 0)
                            cinema = cinema.copy(sectionHref = place.href, chapter = at.chapter, chapters = at.chapters,
                                minutesLeft = at.minutesLeft, minutes = at.minutes, wordsLeft = at.wordsLeft, words = at.words, progressPercent = at.percent.coerceIn(1, 100))
                        }
                    }
                }
                val series = facts?.takeIf { it.second.size > 1 }?.let { (b, books) -> DisplayBookSeries(b.upstreamSeries, b.seriesName ?: b.title, b.number, books) }
                // A borrowed book says whose it is and until when (#100).
                Loans.open(db, grant.id, id, clock.instant().epochSecond)?.let { l ->
                    cinema = cinema.copy(loan = BorrowedLoan(l.id, Loans.readerName(db, l.lender), l.dueAt, !l.renewed))
                }
                loadBookDetail(db, grant.id, cinema, canRead).copy(about = about, series = series)
            }
        }
    }

    suspend fun openDisplayBook(token: String?, id: String): DisplayBookOpen {
        val (_, grant) = displayGrant(token)
        val copy = prepareForGrant(grant, id)
        val live = kavitaLive(grant, id)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val sections = ArrayList<DisplaySectionInfo>()
                var idx = 0
                db.prepareStatement("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid").use { stmt ->
                    stmt.setString(1, copy.editionId)
                    stmt.executeQuery().use { rows ->
                        while (rows.next()) {
                            sections.add(DisplaySectionInfo(rows.getString(1), idx++, rows.getInt(2)))
                        }
                    }
                }
                val checkpoint = openingPlace(db, grant.id, copy.editionId, live)?.let { it.href to it.offset }
                val firstNonEmpty = sections.firstOrNull { it.length > 0 } ?: sections.firstOrNull()
                    ?: throw ReaderFailure("book_not_found")
                val targetHref = checkpoint?.first?.takeIf { h -> sections.any { it.href == h } } ?: firstNonEmpty.href
                val targetOffset = if (checkpoint?.first == targetHref) checkpoint.second else 0
                val content = db.prepareStatement("SELECT text, sha256 FROM reading_resource WHERE edition_id=? AND href=?").use { stmt ->
                    stmt.setString(1, copy.editionId)
                    stmt.setString(2, targetHref)
                    stmt.executeQuery().use { rows ->
                        if (!rows.next()) throw ReaderFailure("book_not_found")
                        rows.getString(1) to rows.getString(2)
                    }
                }
                val author = db.prepareStatement("SELECT fields FROM edition_metadata WHERE edition_id=?").use { stmt ->
                    stmt.setString(1, copy.editionId)
                    stmt.executeQuery().use { rows ->
                        if (!rows.next()) null else runCatching {
                            Json.parseToJsonElement(rows.getString(1)).let { el ->
                                (el as? kotlinx.serialization.json.JsonObject)?.get("creators")
                                    ?.let { it as? kotlinx.serialization.json.JsonArray }
                                    ?.firstOrNull()?.let { it as? kotlinx.serialization.json.JsonPrimitive }?.content
                            }
                        }.getOrNull()
                    }
                }
                DisplayBookOpen(
                    editionId = copy.editionId,
                    title = copy.title,
                    layout = copy.layout,
                    author = author,
                    href = targetHref,
                    offset = targetOffset.coerceIn(0, content.first.length),
                    sections = sections,
                    text = content.first,
                    sha256 = content.second,
                    revision = wordperch.server.reading.checkpoint(db, grant.id, copy.editionId)?.revision ?: 0,
                )
            }
        }
    }

    suspend fun displaySection(token: String?, edition: String, href: String): DisplaySectionContent {
        val (_, grant) = displayGrant(token)
        return withEdition(grant, edition) { db, _ ->
            db.prepareStatement("SELECT text, sha256 FROM reading_resource WHERE edition_id=? AND href=?").use { stmt ->
                stmt.setString(1, edition)
                stmt.setString(2, href)
                stmt.executeQuery().use { rows ->
                    if (!rows.next()) throw ReaderFailure("book_not_found")
                    DisplaySectionContent(href, rows.getString(1), rows.getString(2))
                }
            }
        }
    }

    /**
     * Saves where the TV is. With [DisplayProgressSave.expectedRevision], a place another device saved since is
     * kept, and the reply carries it so the TV can offer to go there (F-12).
     */
    suspend fun saveDisplayProgress(token: String?, edition: String, input: DisplayProgressSave): DisplaySaveReply {
        val (device, grant) = displayGrant(token)
        return withEdition(grant, edition) { db, user -> saveTvPlace(db, user, edition, input, deviceLabel(device.name)) }
    }

    /** The reader's saved place in a book, for a TV that has it open: it checks now and then for a further one. */
    suspend fun displayCheckpoint(token: String?, edition: String): wordperch.server.reading.Checkpoint? {
        val (_, grant) = displayGrant(token)
        return withEdition(grant, edition) { db, user -> wordperch.server.reading.checkpoint(db, user, edition) }
    }

    /** The TV says what it shows; it gets back what the reader's phone asked of it since. */
    suspend fun displayNow(token: String?, input: DisplayNowInput): DisplayNowReply {
        val (device, grant) = displayGrant(token)
        val book = input.bookId
        // A book the TV names must be one its reader may open. It reports every few seconds, so Kavita is
        // asked only when the book changes.
        if (book != null) {
            val known = withContext(Dispatchers.IO) { store.dataSource.connection.use { db -> DisplayRemote.bookOf(db, device.id) } }
            if (known != book) withBook(grant, book) { _, _, _, _ -> }
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db -> DisplayRemote.report(db, device.id, grant.id, input, clock.instant().epochSecond) }
        }
    }

    /** What one of the reader's TVs shows now, with the passage on screen, for the phone's remote. */
    suspend fun remoteNow(token: String?, device: String): RemoteNow {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                DisplayRemote.now(db, grant.id, device, clock.instant().epochSecond)
            }
        }
    }

    /** The phone asks the TV to pause, play on or turn a page. */
    suspend fun remoteCommand(token: String?, device: String, action: String) {
        val grant = grant(token)
        // Only a book this reader may open can be sent to their TV.
        DisplayRemote.opens(action)?.let { book -> withBook(grant, book) { _, _, _, _ -> } }
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                DisplayRemote.command(db, grant.id, device, action, clock.instant().epochSecond)
            }
        }
    }

    suspend fun startSharedPlayback(token: String?, edition: String, input: SharedStart): SharedSnapshot {
        val grant = grant(token)
        return withNamedEdition(grant, edition) { db, user, title ->
            startShared(db, edition, user, grant.session, title, input, clock.millis(), sharedBoot)
        }
    }

    suspend fun sharedPlayback(token: String?, edition: String?): SharedSnapshot? =
        withShared(token, edition) { db, _, access, now -> sharedSnapshot(db, access, now, sharedBoot) }

    suspend fun sharedPlaybackText(token: String?, edition: String?, href: String): SharedText =
        withShared(token, edition) { db, _, access, _ -> loadSharedText(db, access, href) }
            ?: throw ReaderFailure("shared_session_missing")

    suspend fun sharedPlaybackCommand(token: String?, edition: String?, command: SharedCommand): SharedReply =
        withShared(token, edition) { db, user, access, now ->
            changeShared(db, user, access, if (edition == null) "tv" else "web", command, now, sharedBoot)
        } ?: throw ReaderFailure("shared_session_missing")

    suspend fun stopSharedPlayback(token: String?, edition: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val access = webSharedAccess(db, edition, grant.session, clock.millis())
                if (access != null) {
                    val snapshot = sharedSnapshot(db, access, clock.millis(), sharedBoot)
                    if (snapshot.writer == "tv" && snapshot.playing) throw ReaderFailure("shared_writer_busy")
                }
                db.prepareStatement("DELETE FROM shared_reading WHERE owner_session=? AND edition_id=?").use {
                    it.setBytes(1, grant.session)
                    it.setString(2, edition)
                    it.executeUpdate()
                }
            }
        }
    }

    private suspend fun <T> withShared(token: String?, edition: String?, action: (Connection, String, SharedAccess, Long) -> T): T? {
        val access = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (edition == null) displaySharedAccess(db, token ?: throw ReaderFailure("sign_in_required"), clock.millis())
                else webSharedAccess(db, edition, verifier(token ?: throw ReaderFailure("sign_in_required")), clock.millis())
            }
        }
        val grant = if (edition == null) access?.let { grantForDigest(it.webSession) } else grant(token)
        if (access == null || grant == null) return null
        return withEdition(grant, access.edition) { db, user ->
            val now = clock.millis()
            val current = if (edition == null) displaySharedAccess(db, requireNotNull(token), now)
                else webSharedAccess(db, edition, grant.session, now)
            if (current == null || current.device != access.device || current.edition != access.edition ||
                !current.webSession.contentEquals(access.webSession)) return@withEdition null
            action(db, user, current, now)
        }
    }

    suspend fun exportRecovery(token: String?, edition: String): CheckpointRecoveryCode =
        withEdition(token, edition) { db, user -> exportCheckpointRecovery(db, user, edition, clock.instant().epochSecond) }

    suspend fun previewRecovery(token: String?, edition: String, code: String): CheckpointRecoveryPreview =
        withEdition(token, edition) { db, user -> previewCheckpointRecovery(db, user, edition, code, clock.instant().epochSecond) }

    suspend fun restoreRecovery(token: String?, edition: String, code: String): Checkpoint =
        withEdition(token, edition) { db, user -> restoreCheckpointRecovery(db, user, edition, code, clock.instant().epochSecond) }

    suspend fun <T> manageDisplays(token: String?, action: (Connection, String, Long) -> T): T {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                action(db, grant.id, clock.instant().epochSecond)
            }
        }
    }

    suspend fun startReading(token: String?, edition: String, input: ReadingWriterInput): ReadingWriter {
        val grant = grant(token)
        return withEdition(grant, edition) { db, user ->
            evidenceWriter.start(db, user, grant.session, edition, input, clock.millis())
        }
    }

    suspend fun acknowledgeReading(token: String?, edition: String, batch: ReadingBatch): ReadingAck {
        val grant = grant(token)
        return withEdition(grant, edition) { db, user ->
            evidenceWriter.acknowledge(db, user, grant.session, edition, batch, clock.millis())
        }
    }

    suspend fun stopReading(token: String?, edition: String, epoch: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                evidenceWriter.stop(db, grant.id, grant.session, edition, epoch)
            }
        }
    }

    /*
     * A paired TV reports what its reader read too. The TV's own session stands for the reader's, and
     * since only the TV moves its place while it reads, the writer starts from the place's revision now.
     */

    /** How far the reader has read in [edition]: what in-book search and anything spoiler-scoped may show. */
    suspend fun readingReach(token: String?, display: Boolean, edition: String): ReadingReach {
        val grant = if (display) displayGrant(token).second else grant(token)
        return withEdition(grant, edition) { db, user -> confirmedReach(db, user, edition).view() }
    }

    /** The chapters the reader completed in [edition]. */
    suspend fun completedChapters(token: String?, display: Boolean, edition: String): CompletedChapters {
        val grant = if (display) displayGrant(token).second else grant(token)
        return withEdition(grant, edition) { db, user -> wordperch.server.reading.completedChapters(db, user, edition) }
    }

    /**
     * What a personal recap can cover (#61): the reader's chapter, their latest sitting and the people named so far.
     * Read from their own history only: no model is asked and nothing is prepared.
     */
    suspend fun recapScopes(token: String?, display: Boolean, id: String): wordperch.study.RecapScopes {
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, _, _, _ -> Unit }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: return@use wordperch.study.RecapScopes()
                val reading = askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
                val done = wordperch.server.reading.completedChapters(db, grant.id, edition).chapters.map { it.href to it.at }
                wordperch.server.assistant.recapScopes(reading, done)
            }
        }
    }

    /** Records a chapter the reader read through as completed; a TV always completes as "tv". */
    suspend fun completeChapter(token: String?, display: Boolean, edition: String, input: ChapterCompleteInput): CompletedChapters {
        val grant = if (display) displayGrant(token).second else grant(token)
        val asked = if (display) input.copy(mode = "tv") else input
        return withEdition(grant, edition) { db, user ->
            wordperch.server.reading.completeChapter(db, user, edition, asked, clock.instant().epochSecond)
        }
    }

    suspend fun startDisplayReading(token: String?, edition: String, input: ReadingWriterInput): ReadingWriter {
        val (_, grant) = displayGrant(token)
        val session = verifier(requireNotNull(token))
        return withEdition(grant, edition) { db, user ->
            val revision = wordperch.server.reading.checkpoint(db, user, edition)?.revision ?: 0
            evidenceWriter.start(db, user, session, edition, input.copy(baseRevision = revision), clock.millis())
        }
    }

    suspend fun acknowledgeDisplayReading(token: String?, edition: String, batch: ReadingBatch): ReadingAck {
        val (_, grant) = displayGrant(token)
        val session = verifier(requireNotNull(token))
        return withEdition(grant, edition) { db, user -> evidenceWriter.acknowledge(db, user, session, edition, batch, clock.millis()) }
    }

    suspend fun stopDisplayReading(token: String?, edition: String, epoch: String) {
        val (_, grant) = displayGrant(token)
        val session = verifier(requireNotNull(token))
        withContext(Dispatchers.IO) { store.transaction { db -> evidenceWriter.stop(db, grant.id, session, edition, epoch) } }
    }

    private fun studySource(db: Connection, user: String, edition: String, href: String): String {
        val text = evidenceText(db, edition, href)
        val end = confirmedPrefix(db, user, edition, href).coerceAtMost(800)
        val safeEnd = if (wordperch.reader.validOffsets(text, 0, end)) end else end - 1
        if (safeEnd < 12) throw ReaderFailure("study_prompt_needs_reading")
        return text.substring(0, safeEnd)
    }

    suspend fun createStudyPrompt(token: String?, edition: String, href: String, provider: LocalReadingProvider): StudyPrompt =
        generateStudyPrompt(grant(token), edition, href, provider)

    suspend fun providerDescriptors(token: String?, registry: ProviderRegistry): List<ProviderDescriptor> {
        val grant = grant(token)
        val grants = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                registry.providers.associate { provider ->
                    provider.profile to (
                        canUseProvider(db, grant.id, provider.profile) to
                            canUseProvider(db, grant.id, provider.profile, scheduled = true)
                    )
                }
            }
        }
        return registry.providers.map { provider ->
            val (allowed, scheduled) = grants[provider.profile] ?: (false to false)
            if (allowed) {
                provider.probe().copy(granted = true, canSchedule = scheduled)
            } else {
                ProviderDescriptor(
                    provider.id, provider.kind, provider.destination, provider.model, provider.profile,
                    ready = false, tasks = emptyList(), granted = false, canSchedule = false,
                    reason = "provider_grant_required",
                )
            }
        }
    }

    suspend fun localProviderStatus(token: String?, provider: LocalReadingProvider?): LocalProviderStatus {
        val grant = grant(token)
        if (provider == null) return LocalProviderStatus(false, false)
        val (allowed, scheduled) = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                canUseProvider(db, grant.id, provider.profile) to canUseProvider(db, grant.id, provider.profile, scheduled = true)
            }
        }
        return if (allowed) provider.status().copy(canSchedule = scheduled) else LocalProviderStatus(false, false, reason = "provider_grant_required")
    }

    suspend fun manageProviderGrants(owner: String?, provider: LocalReadingProvider,
                                     update: Pair<String, LocalProviderGrantUpdate>? = null): List<LocalProviderGrant> =
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (store.ownerForSession(db, owner) == null) throw ReaderFailure("owner_required")
                requireActiveSource(db)
                if (update == null) providerGrants(db, connection, provider.profile)
                else listOf(changeProviderGrant(db, connection, update.first, provider.profile, update.second, clock.instant().epochSecond))
            }
        }

    suspend fun enqueueStudy(token: String?, edition: String, request: QueueStudyPrompt, provider: LocalReadingProvider): StudyJobStatus {
        val grant = grant(token)
        return withEdition(grant, edition) { db, user ->
            if (!canUseProvider(db, user, provider.profile)) throw ReaderFailure("provider_grant_required")
            if (request.runAt != null && !canUseProvider(db, user, provider.profile, scheduled = true))
                throw ReaderFailure("study_schedule_grant_required")
            studySource(db, user, edition, request.href)
            queueStudyJob(db, user, grant.session, edition, request, provider.profile, studyJobTime())
        }
    }

    suspend fun studyJobState(token: String?, edition: String, id: String, cancel: Boolean): StudyJobStatus =
        withEdition(token, edition) { db, user ->
            if (cancel) cancelStudyJob(db, user, edition, id, studyJobTime())
            else studyJob(db, user, edition, id, studyJobTime())
        }

    suspend fun latestStudyJob(token: String?, edition: String, href: String): StudyJobStatus? =
        withEdition(token, edition) { db, user -> latestStudyJob(db, user, edition, href, studyJobTime()) }

    suspend fun saveStudyNote(token: String?, edition: String, job: String): StudyNote =
        withEdition(token, edition) { db, user -> saveStudyNote(db, user, edition, job, studyJobTime()) }

    suspend fun listStudyNotes(token: String?, edition: String): List<StudyNote> =
        withEdition(token, edition) { db, user -> listStudyNotes(db, user, edition) }

    suspend fun readStudyNote(token: String?, edition: String, id: String): StudyNote =
        withEdition(token, edition) { db, user -> readStudyNote(db, user, edition, id) }

    suspend fun studyNoteHistory(token: String?, edition: String, id: String): List<StudyNoteRevision> =
        withEdition(token, edition) { db, user -> studyNoteHistory(db, user, edition, id) }

    suspend fun changeStudyNote(token: String?, edition: String, id: String, change: StudyNoteChange): StudyNote =
        withEdition(token, edition) { db, user -> changeStudyNote(db, user, edition, id, change, clock.instant().epochSecond) }

    /** Ask about one book, from a reader's own session. */
    suspend fun askForReader(token: String?, id: String, input: wordperch.server.assistant.AskRequest,
                             provider: List<LocalReadingProvider>, strict: Boolean = false): wordperch.server.assistant.AskAnswer =
        ask(grant(token), id, input, provider, strict)

    /** Ask about one book from a paired TV, for the reader it belongs to. */
    suspend fun askForDisplay(token: String?, id: String, input: wordperch.server.assistant.AskRequest,
                              provider: List<LocalReadingProvider>, strict: Boolean = false): wordperch.server.assistant.AskAnswer =
        ask(displayGrant(token).second, id, input, provider, strict)

    private suspend fun modelChoice(grant: Grant, book: String, task: String, provider: List<LocalReadingProvider>,
                                    requested: String? = null) = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
            Intelligence.resolve(db, grant.id, book, task, provider, requested, accounts)
        }
    }

    /** A reader's own AI accounts, by choice id, and their default model in Settings: what a conversation answers with. */
    internal fun aiAccounts(reader: String) = wordperch.server.intelligence.AiThreadStore.ReaderAccounts(
        accounts.routesFor(reader).map { it.choiceId },
        store.dataSource.connection.use { db -> Intelligence.preferences(db, reader).settings.defaultModel })

    /** The reader-account providers a reader may choose for a task (#191). Set by [LibrarySetup]. */
    @Volatile internal var accounts: AccountRoutes = AccountRoutes.NONE

    private fun requireChoice(db: Connection, grant: Grant, book: String, choice: LocalChoice?) {
        if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
        if (choice != null) Intelligence.check(db, grant.id, book, choice)
    }

    /** Save the result and settle its receipt together under a fresh library access check. */
    private class Publication<T>(val edition: String, val save: (Connection, T) -> Unit)

    // Check at the actual dispatch boundary, after waiting for admission and verifying the digest.
    // Never hold a transaction across inference. A cancelled operation cannot publish a late reply.
    /**
     * Runs one model call, as one AI task (#212): inside the task the caller started, such as an Ask or a metadata
     * job, or as a task of its own, such as a study run. Stop on that task cancels the call here, on the server.
     */
    private suspend fun <T> runLocal(
        grant: Grant, book: String, task: String, choice: LocalChoice,
        evidence: (Connection) -> Unit, operationId: String? = null,
        ticket: StudyOperations.Ticket? = null,
        publication: Publication<T>? = null,
        /** What Activity calls it: the question, the word or the person. */
        title: String? = null,
        generate: suspend (run: suspend (TaskRequest) -> TaskResult) -> T,
    ): T {
        check(ticket == null || publication == null)
        if (choice.capability.task.id != task) throw ReaderFailure("provider_grant_required")
        val operation = operationId ?: java.util.UUID.randomUUID().toString()
        if (!uuidFormat.matches(operation)) throw ReaderFailure("invalid_question")
        val kind = AiTaskProviders.kind(ticket?.request?.mode ?: task, ticket?.request?.compareTo != null)
        val background = task == "chapter_summary"
        return store.aiTasks.within(if (background) null else grant.id, operation, kind, title ?: AiTaskProviders.title(kind),
            if (background) AiTaskOrigin.BACKGROUND else AiTaskOrigin.READER, book, AiTaskProviders.of(choice)) { handle ->
            dispatchLocal(grant, book, task, choice, evidence, operation, ticket, publication, handle, generate)
        }
    }

    private suspend fun <T> dispatchLocal(
        grant: Grant, book: String, task: String, choice: LocalChoice,
        evidence: (Connection) -> Unit, operation: String,
        ticket: StudyOperations.Ticket?,
        publication: Publication<T>?,
        handle: AiTaskStore.Handle,
        generate: suspend (run: suspend (TaskRequest) -> TaskResult) -> T,
    ): T {
        var state = "failed"
        var started = false
        var committed = false
        // The receipt is written at the dispatch boundary, after the last checks: limits stop a task here (#52).
        val account = choice.account
        // The reader's per-request spend bound, reserved with the receipt (#17), or null.
        var reserved: Long? = null
        // What this request sends, recorded on the task as it leaves (#211): "6 passages sent to Anthropic".
        var outgoing: AiSent? = null
        val authorize: suspend () -> Unit = {
            withBook(grant, book) { _, row, _, access ->
                if (publication != null && !access.canDownload) throw ReaderFailure("download_denied")
                if (handle.task.book == book) handle.bookTitle(row.name)
            }
            withContext(Dispatchers.IO) {
                store.transaction { db ->
                    requireChoice(db, grant, book, choice)
                    evidence(db)
                    // The one place a request leaves: a comparison the reader pays for goes only once they confirmed
                    // its cost on this ticket (#67), whichever path reached here.
                    val compares = ticket?.request?.compareTo
                    if (compares != null && account?.paid == true && (!ticket.needsConfirmation || !ticket.confirmed))
                        throw ReaderFailure("intelligence_confirmation_required")
                    val now = clock.instant().epochSecond
                    if (account == null) Intelligence.record(db, grant.id, book, task, choice.model, now, operation, compares = compares)
                    else reserved = Intelligence.record(db, grant.id, book, task, choice.model, now, operation,
                        destination = account.id, provider = account.id, charge = account.charge, compares = compares,
                        freeTerms = account.freeTerms)
                }
                started = true
                ticket?.dispatched = true
            }
            outgoing?.let { sent ->
                handle.sent(sent)
                handle.running(AiStepKind.SENDING, "Sent ${if (sent.passages == 1) "1 passage" else "${sent.passages} passages"} to ${choice.model}", sent.passages)
            }
            handle.running(AiStepKind.WRITING, "Writing")
        }
        fun outgoing(request: TaskRequest) {
            outgoing = AiSent(passages = request.passages.size, destination = AiTaskProviders.destination(choice))
        }
        val run: suspend (TaskRequest) -> TaskResult = if (account == null) {
            { request ->
                outgoing(request)
                // Home Library answers one request at a time: a second one says what it waits for (#211).
                if (choice.provider!!.ollama.admission.availablePermits == 0) handle.queued("Waiting for the model")
                choice.provider.ollama.run(request, authorize)
            }
        } else {
            // The reader's own account (#191): its provider checks route, privacy and price before sending (#17), and
            // reports what it charged. This receipt stays open until the result is published, as for this server's models.
            val receipt = object : TaskReceipt {
                override suspend fun sending() = authorize()
                override val ceiling: Long? get() = reserved
                override fun reference(id: String) {
                    store.transaction { db -> Intelligence.reference(db, grant.id, operation, id) }
                }
                override suspend fun settle(outcome: TaskReceipt.Outcome) = withContext(NonCancellable + Dispatchers.IO) {
                    store.transaction { db ->
                        val now = clock.instant().epochSecond
                        when (outcome) {
                            is TaskReceipt.Outcome.Finished -> Intelligence.reportOpen(db, grant.id, operation, outcome.usage.reported())
                            is TaskReceipt.Outcome.Rejected -> Intelligence.report(db, grant.id, operation, "failed", now, outcome.usage.reported())
                            // Cancelled or unclear, and billed as the provider's own record says (#17).
                            is TaskReceipt.Outcome.Reconciled -> Intelligence.report(db, grant.id, operation, "failed", now, outcome.usage.reported())
                            TaskReceipt.Outcome.REFUSED -> Intelligence.refuse(db, grant.id, operation, now)
                            TaskReceipt.Outcome.UNSENT -> Intelligence.withdraw(db, grant.id, operation)
                            TaskReceipt.Outcome.UNKNOWN -> Intelligence.settle(db, grant.id, operation, "unknown", now)
                        }
                    }
                    Unit
                }
            }
            { request ->
                // A model the reader picked in the chat (#241) runs in place of the account's own.
                val asked = choice.requested?.let(request::withModel) ?: request
                outgoing(asked); account.run(grant.id, asked, receipt)
            }
        }
        try {
            val result = generate(run)
            if (publication != null) {
                withEdition(grant, publication.edition) { db, _ ->
                    requireChoice(db, grant, book, choice)
                    evidence(db)
                    publication.save(db, result)
                    if (!Intelligence.settle(db, grant.id, operation, "completed", clock.instant().epochSecond))
                        throw ReaderFailure("intelligence_conflict")
                }
                committed = true
            } else withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    requireChoice(db, grant, book, choice)
                    evidence(db)
                }
            }
            state = "completed"
            return result
        } catch (failure: ReaderFailure) {
            state = if (handle.stopped) "cancelled" else when (failure.reason) {
                "local_provider_unavailable", "provider_outcome_unknown" -> "unknown"
                "study_job_fenced", "metadata_job_fenced", "study_schedule_grant_required",
                "provider_grant_required", "curator_grant_required" -> "cancelled"
                else -> "failed"
            }
            throw failure
        } catch (e: CancellationException) {
            state = "cancelled"
            throw e
        } finally {
            if (started && !committed && ticket == null) withContext(NonCancellable + Dispatchers.IO) {
                store.transaction { db -> Intelligence.settle(db, grant.id, operation, state, clock.instant().epochSecond) }
            }
        }
    }

    private fun checkScope(db: Connection, grant: Grant, book: String, expected: AskScope, note: String? = null) {
        val edition = loadEditionSummaries(db, grant.id, listOf(book))[book]?.editionId ?: throw ReaderFailure("invalid_question")
        val now = askScope(db, grant.id, edition, book, confirmedReach(db, grant.id, edition).place())
        if (now.edition != expected.edition || now.passages != expected.passages || now.upTo != expected.upTo ||
            note != null && now.notes.find { it.id == note } != expected.notes.find { it.id == note })
            throw ReaderFailure("invalid_question")
    }

    /** Whether [choice]'s provider answers Ask in prose (#215). */
    private fun prose(choice: LocalChoice) =
        choice.account?.connections?.declaration?.tasks?.any { it.task == "ask" && it.prose } == true

    /**
     * A conversation's answer in prose (#215), as one model call within the conversation's task: its words stream onto
     * the task as they arrive. A reply that didn't follow its form, or says nothing, is no answer.
     */
    private fun proseWriter(grant: Grant, book: String, choice: LocalChoice, scope: AskScope, operation: String?):
        suspend (wordperch.server.assistant.AskBrief) -> ContractTasks.Prose = { brief ->
        runLocal(grant, book, "ask", choice, { db -> checkScope(db, grant, book, scope, null) }, operation, title = brief.question) { run ->
            val handle = wordperch.server.intelligence.AiTaskStore.current()
            try {
                ContractTasks.prose(grant.id, brief, wordperch.server.assistant.UNANSWERED, "local_provider_unavailable", run,
                    onText = { handle?.text(it) }, onReasoning = { text, summary -> handle?.reasoning(text, summary) })
            } catch (failure: ReaderFailure) {
                throw if (failure.reason == "openrouter_failed") ReaderFailure(wordperch.server.assistant.UNANSWERED) else failure
            }
        }
    }

    private fun writer(grant: Grant, book: String, task: String, choice: LocalChoice?, scope: AskScope, note: String? = null,
                       operation: String? = null, subject: String? = null):
        (suspend (AskBrief) -> AskDraft?)? = choice?.let {
        { brief ->
            runLocal(grant, book, task, it, { db -> checkScope(db, grant, book, scope, note) }, operation,
                title = subject ?: brief.question) { run ->
                val excerpts = if (note == null) brief.excerpts else brief.excerpts.take(1)
                ContractTasks.answer(grant.id, AskBrief(brief.question, brief.previous, excerpts), subject,
                    "local_provider_unavailable", run)
            }
        }
    }

    /**
     * [strict] is a conversation's Ask (#211): its answer is the model's words. The whole answer is then one task, which
     * the model call joins, so a reply with nothing usable ends it failed rather than done with the passages alone.
     */
    private suspend fun ask(grant: Grant, id: String, input: wordperch.server.assistant.AskRequest,
                            provider: List<LocalReadingProvider>, strict: Boolean = false): wordperch.server.assistant.AskAnswer {
        val question = input.question.trim()
        val previous = input.previous?.trim()?.takeIf { it.isNotEmpty() }
        if (input.noteId != null && input.noteId.length !in 1..256) throw ReaderFailure("invalid_question")
        if (question.length !in 2..300 || question.any(Char::isISOControl) ||
            (previous != null && (previous.length > 300 || previous.any(Char::isISOControl)))) throw ReaderFailure("invalid_question")
        val title = withBook(grant, id) { _, row, _, _ -> row.name }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        val scope = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                wordperch.server.assistant.askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
            }
        }
        // A question for a table, a glossary, a chart or a quiz gets that built view; it's made from the book alone.
        val parts = if (input.noteId == null) withContext(Dispatchers.Default) {
            wordperch.server.assistant.builtParts(question, scope)
        } else emptyList()
        val task = if (input.noteId != null) "explain" else "ask"
        val choice = if (parts.isEmpty()) modelChoice(grant, id, task, provider, input.choice)?.picking(grant.id, input.model) else null
        val write = writer(grant, id, task, choice, scope, input.noteId, input.operationId)
        val answer = (if (input.noteId != null) {
            wordperch.server.assistant.explainNote(scope, input.noteId, question, write)
        } else if (parts.isNotEmpty()) {
            val text = wordperch.server.assistant.answerQuestion(scope, question, previous, null)
            if (text.empty != null) wordperch.server.assistant.AskAnswer(question, upTo = scope.upTo, title = parts.first().title)
            else text
        } else if (strict && choice != null && write != null) {
            store.aiTasks.within(grant.id, input.operationId ?: java.util.UUID.randomUUID().toString(), AiTaskKind.ASK,
                question, book = id, provider = AiTaskProviders.of(choice)) {
                // In the model's own words where its provider writes prose (#215); a structured answer otherwise.
                if (prose(choice)) wordperch.server.assistant.answerInProse(scope, question, previous,
                    proseWriter(grant, id, choice, scope, input.operationId))
                else wordperch.server.assistant.answerInConversation(scope, question, previous, write)
            }
        } else wordperch.server.assistant.answerQuestion(scope, question, previous, write))
            .copy(bookTitle = title, parts = parts)
        if (choice != null) withBook(grant, id) { _, _, _, _ -> Unit }
        // Ask history keeps the question and how far the answer could read, for Your data and the AI log.
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                requireChoice(db, grant, id, choice)
                checkScope(db, grant, id, scope, input.noteId)
                ReaderAccountStore.recordAsk(db, grant.id, id, question, answer.upTo, clock.instant().epochSecond)
            }
        }
        return answer
    }

    /** The reader's scope in one book: what they've read, for Ask, X-Ray and Define. */
    // No account text in the cache key. Include the exact evidence, edition, user, model and requested lens.
    private class CachedStudy(val reader: String, val book: String, val draft: StudyDraft)
    private val studyCache = object : LinkedHashMap<String, CachedStudy>(24, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, CachedStudy>?) = size > 48
    }

    private fun clearStudyMemory(reader: String, book: String? = null): List<String> {
        val removed = studyOperations.invalidate(reader, book)
        synchronized(studyCache) {
            studyCache.values.removeIf { it.reader == reader && (book == null || book == it.book) }
        }
        return removed
    }

    private val studyOperations = StudyOperations(clock)

    private fun Grant.studySession() = studyOperations.seal(id, if (displayVerifier == null) "reader" else "display",
        Base64.getEncoder().encodeToString(requireNotNull(displayVerifier ?: sessionVerifier)))

    suspend fun prepareStudy(token: String?, display: Boolean, id: String, input: StudyRequest,
                             providers: List<LocalReadingProvider>, broker: RuntimeBroker? = null): PreparedStudy {
        if (!uuidFormat.matches(input.operationId.orEmpty()) || input.mode !in setOf("quiz", "explain", "recap") ||
            input.session != null || input.picks.isNotEmpty() || input.index != 0 || input.choice.orEmpty().length > 256)
            throw ReaderFailure("invalid_question")
        val grant = if (display) displayGrant(token).second else grant(token)
        val plan = planStudy(grant, id, input, providers, broker, quote = true)
        return studyOperations.prepare(grant.id, grant.studySession(), id, input, plan)
    }

    suspend fun studyOperation(token: String?, display: Boolean, id: String, cancel: Boolean): StudyOperation? =
        account(token, display) { _, g -> g.id to g.studySession() }.let { (reader, session) ->
            studyOperations.lookup(reader, session, id)?.status(cancel)
        }

    suspend fun saveParagraph(token: String?, display: Boolean, id: String, input: StudySave): SavedParagraph {
        if (!uuidFormat.matches(input.operationId)) staleStudy()
        val grant = if (display) displayGrant(token).second else grant(token)
        val ticket = studyOperations.lookup(grant.id, grant.studySession(), input.operationId, id) ?: staleStudy()
        val page = ticket.completed()
        withBook(grant, id) { _, _, _, _ -> Unit }
        return withContext(Dispatchers.IO) {
            ticket.save(input) { previous ->
                store.transaction { db ->
                    requireChoice(db, grant, id, ticket.choice)
                    val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: staleStudy()
                    if (edition != ticket.edition) staleStudy()
                    val reading = askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
                    if (!page.authorized(reading)) staleStudy()
                    if (ticket.companionChoice != null &&
                        verifiedHighlight(db, grant, id, edition, ticket.request).second != ticket.proof) staleStudy()
                    saveStudyParagraph(db, grant.id, id, edition, page, input, previous, clock.instant().epochSecond)
                }
            }
        }
    }

    private suspend fun studyTicket(token: String?, display: Boolean, id: String, run: StudyRun): Pair<Grant, StudyOperations.Ticket> {
        if (!uuidFormat.matches(run.operationId) || !uuidFormat.matches(run.preparationId)) staleStudy()
        val grant = if (display) displayGrant(token).second else grant(token)
        val ticket = studyOperations.lookup(grant.id, grant.studySession(), run.operationId, id, run.preparationId)
            ?: staleStudy()
        ticket.ensureLive()
        return grant to ticket
    }

    /** Reading a citation must never join a running request, start a provider or renew a ticket. */
    suspend fun restoreStudy(token: String?, display: Boolean, id: String, run: StudyRun,
                             providers: List<LocalReadingProvider>, broker: RuntimeBroker? = null): StudyPage {
        val (grant, ticket) = studyTicket(token, display, id, run)
        val page = ticket.completed()
        if (page.preparing || page.mode != ticket.request.mode) staleStudy()
        if (page.mode == "quiz" && page.session != null) {
            // A quiz can advance on another device. Restore the authoritative
            // grades without running a recipe, resuming a different quiz or
            // changing the normal replay fence for a completed operation.
            val current = recheckStudy(grant, ticket, page, reviewQuiz = true)
            ticket.ensureLive()
            return current
        }
        if (page.mode !in setOf("explain", "recap")) staleStudy()
        recheckStudy(grant, ticket, page)
        // Rebuild authorization only. Never call plan.start or ticket.execute on this path.
        val plan = planStudy(grant, id, ticket.request, providers, broker)
        if (plan.proof != ticket.proof || plan.companionChoice != ticket.companionChoice) staleStudy()
        ticket.ensureLive()
        return page
    }

    private suspend fun recheckStudy(
        grant: Grant, ticket: StudyOperations.Ticket, page: StudyPage, reviewQuiz: Boolean = false,
    ): StudyPage {
        val id = ticket.book
        val input = ticket.request
        withBook(grant, id) { _, _, _, _ -> Unit }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                requireChoice(db, grant, id, ticket.choice)
                val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: staleStudy()
                if (edition != ticket.edition) staleStudy()
                val reading = askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
                if (!page.authorized(reading) || page.session == null && page.upTo != reading.upTo) staleStudy()
                if (page.session != null) {
                    val history = loadStudy(db, grant.id, id, edition)
                    val active = history.active
                    if (reviewQuiz && active == null && history.lastSession == page.session) {
                        val grades = ticket.finalGrades ?: staleStudy()
                        if (grades.size != page.questions.size || grades.take(page.results.size) != page.results) staleStudy()
                        return@use page.copy(results = grades, record = history.record)
                    }
                    if (active == null || active.session != page.session || active.sources != page.sources ||
                        active.questions != page.questions || active.results.take(page.results.size) != page.results) staleStudy()
                    if (reviewQuiz) {
                        if (active.results.isEmpty()) staleStudy()
                        return@use active
                    }
                    if (active.results != page.results) staleStudy()
                } else if (ticket.companionChoice != null) {
                    if (verifiedHighlight(db, grant, id, edition, input).second != ticket.proof) staleStudy()
                } else if (page.sources != studySources(reading, input)) staleStudy()
                page
            }
        }
    }

    suspend fun runStudy(token: String?, display: Boolean, id: String, run: StudyRun,
                         providers: List<LocalReadingProvider>, broker: RuntimeBroker? = null): StudyStream {
        val (grant, ticket) = studyTicket(token, display, id, run)
        ticket.confirm(run.confirmation)
        val input = ticket.request
        val plan = planStudy(grant, id, input, providers, broker)
        ticket.checkPlan(plan)

        // No original passage is returned to a follower before it passes reauthorization.
        return StudyStream(StudyPage(input.mode, preparing = true)) { emit ->
            ticket.execute(plan, emit, { recheckStudy(grant, ticket, it) }) { state ->
                if (ticket.dispatched) withContext(Dispatchers.IO) {
                    store.transaction { db ->
                        // Cancelling the reader's wait cannot retract a one-use release.
                        // Until a validated answer settles it, external usage is uncertain.
                        val target = HighlightTarget.from(ticket.companionChoice?.id)
                        val receipt = if (target != null && target.billing != "none") "unknown" else state
                        Intelligence.settle(db, grant.id, run.operationId, receipt, clock.instant().epochSecond)
                    }
                }
            }
        }
    }

    suspend fun study(token: String?, display: Boolean, id: String, input: StudyRequest,
                      provider: List<LocalReadingProvider>): StudyStream {
        val grant = if (display) displayGrant(token).second else grant(token)
        if (input.compareTo != null || HighlightTarget.from(input.choice) != null) staleStudy()
        return planStudy(grant, id, input, provider).start(null)
    }

    /** Select exactly the placed highlight. Prior passages, note drafts, and workbook
     * metadata are never part of the outbound packet or visible to the companion. */
    private fun verifiedHighlight(db: Connection, grant: Grant, book: String, edition: String,
                                  input: StudyRequest): Pair<StudyPage, String> {
        if (!stillCurrent(db, grant) || grant.displayVerifier != null ||
            loadEditionSummaries(db, grant.id, listOf(book))[book]?.editionId != edition) staleStudy()
        val policy = Intelligence.privacy(db, grant.id, book)
        if (policy.private) staleStudy()
        val reach = confirmedReach(db, grant.id, edition)
        val reading = askScope(db, grant.id, edition, book, reach.place())
        val note = reading.notes.singleOrNull { it.id == input.noteId && it.placement == null } ?: staleStudy()
        val source = studySources(reading, input).lastOrNull() ?: staleStudy()
        if (source.href != note.href || source.start != note.start || source.end != note.end ||
            source.quote != note.quote || !HighlightPractice.validPassage(source.quote)) staleStudy()
        val page = StudyPage("explain", reading.upTo, sources = listOf(source), preparing = true)
        if (!page.valid() || !page.authorized(reading)) staleStudy()
        val target = HighlightTarget.from(input.choice) ?: staleStudy()
        if (target.fixedSample && source.quote != wordperch.intelligence.Qualification.fixtureText) staleStudy()
        val recipe = when (target) {
            HighlightTarget.PRACTICE -> HighlightPractice.recipe
            HighlightTarget.PERSONAL -> PassagePlan.recipe
            else -> wordperch.intelligence.NoteTrial.recipe
        }
        val proof = studyOperations.seal(recipe, target.destination, target.billing, grant.studySession(),
            book, edition, Json.encodeToString(input), Json.encodeToString(page), note.revision.toString(),
            reach.index.toString(), reach.offset.toString(),
            policy.revision.toString(), Intelligence.preferences(db, grant.id).revision.toString())
        return page to proof
    }

    private suspend fun planHighlight(grant: Grant, book: String, input: StudyRequest, broker: RuntimeBroker): StudyPlan {
        val operation = input.operationId ?: staleStudy()
        if (grant.displayVerifier != null || input.noteId == null ||
            input != StudyRequest("explain", noteId = input.noteId, choice = input.choice, operationId = operation)) staleStudy()
        val who = grant.actor()
        val route = withContext(Dispatchers.IO) { broker.highlightRoute(who, operation, input.choice) } ?: staleStudy()
        if (input.choice != route.choice.id) staleStudy()
        val (edition, preview, proof) = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val edition = loadEditionSummaries(db, grant.id, listOf(book))[book]?.editionId ?: staleStudy()
                val (preview, proof) = verifiedHighlight(db, grant, book, edition, input)
                Triple(edition, preview, proof)
            }
        }
        fun validate(db: Connection) {
            if (verifiedHighlight(db, grant, book, edition, input).second != proof) staleStudy()
        }
        return StudyPlan(preview, edition, proof, dispatch = true, companionChoice = route.choice) { active ->
            val ticket = active ?: staleStudy()
            StudyStream(preview) {
                val passage = preview.sources.single().quote
                val result = broker.explain(who, route, operation, proof, passage) { release ->
                    ticket.ensureLive()
                    withBook(grant, book) { _, _, _, _ -> Unit }
                    withContext(Dispatchers.IO) {
                        if (release) ticket.reserve {
                            store.transaction { db ->
                                validate(db)
                                Intelligence.record(db, grant.id, book, "explain", route.choice.label,
                                    clock.instant().epochSecond, operation, destination = route.target.destination)
                            }
                        } else store.dataSource.connection.use(::validate)
                    }
                    ticket.ensureLive()
                }
                val answer = if (route.target == HighlightTarget.PERSONAL)
                    PassagePlan.answer(result, passage) ?: staleStudy() else null
                val draft = StudyDraft(listOf(StudyLine(0, "Meaning", answer?.meaning ?: result,
                    answer = answer?.evidence ?: result)))
                withBook(grant, book) { _, _, _, _ -> Unit }
                withContext(Dispatchers.IO) {
                    broker.publishHighlight(who, operation, route) {
                        ticket.publish {
                            store.transaction { db ->
                                validate(db)
                                val checked = buildStudyPage(input, preview.upTo, preview.sources, draft, StudyRecord())
                                // Keep the verified quote as a separate OpenUI detail. It can be
                                // highlighted, but never saved as an explanation by itself.
                                val ready = if (answer != null && checked.blocks.any { it.ai && it.kind == "Meaning" })
                                    checked.copy(blocks = checked.blocks + StudyBlock("Detail", listOf(0), answer.evidence, true))
                                else checked
                                val state = if (ready.blocks.any { it.ai }) "completed" else "sources"
                                if (!ticket.dispatched || !ready.valid() || !Intelligence.settle(db, grant.id,
                                        operation, state, clock.instant().epochSecond)) staleStudy()
                                ready
                            }
                        }
                    }
                }
            }
        }
    }

    /** [quote] prices a comparison on the reader's own account, when it is prepared: never on a run or a restore. */
    /**
     * The passage a reader's Talk is about (#170), taken here from the edition they're reading, never from the device:
     * the passage at [href] and [offset] with up to two before it, all within what they've already read. A book the
     * reader keeps private from AI, or a place past their reach, is refused. Readers only; a paired TV has no Talk.
     */
    suspend fun voicePassage(token: String?, id: String, href: String, offset: Int): VoicePassageText {
        val grant = grant(token)
        if (href.length !in 1..512 || offset !in 0..50_000_000) throw ReaderFailure("invalid_question")
        val title = withBook(grant, id) { _, series, _, _ -> series.name }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (Intelligence.privacy(db, grant.id, id).private) throw ReaderFailure("book_private")
                val edition = loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId ?: throw ReaderFailure("book_not_prepared")
                val passages = askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place()).passages
                val at = passages.indexOfFirst { it.href == href && offset in it.start until maxOf(it.end, it.start + 1) }
                    .takeIf { it >= 0 } ?: throw ReaderFailure("passage_out_of_reach")
                val text = passages.subList(maxOf(0, at - 2), at + 1).joinToString("\n\n") { it.text }.takeLast(VOICE_PASSAGE_CHARS)
                VoicePassageText(title.take(200), text)
            }
        }
    }

    private suspend fun planStudy(grant: Grant, id: String, input: StudyRequest,
                                  provider: List<LocalReadingProvider>, broker: RuntimeBroker? = null,
                                  quote: Boolean = false): StudyPlan {
        if (input.resumeOnly && (input.mode != "quiz" || input.choice != "source" || input.restart ||
                input.noteId != null || input.chapter != null || input.compareTo != null))
            throw ReaderFailure("invalid_question")
        if (input.mode !in setOf("recap", "quiz", "explain", "grade", "progress") ||
            input.depth !in setOf("quick", "standard", "deep") || input.lens !in lenses ||
            input.count !in 1..10 || input.noteId?.length?.let { it !in 1..256 } == true ||
            (input.mode == "explain" && input.noteId == null) || input.picks.size > 8 ||
            (input.chapter ?: 1) < 1) throw ReaderFailure("invalid_question")
        // A recap's own scope (#61): a first chapter or one person, never with a single chapter or a note.
        if ((input.from != null || input.person != null) && (input.mode != "recap" || input.chapter != null || input.noteId != null) ||
            (input.from ?: 1) < 1 || input.person?.let { it.isBlank() || it.length > 64 || it != it.trim() } == true)
            throw ReaderFailure("invalid_question")
        withBook(grant, id) { _, _, _, _ -> Unit }
        if (HighlightTarget.from(input.choice) != null)
            return planHighlight(grant, id, input, broker ?: staleStudy())
        // Only an explicit, second model may reuse a completed answer's scope. Answers
        // themselves never enter the prompt, the request body or the proof of the new run.
        val original = input.compareTo?.let { anchor ->
            // This server's models, or the reader's own account named and priced before anything is sent (#67).
            val route = input.choice?.let { it.startsWith("local:") || it.startsWith(AccountRoute.PREFIX) } == true
            if (!comparisons || input.mode !in setOf("explain", "recap") || !uuidFormat.matches(anchor) ||
                !route || anchor == input.operationId) staleStudy()
            val first = studyOperations.lookup(grant.id, grant.studySession(), anchor, id) ?: staleStudy()
            if (!first.comparisonAllowed || first.choice == null || first.choice.id == input.choice ||
                first.request.copy(choice = input.choice, operationId = input.operationId, compareTo = anchor) != input)
                staleStudy()
            first
        }
        val existing = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        }
        if (existing == null && input.resumeOnly) staleStudy()
        if (existing == null && input.mode == "progress") return StudyPlan(StudyPage("progress"), "", "")
        val edition = existing ?: prepareForGrant(grant, id).editionId
        fun immediate(page: StudyPage) = StudyPlan(page, edition, studyOperations.seal(
            "deterministic", edition, id, grant.id, Json.encodeToString(input), Json.encodeToString(page)))
        fun current(db: Connection) {
            if (!stillCurrent(db, grant) || loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId != edition)
                throw ReaderFailure("sign_in_required")
        }
        fun scope(db: Connection) = askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
        val history = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> current(db); loadStudy(db, grant.id, id, edition) }
        }
        if (input.mode == "progress") return immediate(StudyPage("progress", record = history.summary()))
        if (input.mode == "grade") return withContext(Dispatchers.IO) {
            store.transaction { db ->
                current(db)
                val state = loadStudy(db, grant.id, id, edition)
                if (state.active == null && state.lastSession != null && input.session == state.lastSession)
                    return@transaction immediate(StudyPage("progress", record = state.summary(), message = "Quiz already completed."))
                val (next, page) = state.answer(input)
                if (!page.authorized(scope(db))) throw ReaderFailure("invalid_question")
                saveStudy(db, grant.id, id, edition, next)
                // The last answer completes the quiz (#108).
                val session = page.session
                if (next.active == null && session != null && next.lastSession == session)
                    wordperch.server.automation.Automations.emit(db, grant.id, ReaderEvents.QUIZ_COMPLETED, session, id,
                        buildJsonObject { put("correct", page.results.count { it }); put("total", page.questions.size) }, clock.instant().epochSecond)
                immediate(page)
            }.also { studyOperations.finishQuiz(grant.id, id, edition, it.preview) }
        }
        val reading = withContext(Dispatchers.IO) { store.dataSource.connection.use { db -> current(db); scope(db) } }
        val quiz = input.mode == "quiz"
        if (quiz && !input.restart) {
            history.active?.takeIf { it.authorized(reading) }?.let { active ->
                // One active quiz per edition. Never replace a different scope without a choice.
                val different = input.noteId != null || input.chapter != null && input.chapter != active.chapter
                return immediate(active.copy(mode = if (different) "resume" else "quiz", record = history.summary(), cached = true))
            }
        }
        if (input.resumeOnly) staleStudy()
        val sources = withContext(Dispatchers.Default) { studySources(reading, input) }
        val preview = buildStudyPage(input, reading.upTo, sources, null, history.summary(), history.record.complete)
        if (original != null) {
            val prior = original.completed()
            if (prior.blocks.none { it.ai } || prior.sources != sources || prior.upTo != reading.upTo ||
                original.edition != edition || sources.isEmpty() || input.sourceOnlyQuestion(sources) != null)
                staleStudy()
        }
        if (sources.isEmpty()) {
            val ahead = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db -> current(db); placeAhead(db, grant.id, edition) }
            }
            return immediate(if (ahead) preview.copy(mode = "catchUp") else preview)
        }
        if (input.sourceOnlyQuestion(sources) != null) return immediate(preview)
        val choice = modelChoice(grant, id, input.mode, provider, input.choice)
        fun checkOriginal(db: Connection) {
            if (original == null) return
            original.ensureLive()
            requireChoice(db, grant, id, original.choice)
            if (choice == null || Intelligence.privacy(db, grant.id, id).private) staleStudy()
        }
        val allowComparison = if (original != null) {
            withContext(Dispatchers.IO) { store.dataSource.connection.use(::checkOriginal) }
            false
        } else comparisons && !quiz && choice != null && withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                !Intelligence.privacy(db, grant.id, id).private && (provider.any {
                    it.choiceId != choice.id && canUseProvider(db, grant.id, it.profile)
                } || accounts.routesFor(grant.id).any { it.choiceId != choice.id && input.mode in it.connections.tasks })
            }
        }
        fun validate(db: Connection, ticket: StudyOperations.Ticket?) {
            checkOriginal(db)
            ticket?.ensureLive()
            current(db)
            requireChoice(db, grant, id, choice)
            val currentReading = scope(db)
            if (currentReading.upTo != reading.upTo || studySources(currentReading, input) != sources)
                throw ReaderFailure("invalid_question")
            if (ticket != null && quiz && loadStudy(db, grant.id, id, edition).revision != history.revision)
                staleStudy()
        }
        val key = studyOperations.seal(
            "study-v1", grant.id, id, edition, choice?.profile.orEmpty(), choice?.generation.orEmpty(),
            choice?.preferences.toString(), choice?.book.toString(), reading.upTo.toString(),
            Json.encodeToString(input.copy(operationId = null, compareTo = null)), Json.encodeToString(sources),
            if (quiz) Json.encodeToString(history.record.weak) else "",
        )
        val proof = studyOperations.seal(key, if (quiz) history.revision.toString() else "", input.operationId.orEmpty(), input.compareTo.orEmpty())
        val cached = if (choice == null || input.restart) null else synchronized(studyCache) { studyCache[key]?.draft }
        suspend fun finish(ticket: StudyOperations.Ticket?, emit: suspend (StudyPage) -> Unit = {}): StudyPage {
            var shown = 0
            val draft = cached ?: try {
                choice?.let {
                    runLocal(grant, id, input.mode, it, { db -> validate(db, ticket) }, input.operationId, ticket) { run ->
                        ContractTasks.study(grant.id, input, sources, history.record.weak, "local_provider_unavailable",
                            run) { partial ->
                            val frame = buildStudyPage(input, reading.upTo, sources, partial, history.summary(), history.record.complete)
                            val count = frame.blocks.count { it.ai }
                            if (count > shown) {
                                withBook(grant, id) { _, _, _, _ -> Unit }
                                withContext(Dispatchers.IO) {
                                    store.dataSource.connection.use { db ->
                                        validate(db, ticket)
                                        if (!frame.authorized(scope(db))) throw ReaderFailure("invalid_question")
                                    }
                                }
                                ticket?.ensureLive()
                                emit(frame.copy(preparing = true))
                                shown = count
                            }
                        }
                    }
                }
            } catch (failure: ReaderFailure) {
                // A reader's own account never falls back to sources alone: they see why it didn't run (#191).
                if (choice?.account != null ||
                    ticket != null && failure.reason !in setOf("local_provider_busy", "local_provider_unavailable")) throw failure
                null
            }
            val ready = if (draft == null) preview else buildStudyPage(input, reading.upTo, sources, draft, history.summary(), history.record.complete)
            val accepted = ready.blocks.any { it.ai } || ready.questions.any { it.ai }
            val page = ready.copy(cached = cached != null)
            if (choice != null) withBook(grant, id) { _, _, _, _ -> Unit }
            return withContext(Dispatchers.IO) {
                fun commit(): StudyPage = store.transaction { db ->
                    validate(db, ticket)
                    val now = scope(db)
                    if (!page.authorized(now) || (input.noteId != null && studySources(now, input) != sources))
                        throw ReaderFailure("invalid_question")
                    if (ticket?.dispatched == true)
                        Intelligence.settle(db, grant.id, ticket.request.operationId!!,
                            if (accepted) "completed" else "sources", clock.instant().epochSecond)
                    if (choice != null && cached == null) ReaderAccountStore.recordAsk(db, grant.id, id,
                        when (input.mode) { "quiz" -> "Quiz me"; "explain" -> "Explain a highlight"; else -> "Recap my reading" },
                        input.chapter ?: reading.upTo, clock.instant().epochSecond)
                    if (!quiz || page.questions.isEmpty()) return@transaction page
                    val latest = loadStudy(db, grant.id, id, edition)
                    // A slower generation must never overwrite a newer answer or session.
                    if (latest.revision != history.revision) {
                        return@transaction latest.active?.takeIf { it.authorized(now) }
                            ?: StudyPage("progress", record = latest.summary(), message = "Your quiz changed on another device.")
                    }
                    val fresh = page.copy(session = java.util.UUID.randomUUID().toString(), record = latest.record)
                    saveStudy(db, grant.id, id, edition, latest.copy(active = fresh, revision = latest.revision + 1))
                    fresh
                }
                fun publish(): StudyPage {
                    val published = commit()
                    if (accepted && draft != null) synchronized(studyCache) {
                        studyCache[key] = CachedStudy(grant.id, id, draft)
                    }
                    return published
                }
                if (ticket == null) publish() else ticket.publish(::publish)
            }
        }
        val dispatch = cached == null && choice != null
        val first = if (dispatch) preview.copy(preparing = true, questions = emptyList()) else preview
        // What a comparison on the reader's own account may cost, refused here with its reason if it can't run (#67).
        val account = choice?.account
        val cost = if (quote && dispatch && original != null && account != null && !account.free &&
            SpendConsents.required(account.id)) withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                SpendConsents.quote(db, grant.id, account.id, input.mode, clock.instant().epochSecond - Intelligence.DAY,
                    original.request.operationId!!)
            }
        } else null
        return StudyPlan(first, edition, proof, choice, dispatch, allowComparison, cost = cost) { ticket ->
            if (dispatch) StudyStream(first) { emit -> finish(ticket, emit) } else StudyStream(finish(ticket))
        }
    }

    private suspend fun readScope(grant: Grant, id: String): wordperch.server.assistant.AskScope {
        withBook(grant, id) { _, row, _, _ -> row.name }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                wordperch.server.assistant.askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
            }
        }
    }

    /** X-Ray's list for this page, this chapter or the book so far (F-15). A paired TV reads it for its reader. */
    suspend fun xray(token: String?, display: Boolean, id: String, which: String, href: String?, from: Int?, to: Int?): wordperch.server.assistant.XrayIndex {
        if ((href?.length ?: 0) > 512) throw ReaderFailure("invalid_xray")
        val grant = if (display) displayGrant(token).second else grant(token)
        val scope = readScope(grant, id)
        val index = withContext(Dispatchers.Default) { wordperch.server.assistant.xrayIndex(scope, which, href, from, to) }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId?.let { placeAhead(db, grant.id, it) } }
        }
        return index.copy(behind = edition == true)
    }

    /** The end-of-chapter debrief for [chapter], from what the reader has read; empty past their place. */
    suspend fun chapterDebrief(token: String?, display: Boolean, id: String, chapter: Int): wordperch.server.assistant.ChapterDebrief {
        if (chapter !in 1..2000) throw ReaderFailure("invalid_xray")
        val grant = if (display) displayGrant(token).second else grant(token)
        val scope = readScope(grant, id)
        return withContext(Dispatchers.Default) { wordperch.server.assistant.chapterDebrief(scope, chapter) }
    }

    /** Counts everything before the reader's saved place as read (see [countReadToPlace]). */
    suspend fun countReadToPlace(token: String?, display: Boolean, id: String): ReadingReach {
        val grant = if (display) displayGrant(token).second else grant(token)
        withBook(grant, id) { _, row, _, _ -> row.name }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: throw ReaderFailure("reading_place_required")
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                wordperch.server.reading.countReadToPlace(db, grant.id, edition)
            }
        }
    }

    /** Browsing X-Ray reads mentions only. Generation needs the same session's explicit offer. */
    suspend fun xrayPerson(token: String?, display: Boolean, id: String, name: String, provider: List<LocalReadingProvider>,
                           request: XrayDescription? = null): wordperch.server.assistant.XrayPerson {
        if (request != null && (request.name != name || !uuidFormat.matches(request.operationId)))
            throw ReaderFailure("invalid_xray")
        val clean = name.trim()
        if (clean.length !in 2..80 || clean.any(Char::isISOControl)) throw ReaderFailure("invalid_xray")
        val grant = if (display) displayGrant(token).second else grant(token)
        val scope = readScope(grant, id)
        val person = withContext(Dispatchers.Default) { wordperch.server.assistant.xrayPerson(scope, clean) }
        val choice = if (person.total > 0) modelChoice(grant, id, "xray", provider) else null
        if (choice == null) {
            if (request != null) staleStudy()
            return person
        }
        val last = scope.passages.last()
        val offer = XrayOffer(choice.model, studyOperations.seal(
            "xray", grant.studySession(), id, clean, scope.edition.orEmpty(), last.href, last.end.toString(),
            choice.profile, choice.generation, choice.preferences.toString(), choice.book.toString(),
        ))
        if (request == null) return person.copy(offer = offer)
        if (request.offer != offer) staleStudy()
        val about = wordperch.server.assistant.answerQuestion(scope, if (person.kind == "place") "What is $clean?" else "Who is $clean?", null,
            writer(grant, id, "xray", choice, scope, operation = request.operationId, subject = clean))
        withBook(grant, id) { _, _, _, _ -> Unit }
        withContext(Dispatchers.IO) { store.dataSource.connection.use { db ->
            requireChoice(db, grant, id, choice)
            checkScope(db, grant, id, scope)
        } }
        return person.copy(about = about.takeIf { it.empty == null })
    }

    /** Define and Translate a word the reader picked in a book (F-10). */
    suspend fun wordForReader(token: String?, id: String, input: wordperch.reader.WordRequest,
                              provider: List<LocalReadingProvider>,
                              dictionary: wordperch.server.assistant.LocalDictionary?): wordperch.server.assistant.WordLookup {
        val grant = grant(token)
        if (input.word.length > 80 || (input.sentence?.length ?: 0) > 2000 || (input.translateTo?.length ?: 0) > 8 ||
            input.operationId?.let { !uuidFormat.matches(it) } == true ||
            input.location != null && (input.operationId == null || input.sentence != null))
            throw ReaderFailure("invalid_word")
        withBook(grant, id) { _, row, _, _ -> row.name }
        val edition = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId }
        } ?: prepareForGrant(grant, id).editionId
        val scope = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                wordperch.server.assistant.askScope(db, grant.id, edition, id, confirmedReach(db, grant.id, edition).place())
            }
        }
        val choice = modelChoice(grant, id, "word", provider, input.choice)?.picking(grant.id, input.model)
        val result = wordperch.server.assistant.lookUpWord(scope, input, dictionary,
            choice?.let { model -> { w, s, l ->
                // A combined legacy lookup may perform two tasks. Never reuse its definition receipt.
                val operation = input.operationId?.let { key ->
                    if (l == null || !input.define) key
                    else java.util.UUID.nameUUIDFromBytes("translate:$key".encodeToByteArray()).toString()
                }
                runLocal(grant, id, "word", model, { db -> checkScope(db, grant, id, scope) }, operation,
                    title = if (l != null) "Translate “$w”" else "Define “$w”") { run ->
                    ContractTasks.word(grant.id, w, s, l, "local_provider_unavailable", run)
                }
            } })
        if (choice != null) withBook(grant, id) { _, _, _, _ -> Unit }
        withContext(Dispatchers.IO) { store.dataSource.connection.use { db ->
            requireChoice(db, grant, id, choice)
            checkScope(db, grant, id, scope)
        } }
        return result
    }

    /** The reader a session acts for, to list and stop their AI tasks (#212). A paired TV acts for its reader. */
    suspend fun aiTaskReader(token: String?, display: Boolean): String = account(token, display) { _, g -> g.id }

    /** The title of a book the reader may open, for a conversation about it (#211). */
    suspend fun aiThreadBook(token: String?, display: Boolean, book: String): String {
        val grant = if (display) displayGrant(token).second else grant(token)
        return withBook(grant, book) { _, row, _, _ -> row.name }
    }

    // Settings: what the server keeps for a reader, on any of their devices. A paired TV acts for its reader.
    private suspend fun <T> account(token: String?, display: Boolean, write: Boolean = false, block: (Connection, Grant) -> T): T {
        val grant = if (display) displayGrant(token).second else grant(token)
        return withContext(Dispatchers.IO) {
            if (write) store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                block(db, grant)
            } else store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                block(db, grant)
            }
        }
    }

    suspend fun runtimeActor(token: String?, display: Boolean): wordperch.server.intelligence.RuntimeBroker.Actor =
        account(token, display) { _, g -> g.actor() }

    private fun Grant.actor(): RuntimeBroker.Actor {
        val verifier = requireNotNull(sessionVerifier ?: displayVerifier)
        return RuntimeBroker.Actor(id, Base64.getEncoder().encodeToString(verifier), displayVerifier != null) {
            store.dataSource.connection.use { db -> stillCurrent(db, this) }
        }
    }

    suspend fun intelligence(token: String?, display: Boolean, providers: List<LocalReadingProvider>,
                             book: String? = null, change: IntelligenceChange? = null, expectedReader: String? = null): IntelligenceState {
        if (display && change != null) throw ReaderFailure("sign_in_required")
        val who = if (display) displayGrant(token).second else grant(token)
        if (expectedReader != null && who.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
        if (book != null) withBook(who, book) { _, _, _, _ -> Unit }
        fun permitted(db: Connection) = providers.filter { canUseProvider(db, who.id, it.profile) }
        val allowed = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, who)) throw ReaderFailure("sign_in_required")
                permitted(db)
            }
        }
        // Discovery never sends text or starts a generation. Recheck the session after a slow probe.
        val available = coroutineScope { allowed.map { async { it to it.status().ready } }.awaitAll().toMap() }
        // A reader's own accounts (#191): whether each is connected. Asking never sends book text.
        val routes = accounts.routesFor(who.id)
        val connected = coroutineScope {
            routes.map { route ->
                async {
                    when (runCatching { route.connections.status(who.id) }.getOrNull()) {
                        AccountStatus.CONNECTED -> "connected"
                        null -> "offline"
                        else -> "needs_sign_in"
                    }
                }
            }.awaitAll()
        }
        return account(token, display, write = change != null) { db, g ->
            if (g.id != who.id) throw ReaderFailure("sign_in_required")
            val models = permitted(db).map { provider ->
                ModelOption(provider.choiceId, provider.model, "Ollama", "local", readingTasks,
                    status = if (available[provider] == true) "ready" else "offline")
            }
            val choices = models + routes.zip(connected) { route, state -> route.option(state) }
            if (change != null) Intelligence.update(db, g.id, change, choices)
            val prefs = Intelligence.preferences(db, g.id)
            val policy = book?.let { Intelligence.privacy(db, g.id, it) }
            val state = when {
                providers.isEmpty() -> "unconfigured"
                models.isEmpty() -> "restricted"
                models.none { it.status == "ready" } -> "offline"
                else -> "ready"
            }
            IntelligenceState(prefs.revision, if (display) prefs.settings.copy(favorites = emptyList()) else prefs.settings,
                choices, if (display) emptyList() else Intelligence.usage(db, g.id, clock.instant().epochSecond), state,
                policy?.private == true, policy?.revision ?: 0,
                automaticModelId = Intelligence.ranked(prefs.settings, permitted(db)).firstOrNull()?.choiceId,
                usage = if (display) null else Intelligence.summary(db, g.id, clock.instant().epochSecond))
        }
    }

    suspend fun bookPrivacy(token: String?, book: String, change: BookPrivacy, expectedReader: String? = null): BookPrivacy {
        val who = grant(token)
        if (expectedReader != null && who.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
        withBook(who, book) { _, _, _, _ -> Unit }
        return account(token, false, write = true) { db, g ->
            if (g.id != who.id) throw ReaderFailure("sign_in_required")
            Intelligence.setPrivacy(db, g.id, book, change)
            Intelligence.privacy(db, g.id, book)
        }
    }

    suspend fun modelUsage(token: String?, expectedReader: String? = null) = account(token, false) { db, g ->
        if (expectedReader != null && g.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
        Intelligence.usage(db, g.id, clock.instant().epochSecond)
    }

    /** One of the reader's receipts, read again. Nothing is sent to a model. */
    suspend fun modelReceipt(token: String?, id: String, expectedReader: String? = null) = account(token, false) { db, g ->
        if (expectedReader != null && g.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
        Intelligence.receipt(db, g.id, id) ?: throw ReaderFailure("intelligence_receipt_not_found")
    }

    /**
     * "Check again" for one receipt (#17). An unknown request that the provider named is first looked up in the
     * provider's own record through [lookup], which sends nothing to a model; a record bills it as reported. A receipt
     * the reader marked not charged, or one with nothing to look up, is only read again.
     */
    suspend fun checkReceipt(token: String?, id: String, expectedReader: String? = null,
                             lookup: suspend (reader: String, provider: String, reference: String) -> wordperch.plugin.api.Usage?): ModelReceipt {
        val (reader, target) = account(token, false) { db, g ->
            if (expectedReader != null && g.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
            g.id to Intelligence.reconcilable(db, g.id, id)
        }
        val billed = target?.let { (provider, reference) -> lookup(reader, provider, reference) }
        if (billed != null) account(token, false, write = true) { db, g ->
            if (g.id == reader) Intelligence.report(db, g.id, id, "failed", clock.instant().epochSecond,
                billed.let { usage -> wordperch.server.providers.ReportedUsage(usage.model, usage.inputUnits, usage.outputUnits,
                    usage.cost, usage.currency, usage.estimated, usage.reference) })
        }
        return modelReceipt(token, id, expectedReader)
    }

    suspend fun resolveReceipt(token: String?, id: String, resolution: wordperch.study.ReceiptResolution,
                               expectedReader: String? = null) = account(token, false, write = true) { db, g ->
        if (expectedReader != null && g.id != expectedReader) throw ReaderFailure("checkpoint_reader_changed")
        Intelligence.resolve(db, g.id, id, resolution.notCharged)
    }

    suspend fun reorderUpNext(token: String?, books: List<String>, display: Boolean = false) {
        if (books.size > 200 || books.any { it.length !in 1..64 }) throw ReaderFailure("invalid_preferences")
        account(token, display, write = true) { db, g -> ReaderAccountStore.reorderUpNext(db, g.id, books, clock.instant().epochSecond) }
    }

    suspend fun preferences(token: String?, display: Boolean = false): ReaderPreferences =
        account(token, display) { db, g -> ReaderAccountStore.preferences(db, g.id) }

    suspend fun changePreferences(token: String?, change: ReaderPreferencesChange, display: Boolean = false): ReaderPreferences =
        account(token, display, write = true) { db, g -> ReaderAccountStore.change(db, g.id, change.values, clock.instant().epochSecond) }

    suspend fun readerData(token: String?, display: Boolean = false): ReaderData =
        account(token, display) { db, g -> ReaderAccountStore.data(db, g.id) }

    // Reader fonts (#144): only the reader's own sessions and paired TV list or fetch them.
    // Collections and smart shelves (#135). A TV reads its reader's; only their own devices change them.
    suspend fun shelves(token: String?, display: Boolean = false, book: String? = null): wordperch.reader.ReaderShelves {
        val listed = account(token, display) { db, g -> ShelfStore.list(db, g.id, connection, book) }
        val view = readerView(if (display) displayGrant(token).second else grant(token))
        return listed.copy(libraries = view.libraries.map { (id, name) -> wordperch.reader.ShelfLibrary(id, name) }.sortedBy { it.name.lowercase() })
    }

    suspend fun shelf(token: String?, display: Boolean, id: String): wordperch.reader.ReaderShelf =
        account(token, display) { db, g -> ShelfStore.get(db, g.id, connection, id) }

    suspend fun createShelf(token: String?, input: wordperch.reader.ShelfInput): wordperch.reader.ReaderShelf =
        account(token, false, write = true) { db, g -> ShelfStore.create(db, g.id, input, clock.instant().epochSecond) }

    suspend fun updateShelf(token: String?, id: String, input: wordperch.reader.ShelfInput): wordperch.reader.ReaderShelf =
        account(token, false, write = true) { db, g -> ShelfStore.update(db, g.id, id, input, clock.instant().epochSecond) }

    suspend fun removeShelf(token: String?, id: String) = account(token, false, write = true) { db, g -> ShelfStore.remove(db, g.id, id) }

    suspend fun orderShelves(token: String?, order: wordperch.reader.ShelfOrder) =
        account(token, false, write = true) { db, g -> ShelfStore.order(db, g.id, order) }

    suspend fun changeShelfBooks(token: String?, id: String, change: wordperch.reader.ShelfBooksChange): wordperch.reader.ReaderShelf =
        account(token, false, write = true) { db, g -> ShelfStore.changeBooks(db, g.id, id, change, clock.instant().epochSecond) }

    suspend fun orderShelfBooks(token: String?, id: String, order: wordperch.reader.ShelfOrder) =
        account(token, false, write = true) { db, g -> ShelfStore.orderBooks(db, g.id, id, order, clock.instant().epochSecond) }

    suspend fun fonts(token: String?, display: Boolean = false): wordperch.reader.ReaderFonts =
        account(token, display) { db, g -> wordperch.server.fonts.ReaderFontStore.list(db, g.id) }

    suspend fun fontData(token: String?, id: String, display: Boolean = false): Pair<ByteArray, String> =
        account(token, display) { db, g -> wordperch.server.fonts.ReaderFontStore.data(db, g.id, id) ?: throw ReaderFailure("font_not_found") }

    /** Checks an uploaded font before anything is kept; the check runs outside the database. */
    suspend fun addFont(token: String?, fileName: String, bytes: ByteArray): wordperch.reader.ReaderFont {
        grant(token)
        val checked = withContext(Dispatchers.Default) {
            try { wordperch.server.fonts.FontFiles.check(bytes) } catch (e: wordperch.server.fonts.FontFiles.Refused) { throw ReaderFailure(e.code) }
        }
        return account(token, false, write = true) { db, g ->
            wordperch.server.fonts.ReaderFontStore.add(db, g.id, fileName, checked, clock.instant().epochSecond)
        }
    }

    suspend fun renameFont(token: String?, id: String, change: wordperch.reader.FontRename): wordperch.reader.ReaderFonts {
        if (!change.valid) throw ReaderFailure("invalid_font_name")
        return account(token, false, write = true) { db, g -> wordperch.server.fonts.ReaderFontStore.rename(db, g.id, id, change.family) }
    }

    suspend fun removeFont(token: String?, id: String) =
        account(token, false, write = true) { db, g -> wordperch.server.fonts.ReaderFontStore.remove(db, g.id, id) }

    /** The reader's own reading statistics, with days in [zone]. A TV reads them; nobody else can. */
    suspend fun readingStats(token: String?, zone: String?, display: Boolean = false): wordperch.reader.ReadingStats =
        account(token, display) { db, g ->
            wordperch.server.reading.ReadingStatsStore.stats(db, g.id, wordperch.server.reading.ReadingStatsStore.zone(zone), clock.millis()) {
                ReaderAccountStore.title(db, it)
            }
        }

    suspend fun setReadingGoals(token: String?, change: wordperch.reader.GoalsChange): wordperch.reader.ReadingGoals =
        account(token, false, write = true) { db, g ->
            wordperch.server.reading.ReadingStatsStore.setGoals(db, g.id, change, clock.instant().epochSecond)
        }

    /** Corrects a finish date. Adding one needs a book the reader can still open; moving or removing one doesn't. */
    suspend fun changeFinish(token: String?, change: wordperch.reader.FinishChange): List<Long> {
        if (!change.valid) throw ReaderFailure("invalid_finish")
        if (change.at == null) withBook(grant(token), change.bookId) { _, _, _, _ -> }
        return account(token, false, write = true) { db, g ->
            wordperch.server.reading.ReadingStatsStore.changeFinish(db, g.id, change, clock.instant().epochSecond)
        }
    }

    suspend fun bookMarks(token: String?, id: String, display: Boolean = false): BookMarks =
        account(token, display) { db, g -> ReaderAccountStore.marks(db, g.id, id) }

    suspend fun markBook(token: String?, id: String, change: BookMarksChange, display: Boolean = false): BookMarks {
        if (!display) withBook(grant(token), id) { _, _, _, _ -> }
        return account(token, display, write = true) { db, g -> ReaderAccountStore.mark(db, g.id, id, change, clock.instant().epochSecond) }
    }

    suspend fun startOver(token: String?, id: String, display: Boolean = false) {
        if (!display) withBook(grant(token), id) { _, _, _, _ -> }
        account(token, display, write = true) { db, g -> ReaderAccountStore.startOver(db, g.id, id) }
    }

    suspend fun inbox(token: String?, display: Boolean = false): Inbox {
        val grant = if (display) displayGrant(token).second else grant(token)
        return inboxFor(grant)
    }

    /** The reader's Inbox, naming only books they may see now; asks Kavita for their libraries, so an outage shows nothing. */
    private suspend fun inboxFor(grant: Grant): Inbox {
        val view = readerView(grant)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                // How far the reader has read a book here, by chapter, for replies that wait for a chapter.
                val chapterOf = { book: String ->
                    loadEditionSummaries(db, grant.id, listOf(book))[book]?.editionId?.let { edition ->
                        val reach = confirmedReach(db, grant.id, edition)
                        if (reach.done) Int.MAX_VALUE to Int.MAX_VALUE else {
                            val read = wordperch.server.assistant.askScope(db, grant.id, edition, book, reach.place()).upTo ?: 0
                            val place = wordperch.server.reading.checkpoint(db, grant.id, edition)?.let { cp ->
                                wordperch.server.assistant.askScope(db, grant.id, edition, book, ReadPlace(cp.href, cp.offset, 0)).upTo ?: 0
                            } ?: read
                            read to maxOf(read, place)
                        }
                    }
                }
                // Books lent to the reader count as theirs while the loan lasts (#100).
                val borrowed = Loans.borrowed(db, grant.id, clock.instant().epochSecond).map { it.book }.toSet()
                ReaderAccountStore.inbox(db, grant.id, clock.instant().epochSecond, chapterOf) { ids ->
                    catalog.visibleBooks(view.libraries.keys, view.age, ids) + ids.filter { it in borrowed }
                }
            }
        }
    }

    /** The server's key for Web Push, made once and kept encrypted with the installation key. */
    private fun vapidKeys(): java.security.KeyPair = synchronized(vapidLock) {
        vapid?.let { return it }
        val keys = store.dataSource.connection.use { db ->
            fun read(name: String) = db.prepareStatement("SELECT value FROM server_setting WHERE name=?").use {
                it.setString(1, name); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
            }
            val public = read("push.vapid.public"); val private = read("push.vapid.private")
            if (public != null && private != null) {
                wordperch.server.push.WebPush.keys(wordperch.server.push.WebPush.unb64(public),
                    cipher.decrypt(java.util.Base64.getDecoder().decode(private), "wordperch.push.vapid".encodeToByteArray()))
            } else {
                val made = wordperch.server.push.WebPush.newKeys()
                val sealed = cipher.encrypt(wordperch.server.push.WebPush.raw(made.private as java.security.interfaces.ECPrivateKey), "wordperch.push.vapid".encodeToByteArray())
                db.prepareStatement("INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO NOTHING").use {
                    it.setString(1, "push.vapid.private"); it.setString(2, java.util.Base64.getEncoder().encodeToString(sealed)); it.executeUpdate()
                    it.setString(1, "push.vapid.public"); it.setString(2, wordperch.server.push.WebPush.b64(wordperch.server.push.WebPush.raw(made.public as java.security.interfaces.ECPublicKey))); it.executeUpdate()
                }
                null
            }
        } ?: return vapidKeys()
        vapid = keys
        keys
    }
    private val vapidLock = Any()
    @Volatile private var vapid: java.security.KeyPair? = null

    suspend fun pushConfig(token: String?, options: wordperch.server.push.PushOptions): wordperch.server.push.PushConfig {
        grant(token)
        val key = withContext(Dispatchers.IO) { vapidKeys() }
        return wordperch.server.push.PushConfig(wordperch.server.push.WebPush.b64(wordperch.server.push.WebPush.raw(key.public as java.security.interfaces.ECPublicKey)), options.relay != null)
    }

    suspend fun pushSave(token: String?, device: String, input: wordperch.server.push.PushDeviceInput, options: wordperch.server.push.PushOptions) {
        // The endpoint's name is looked up before the transaction, which only stores.
        if (input.transport != "relay") withContext(Dispatchers.IO) { wordperch.server.push.PushDevices.checkEndpoint(input.endpoint, options.allowPrivate) }
        account(token, false, write = true) { db, g ->
            wordperch.server.push.PushDevices.save(db, g.id, g.session, device, input, options.relay != null, options.allowPrivate, clock.instant().epochSecond)
        }
    }

    suspend fun pushRemove(token: String?, device: String) {
        if (!wordperch.server.push.PushDevices.validDevice(device)) throw ReaderFailure("invalid_push_device")
        account(token, false, write = true) { db, g -> wordperch.server.push.PushDevices.remove(db, g.id, device) }
    }

    /** Sends one alert to the device now, so the reader can see alerts work; true when the push service took it. */
    suspend fun pushTest(token: String?, device: String, sender: wordperch.server.push.PushSender): Boolean {
        val found = account(token, false) { db, g -> wordperch.server.push.PushDevices.device(db, g.id, device) } ?: throw ReaderFailure("push_device_not_found")
        val now = clock.instant().epochSecond
        val (result, error) = withContext(Dispatchers.IO) {
            sender.send(found, wordperch.server.push.PushMessage("test-$now", "test", "Alerts work on ${found.name}",
                "News from your server will arrive here, even while WordPerch is closed.", null, now), vapidKeys(), now)
        }
        if (result != wordperch.server.push.PushSender.Result.SENT) System.err.println("Push test to ${found.transport} device failed: $error")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                when (result) {
                    wordperch.server.push.PushSender.Result.SENT -> wordperch.server.push.PushDevices.delivered(db, found, 0, now)
                    wordperch.server.push.PushSender.Result.GONE -> wordperch.server.push.PushDevices.remove(db, found.principal, found.id)
                    wordperch.server.push.PushSender.Result.RETRY -> wordperch.server.push.PushDevices.failed(db, found, error ?: "failed")
                }
            }
        }
        return result == wordperch.server.push.PushSender.Result.SENT
    }

    /**
     * One round of push delivery: for every reader with a device that asked, work out their Inbox as they may see it
     * now and send each device what is new to it. A reader who lost access loses their devices; an outage sends nothing.
     */
    suspend fun pushRound(sender: wordperch.server.push.PushSender) {
        val now = clock.instant().epochSecond
        val principals = withContext(Dispatchers.IO) { store.transaction { db -> wordperch.server.push.PushDevices.principals(db, now) } }
        for (principal in principals) {
            val grant = try {
                grantForSchedule(principal)
            } catch (_: ReaderFailure) {
                withContext(Dispatchers.IO) { store.transaction { db -> wordperch.server.push.PushDevices.removeAll(db, principal) } }
                continue
            }
            val inbox = try {
                inboxFor(grant)
            } catch (e: ReaderFailure) {
                if (e.reason == "sign_in_required") withContext(Dispatchers.IO) { store.transaction { db -> wordperch.server.push.PushDevices.removeAll(db, principal) } }
                continue
            } catch (_: LibraryFailure) {
                continue
            }
            val (devices, prefs, lastRead) = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    Triple(wordperch.server.push.PushDevices.forPrincipal(db, principal), ReaderAccountStore.preferences(db, principal).values,
                        ReaderAccountStore.lastReadAt(db, principal))
                }
            }
            for (device in devices) {
                val (messages, through) = wordperch.server.push.PushDevices.due(device, inbox, prefs, lastRead, now) ?: continue
                var outcome = wordperch.server.push.PushSender.Result.SENT
                var error: String? = null
                for (message in messages) {
                    val (result, why) = withContext(Dispatchers.IO) { sender.send(device, message, vapidKeys(), now) }
                    if (result != wordperch.server.push.PushSender.Result.SENT) {
                        outcome = result; error = why
                        System.err.println("Push to ${device.transport} device failed: $why")
                        break
                    }
                }
                withContext(Dispatchers.IO) {
                    store.transaction { db ->
                        when (outcome) {
                            wordperch.server.push.PushSender.Result.SENT -> wordperch.server.push.PushDevices.delivered(db, device, through, now)
                            wordperch.server.push.PushSender.Result.GONE -> wordperch.server.push.PushDevices.remove(db, device.principal, device.id)
                            wordperch.server.push.PushSender.Result.RETRY -> wordperch.server.push.PushDevices.failed(db, device, error ?: "failed")
                        }
                    }
                }
            }
        }
    }

    suspend fun inboxSeen(token: String?, display: Boolean = false) =
        account(token, display, write = true) { db, g -> ReaderAccountStore.inboxSeen(db, g.id, clock.instant().epochSecond) }

    suspend fun aiLog(token: String?, display: Boolean = false): AiReadLog =
        account(token, display) { db, g -> ReaderAccountStore.aiLog(db, g.id) }

    suspend fun exportData(token: String?, options: ExportOptions = ExportOptions()): ExportFile =
        account(token, false) { db, g -> ReaderAccountStore.export(db, g.id, g.name, clock.instant().epochSecond, options) }

    // A phone hands the export to the system browser, which has no session: a five-minute, one-use link.
    private val exportTickets = java.util.concurrent.ConcurrentHashMap<String, Triple<String, Long, ExportOptions>>()

    suspend fun exportTicket(token: String?, options: ExportOptions = ExportOptions()): String {
        options.checked()
        val grant = account(token, false) { _, g -> g }
        val now = clock.instant().epochSecond
        exportTickets.entries.removeIf { it.value.second < now }
        val bytes = ByteArray(32).also { java.security.SecureRandom().nextBytes(it) }
        val ticket = java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
        exportTickets[ticket] = Triple(grant.id, now + 300, options)
        return ticket
    }

    /**
     * Puts back a reader's `wordperch.json` (or the export ZIP holding it): notes, bookmarks, places,
     * marks and ratings for books they can open here. Nothing already on the server is changed.
     */
    suspend fun importArchive(token: String?, upload: ByteArray): ImportReport {
        val grant = grant(token)
        val text = if (upload.size > 4 && upload[0] == 'P'.code.toByte() && upload[1] == 'K'.code.toByte()) {
            java.util.zip.ZipInputStream(upload.inputStream()).use { zip ->
                generateSequence { zip.nextEntry }.firstOrNull { it.name.substringAfterLast('/') == "wordperch.json" }
                    ?.let { zip.readNBytes(32 shl 20).decodeToString() }
            } ?: throw ReaderFailure("invalid_archive")
        } else upload.decodeToString()
        val archive = ReaderArchiveStore.parse(text)
        val withPlaces = (archive.notes.map { it.anchor.bookId } + archive.bookmarks.map { it.anchor.bookId } + archive.places.map { it.anchor.bookId } +
            archive.chapters.map { it.bookId }).toSet()
        val books = (withPlaces + archive.marks.map { it.bookId } + archive.ratings.map { it.bookId } +
            archive.readingTime.map { it.bookId } + archive.finishes.map { it.bookId }).filter { it.length in 1..64 }.distinct().take(500)
        val visible = books.filter { id -> runCatching { withBook(grant, id) { _, row, _, _ -> row.name } }.isSuccess }.toSet()
        // Notes and places need the book's text here: the reader's current copy, or a fresh one.
        val editions = HashMap<String, Pair<String, String>>()
        for (id in visible.filter { it in withPlaces }) {
            val known = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    loadEditionSummaries(db, grant.id, listOf(id))[id]?.editionId?.let { e ->
                        db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
                            it.setString(1, e); it.executeQuery().use { r -> if (r.next()) e to r.getString(1) else null }
                        }
                    }
                }
            }
            val edition = known ?: runCatching { prepareForGrant(grant, id) }.getOrNull()?.let { it.editionId to it.sourceSha256 }
            if (edition != null) editions[id] = edition
        }
        val now = clock.instant().epochSecond
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                ReaderArchiveStore.restore(db, grant.id, archive, visible, editions, now)
            }
        }
    }

    suspend fun exportByTicket(ticket: String): ExportFile {
        val (principal, expires, options) = exportTickets.remove(ticket) ?: throw ReaderFailure("sign_in_required")
        val now = clock.instant().epochSecond
        if (expires < now) throw ReaderFailure("sign_in_required")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val name = db.prepareStatement("SELECT name FROM library_reader WHERE id=? AND active=1").use {
                    it.setString(1, principal); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
                } ?: throw ReaderFailure("sign_in_required")
                ReaderAccountStore.export(db, principal, name, now, options)
            }
        }
    }

    suspend fun forgetBook(token: String?, id: String) {
        val grant = grant(token)
        withBook(grant, id) { _, _, _, _ -> }
        clearStudyMemory(grant.id, id)
        account(token, false, write = true) { db, g ->
            ReaderAccountStore.forgetBook(db, g.id, id)
        }
    }

    suspend fun clearAskHistory(token: String?) {
        val removed = clearStudyMemory(grant(token).id)
        account(token, false, write = true) { db, g ->
            db.prepareStatement("DELETE FROM ai_operation WHERE principal_id=? AND id=?").use { statement ->
                for (operation in removed) {
                    statement.setString(1, g.id); statement.setString(2, operation); statement.addBatch()
                }
                if (removed.isNotEmpty()) statement.executeBatch()
            }
            db.prepareStatement("DELETE FROM ai_operation WHERE principal_id=? AND finished_at IS NOT NULL").use { it.setString(1, g.id); it.executeUpdate() }
            db.prepareStatement("DELETE FROM voice_bookmark_turn WHERE principal_id=?").use { it.setString(1, g.id); it.executeUpdate() }
            db.prepareStatement("DELETE FROM ask_history WHERE principal_id=?").use { it.setString(1, g.id); it.executeUpdate() }
            Unit
        }
    }

    /** Deletes the reader's WordPerch profile. Their Kavita account, its progress and every book stay as they are. */
    /** The signed-in reader's WordPerch ID, for the credential vault. */
    suspend fun readerId(token: String?): String = grant(token).id

    /** The ID of the reader who paired this TV, so it can show their accounts without changing them. */
    suspend fun displayReaderId(token: String?): String = displayGrant(token).second.id

    /** The installation key, which wraps each reader's vault key. */
    internal val vaultKey: Aead get() = cipher

    suspend fun deleteProfile(token: String?) {
        clearStudyMemory(grant(token).id)
        account(token, false, write = true) { db, g -> ReaderAccountStore.deleteProfile(db, g.id) }
    }

    suspend fun sendFeedback(token: String?, input: FeedbackInput, display: Boolean = false): FeedbackItem {
        input.bookId?.let { b -> if (display) displayGrant(token) else withBook(grant(token), b) { _, _, _, _ -> } }
        return account(token, display, write = true) { db, g -> ReaderAccountStore.sendFeedback(db, g.id, g.name, input, clock.instant().epochSecond) }
    }

    /** For the admin: what readers sent. */
    suspend fun feedback(): FeedbackList = withContext(Dispatchers.IO) { store.dataSource.connection.use { ReaderAccountStore.feedback(it) } }

    suspend fun replyFeedback(id: String, reply: String, upTo: Int?) =
        withContext(Dispatchers.IO) { store.transaction { ReaderAccountStore.replyFeedback(it, id, reply, upTo, clock.instant().epochSecond) } }
    suspend fun markFeedback(id: String, state: String) = withContext(Dispatchers.IO) { store.transaction { ReaderAccountStore.markFeedback(it, id, state) } }

    suspend fun searchNotesForReader(token: String?, query: String): List<NoteSearchHit> {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                searchNotesFts(db, grant.id, query)
            }
        }
    }

    suspend fun runAssistantTurnForReader(token: String?, request: AssistantTurnRequest): AssistantTurnResponse {
        val grant = grant(token)
        return if (request.editionId != null) {
            withEdition(grant, request.editionId) { db, user ->
                executeAssistantTurn(db, user, request, clock.instant().epochSecond)
            }
        } else {
            withContext(Dispatchers.IO) {
                store.transaction { db ->
                    if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                    executeAssistantTurn(db, grant.id, request, clock.instant().epochSecond)
                }
            }
        }
    }

    suspend fun presentOnDisplayForReader(token: String?, request: PresentOnDisplayRequest): DisplayPresentationView {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                presentOnSelectedDisplay(db, grant.id, request, clock.instant().epochSecond)
            }
        }
    }

    suspend fun saveDisplayDraftForReader(token: String?, displayId: String, request: SaveDisplayDraftRequest): StudyNote {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                saveDisplayDraftAsNote(db, grant.id, displayId, request, clock.instant().epochSecond)
            }
        }
    }

    suspend fun undoDisplayNoteForReader(token: String?, displayId: String, request: UndoDisplayNoteRequest): StudyNote {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                undoDisplaySavedNote(db, grant.id, displayId, request, clock.instant().epochSecond)
            }
        }
    }

    suspend fun dismissDisplayForReader(token: String?, displayId: String) {
        val grant = grant(token)
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                dismissDisplayPresentation(db, grant.id, displayId)
            }
        }
    }

    suspend fun runStudyWork(work: StudyWork, provider: LocalReadingProvider) {
        if (work.profile != provider.profile) throw ReaderFailure("study_profile_changed")
        val grant = if (work.scheduledAt == null) grantForDigest(work.session) else grantForSchedule(work.reader)
        if (grant.id != work.reader) throw ReaderFailure("study_job_fenced")
        generateStudyPrompt(grant, work.edition, work.href, provider, work)
    }

    private suspend fun generateStudyPrompt(grant: Grant, edition: String, href: String, provider: LocalReadingProvider,
                                            work: StudyWork? = null): StudyPrompt {
        val scheduled = work?.scheduledAt != null
        val (book, source, choice) = withEdition(grant, edition) { db, user ->
            if (work != null) requireStudyWork(db, work, studyJobTime())
            requireStudyGrant(db, user, provider.profile, scheduled)
            val book = db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
                it.setString(1, edition)
                it.executeQuery().use { r -> if (r.next()) r.getString(1) else throw ReaderFailure("book_not_found") }
            }
            val choice = Intelligence.resolve(db, user, book, "study_prompt", listOf(provider), provider.choiceId)
                ?: throw ReaderFailure("provider_grant_required")
            Triple(book, studySource(db, user, edition, href), choice)
        }
        fun validate(db: Connection) {
            if (work != null) requireStudyWork(db, work, studyJobTime())
            requireStudyGrant(db, grant.id, provider.profile, scheduled)
            if (newestEdition(db, book, grant.id) != edition) throw ReaderFailure("source_changed_reselect")
            if (studySource(db, grant.id, edition, href) != source) throw ReaderFailure("study_prompt_needs_reading")
        }
        val publication = Publication<StudyPrompt>(edition) { db, result ->
            if (work != null && !completeStudyJob(db, work, result, null, studyJobTime()))
                throw ReaderFailure("study_job_fenced")
        }
        return runLocal(grant, book, "study_prompt", choice, ::validate, work?.id, publication = publication) { run ->
            ContractTasks.studyPrompt(href, source, "local_provider_unavailable", run)
        }
    }

    private fun requireStudyGrant(db: Connection, reader: String, profile: String, scheduled: Boolean) {
        if (!canUseProvider(db, reader, profile, scheduled))
            throw ReaderFailure(if (scheduled) "study_schedule_grant_required" else "provider_grant_required")
    }

    suspend fun getReadingEvidence(token: String?, edition: String, href: String): ReadingEvidence =
        withEdition(token, edition) { db, user -> confirmedEvidence(db, user, edition, href) }

    suspend fun manageCuratorGrants(owner: String?, update: Pair<String, CuratorGrantUpdate>? = null): List<CuratorGrant> =
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (store.ownerForSession(db, owner) == null) throw ReaderFailure("owner_required")
                requireActiveSource(db)
                if (update == null) listCuratorGrants(db, connection)
                else listOf(setCuratorGrant(db, connection, update.first, update.second.curator, clock.instant().epochSecond))
            }
        }

    suspend fun readEditionEnrichments(token: String?, edition: String): EnrichmentProjection =
        withEdition(token, edition) { db, user -> readEnrichments(db, user, edition) }

    suspend fun editEditionEnrichment(
        token: String?, edition: String, fieldKey: String, request: EnrichmentEditRequest,
    ): EnrichmentField = withEdition(token, edition) { db, user ->
        editEnrichmentField(db, user, edition, fieldKey, request, clock.instant().epochSecond)
    }

    suspend fun exportEditionEnrichments(token: String?, request: MetadataExportRequest): ByteArray =
        withEdition(token, request.editionId) { db, user -> exportEnrichmentBundle(db, user, request) }

    suspend fun importEditionEnrichments(
        token: String?, zipBytes: ByteArray, audience: String, dryRun: Boolean, operationId: String?,
    ): MetadataImportSummary {
        val grant = grant(token)
        // Check reader session is current and verify access if the bundle matches a prepared edition.
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                importEnrichmentBundle(db, grant.id, zipBytes, audience, dryRun, operationId, clock.instant().epochSecond)
            }
        }
    }

    suspend fun createMetadataBatchForReader(
        token: String?, request: CreateMetadataBatchRequest, registry: ProviderRegistry,
    ): MetadataBatchStatus {
        val grant = grant(token)
        val chosen = registry.resolve(request.providerId, request.remoteConsent)
        if (chosen !is LocalReadingProvider) throw ReaderFailure("provider_unavailable")
        for (item in request.items.distinctBy { it.seriesId }) {
            withBook(grant, item.seriesId) { _, _, _, account ->
                if (!account.canDownload) throw ReaderFailure("download_denied")
            }
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                if (!canUseProvider(db, grant.id, chosen.profile)) throw ReaderFailure("provider_grant_required")
                createMetadataBatch(db, grant.id, request, chosen.profile, clock.instant().epochSecond)
            }
        }
    }

    suspend fun listMetadataBatchesForReader(token: String?): MetadataBatchList {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                listMetadataBatches(db, grant.id)
            }
        }
    }

    suspend fun readMetadataBatchForReader(token: String?, batchId: String): MetadataBatchStatus {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                getMetadataBatch(db, grant.id, batchId)
            }
        }
    }

    suspend fun readMetadataJobForReader(token: String?, jobId: String): MetadataJobSummary {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                getMetadataJob(db, grant.id, jobId)
            }
        }
    }

    suspend fun cancelMetadataJobForReader(token: String?, jobId: String): MetadataJobSummary {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                cancelMetadataJob(db, grant.id, jobId, clock.instant().epochSecond)
            }
        }
    }

    suspend fun retryMetadataJobForReader(token: String?, jobId: String): MetadataJobSummary {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                retryMetadataJob(db, grant.id, jobId, clock.instant().epochSecond)
            }
        }
    }

    suspend fun createMetadataScheduleForReader(
        token: String?, request: CreateMetadataScheduleRequest, registry: ProviderRegistry,
    ): MetadataScheduleView {
        val grant = grant(token)
        val chosen = registry.resolve(request.providerId, request.remoteConsent)
        if (chosen !is LocalReadingProvider) throw ReaderFailure("provider_unavailable")
        for (item in request.items.distinctBy { it.seriesId }) {
            withBook(grant, item.seriesId) { _, _, _, account ->
                if (!account.canDownload) throw ReaderFailure("download_denied")
            }
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                if (!canUseProvider(db, grant.id, chosen.profile, scheduled = true)) {
                    throw ReaderFailure("study_schedule_grant_required")
                }
                createMetadataSchedule(db, grant.id, request, chosen.profile, clock.instant().epochSecond)
            }
        }
    }

    suspend fun listMetadataSchedulesForReader(token: String?): List<MetadataScheduleView> {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                listMetadataSchedules(db, grant.id)
            }
        }
    }

    suspend fun readMetadataScheduleForReader(token: String?, scheduleId: String): MetadataScheduleView {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                getMetadataSchedule(db, grant.id, scheduleId)
            }
        }
    }

    suspend fun updateMetadataScheduleForReader(
        token: String?, scheduleId: String, update: UpdateMetadataScheduleRequest,
    ): MetadataScheduleView {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val schedule = getMetadataSchedule(db, grant.id, scheduleId)
                if (update.paused == false) requireStudyGrant(db, grant.id, schedule.providerProfile, scheduled = true)
                updateMetadataSchedule(db, grant.id, scheduleId, update, clock.instant().epochSecond)
            }
        }
    }

    suspend fun deleteMetadataScheduleForReader(token: String?, scheduleId: String): DeletedScheduleView {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                deleteMetadataSchedule(db, grant.id, scheduleId)
            }
        }
    }

    suspend fun runMetadataJobWork(job: ClaimedMetadataJob, registry: ProviderRegistry) {
        val now = clock.instant().epochSecond
        val chosen = registry.byProfile(job.providerProfile)
        if (chosen !is LocalReadingProvider) {
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job, "blocked", 0, 1, "provider_not_found", now) }
            }
            return
        }
        val grant = try {
            grantForSchedule(job.principalId)
        } catch (failure: ReaderFailure) {
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job, "blocked", 0, 1, failure.reason, now) }
            }
            return
        }
        var completed = 0
        var total = 1
        try {
            fun validate(db: Connection, claim: ClaimedMetadataJob = job) {
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                requireMetadataJobAccess(db, claim, clock.instant().epochSecond)
            }
            val choice = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    validate(db)
                    Intelligence.resolve(db, grant.id, job.seriesId, "chapter_summary", listOf(chosen), chosen.choiceId)
                        ?: throw ReaderFailure("provider_grant_required")
                }
            }
            val copy = prepareForGrant(grant, job.seriesId)
            val bound = withContext(Dispatchers.IO) {
                store.transaction { db ->
                    validate(db)
                    requireChoice(db, grant, job.seriesId, choice)
                    bindMetadataJobEdition(db, job, copy.editionId, copy.sourceSha256, clock.instant().epochSecond)
                }
            }
            if (!bound) return
            val claim = job.copy(editionId = copy.editionId, pinnedSourceSha256 = copy.sourceSha256)

            val resources = withContext(Dispatchers.IO) {
                store.dataSource.connection.use { db ->
                    db.prepareStatement("""
                        SELECT b.href, min(b.spine_index), r.text
                        FROM reading_block b
                        JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
                        WHERE b.edition_id=?
                        GROUP BY b.href
                        ORDER BY min(b.spine_index)
                        LIMIT 24
                    """).use {
                        it.setString(1, copy.editionId)
                        it.executeQuery().use { rs ->
                            buildList {
                                while (rs.next()) {
                                    val text = rs.getString(3)
                                    if (text.isBlank()) continue
                                    val end = text.length.coerceAtMost(800)
                                    val safe = if (wordperch.reader.validOffsets(text, 0, end)) end else end - 1
                                    if (safe >= 12) add(Triple(rs.getString(1), rs.getInt(2), text.substring(0, safe)))
                                }
                            }
                        }
                    }
                }
            }
            if (resources.isEmpty()) {
                withContext(Dispatchers.IO) {
                    store.transaction { db -> finishMetadataJob(db, job, "failed", 0, 1, "empty_edition", clock.instant().epochSecond) }
                }
                return
            }

            total = resources.size
            // One background task for the whole book, whose chapters are its steps (#212): Activity and Admin show it,
            // and the owner's Stop ends the run between or during chapters.
            store.aiTasks.run(null, job.id, AiTaskKind.PREPARE_BOOKS, "Chapter summaries", AiTaskOrigin.BACKGROUND,
                book = job.seriesId) { task ->
            for ((href, spineIndex, slice) in resources) {
                task.step(AiStepKind.READING, "Summarizing chapter ${completed + 1} of $total")
                fun validateChapter(db: Connection) {
                    validate(db, claim)
                    if (newestEdition(db, job.seriesId) != copy.editionId ||
                        spineIndexForHref(db, copy.editionId, href) != spineIndex ||
                        !evidenceText(db, copy.editionId, href).startsWith(slice))
                        throw ReaderFailure("source_changed_reselect")
                }
                val publication = Publication<ChapterSummaryOutput>(copy.editionId) { db, generated ->
                    publishEnrichmentRevision(
                        db = db,
                        edition = copy.editionId,
                        audience = job.visibility,
                        ownerPrincipal = grant.id,
                        fieldKey = "chapter/${href.lowercase().replace(Regex("[^a-z0-9_./-]"), "_")}/summary",
                        origin = "generated",
                        valueText = generated.summary,
                        quote = generated.quote,
                        quoteHref = generated.href,
                        quoteStart = generated.start,
                        quoteEnd = generated.end,
                        maxInputSpineIndex = spineIndex,
                        maxInputHref = href,
                        maxInputEndUtf16 = slice.length,
                        language = job.language,
                        recipe = job.recipe,
                        providerProfile = chosen.profile,
                        protected = false,
                        editorPrincipal = grant.id,
                        now = clock.instant().epochSecond,
                    )
                    commitMetadataStage(db, claim, completed + 1, total, clock.instant().epochSecond)
                }
                // Re-entering this attempt cannot dispatch the same stage twice. An explicit retry
                // receives a new fence. Keep the worker's actual fence out of the activity response.
                val operation = UUID.nameUUIDFromBytes("chapter:${claim.fence}:$completed".encodeToByteArray()).toString()
                runLocal(grant, job.seriesId, "chapter_summary", choice, ::validateChapter, operation,
                    publication = publication) { run ->
                    ContractTasks.chapterSummary(href, slice, job.language, "local_provider_unavailable", run)
                }
                completed++
            }
            }
        } catch (failure: ReaderFailure) {
            if (failure.reason == "intelligence_conflict") return
            val state = when (failure.reason) {
                "provider_grant_required", "study_schedule_grant_required", "curator_grant_required",
                "download_denied", "source_changed_reselect" -> "blocked"
                else -> if (completed > 0) "partial" else "failed"
            }
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job, state, completed, total, failure.reason, clock.instant().epochSecond) }
            }
        } catch (_: LibraryFailure) {
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job,
                    if (completed > 0) "partial" else "failed", completed, total, "library_unavailable", clock.instant().epochSecond) }
            }
        }
    }

    private suspend fun <T> withEdition(token: String?, edition: String, action: (Connection, String) -> T): T =
        withEdition(grant(token), edition, action)

    private suspend fun <T> withEdition(grant: Grant, edition: String, action: (Connection, String) -> T): T =
        withNamedEdition(grant, edition) { db, user, _ -> action(db, user) }

    private suspend fun <T> withNamedEdition(grant: Grant, edition: String, action: (Connection, String, String) -> T): T =
        withCheckedEdition(grant, edition, live = false) { db, user, title, _ -> action(db, user, title) }

    /** Kavita's live position in [book], read while its access is checked; null when it has none or can't be reached. */
    private suspend fun kavitaLiveIn(source: BookSource, book: String): ProgressLocator? = try {
        if (!source.own) null else withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> Copies.of(db, connection, book)?.chapter }?.takeIf { c -> c != WHOLE_SERIES }
                ?: catalog.book(book)?.upstreamChapter?.takeIf { it != WHOLE_SERIES }
        }?.let { c -> source.provider.progress(source.link, c) }
    } catch (e: CancellationException) { throw e } catch (_: Exception) { null }

    /**
     * Runs [action] on [edition] once the reader may read its book. With [live], Kavita's live place in the book is asked for
     * in that same check and reaches [action] (null when it has none or the library is down).
     */
    private suspend fun <T> withCheckedEdition(
        grant: Grant, edition: String, live: Boolean, action: (Connection, String, String, ProgressLocator?) -> T,
    ): T {
        val id = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
                    it.setString(1, edition)
                    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
                }
            }
        } ?: throw ReaderFailure("book_not_found")
        val (title, extra) = try {
            withReadableBook(grant, id) { source, row, _, _ -> row.name to (if (live) kavitaLiveIn(source, id) else null) }
        } catch (e: LibraryFailure) {
            // The library can't be reached: a book the reader may still read offline reads from its kept copy.
            if (e.reason !in OfflineCopies.DOWN) throw e
            (offlineTitle(grant, id) ?: throw e) to (null as ProgressLocator?)
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                action(db, grant.id, title, extra)
            }
        }
    }

    private suspend fun <T> withBook(token: String?, id: String, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T =
        withBook(grant(token), id, action = action)

    /**
     * Runs [action] with the library that holds the book. A book another reader lent this one is read through the
     * lender's access (#100); any other through [ownBook].
     */
    private suspend fun <T> withBook(grant: Grant, id: String, order: Boolean = false, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T {
        val loan = withContext(Dispatchers.IO) { store.transaction { db -> Loans.open(db, grant.id, id, clock.instant().epochSecond) } }
        return if (loan == null) ownBook(grant, id, order, action) else withLoan(grant, loan, action)
    }

    /**
     * Runs [action] for a book [grant]'s reader borrowed, through the lender's own access: the borrower never holds the
     * lender's key. The borrower's age limit still applies. When the lender can no longer open the book, the loan ends.
     */
    private suspend fun <T> withLoan(grant: Grant, loan: Loans.Loan, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T {
        val age = withUpstream(grant) { _, _, account -> account.ageLimit }
        val listed = withContext(Dispatchers.IO) { catalog.book(loan.book) }
        if (listed != null && !catalog.allows(listed, listOf(listed.libraryId), age)) throw ReaderFailure("book_not_found")
        fun lost() = store.transaction { db -> Loans.end(db, loan, "lender_lost_access", clock.instant().epochSecond) }
        val lender = try { grantForSchedule(loan.lender) } catch (e: ReaderFailure) {
            withContext(NonCancellable + Dispatchers.IO) { lost() }
            throw ReaderFailure("book_not_found")
        }
        val result = try {
            ownBook(lender, loan.book) { source, row, label, account ->
                action(BookSource(source.provider, source.link, own = false, loan = loan.id, order = source.order), row, label, account)
            }
        } catch (e: ReaderFailure) {
            if (e.reason == "book_not_found" || e.reason == "download_denied") withContext(NonCancellable + Dispatchers.IO) { lost() }
            throw e
        }
        val active = withContext(Dispatchers.IO) { store.dataSource.connection.use { stillCurrent(it, grant) } }
        if (!active) throw ReaderFailure("sign_in_required")
        return result
    }

    /**
     * Runs [action] with the library that holds the book: this one with the reader's own link, or another library with
     * the owner's. The reader must be allowed that library's section and the book's age rating.
     */
    private suspend fun <T> ownBook(grant: Grant, id: String, order: Boolean = false, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T {
        // A work may have a copy in several libraries (#187). The first library in the owner's order is tried, and the
        // next only when this reader can't open the book there: one round trip in the usual case.
        val copies = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db -> (listOf(connection) + members.map { it.connection }).mapNotNull { Copies.of(db, it, id) } }
        }
        if (copies.isEmpty()) throw ReaderFailure("book_not_found")
        for ((index, copy) in copies.withIndex()) {
            try {
                return ownCopy(grant, id, copy, order, action)
            } catch (hidden: CopyHidden) {
                if (index == copies.lastIndex) throw ReaderFailure("book_not_found")
            }
        }
        throw ReaderFailure("book_not_found")
    }

    /** This reader can't open the book through this copy's library; another library's copy may still do. */
    private class CopyHidden : Exception(null, null, false, false)

    private suspend fun <T> ownCopy(grant: Grant, id: String, copy: LibraryCopy, order: Boolean, action: suspend (BookSource, UpstreamSeries, String, LinkedAccount) -> T): T {
        val (upstreamId, chapter) = copy.series to copy.chapter
        val member = members.firstOrNull { it.connection == copy.connection }
        val listed = withContext(Dispatchers.IO) { catalog.bookByCopy(id, copy.id) ?: catalog.book(id) }
        val result = try { coroutineScope {
            // The series, and with [order] its files, are asked for alongside the reader's account (#77): one round trip,
            // not three. Their answers are read only once the account is confirmed.
            val link = member?.link ?: ReaderLink(keyOf(grant))
            val from = member?.provider ?: provider
            val detail = async { runCatching { from.seriesDetail(link, upstreamId) } }
            val files = if (order) async { runCatching { from.readingOrder(link, upstreamId) } } else null
            withUpstream(grant) { key, libraries, account ->
                val source = member?.let { BookSource(it.provider, memberLink(grant.id, it) ?: throw CopyHidden(), own = false, order = files) }
                    ?: BookSource(provider, ReaderLink(key), own = true, order = files)
                val row = try {
                    detail.await().getOrThrow().upstream()
                } catch (error: LibraryFailure) {
                    // Some item-level access checks return 401 even for a valid current key.
                    if (error.reason in setOf("upstream_key_rejected", "upstream_access_denied", "upstream_not_found")) throw CopyHidden()
                    throw error
                }
                val label = libraries[ids.qualify(copy.connection, row.libraryId)] ?: throw CopyHidden()
                // The catalog knows each book's own title and age rating; Kavita's series name is the whole series'.
                if (listed != null && !catalog.allows(listed, libraries.keys, account.ageLimit)) throw CopyHidden()
                val book = if (chapter != WHOLE_SERIES) row.copy(name = listed?.title ?: row.name, chapter = chapter) else row.copy(name = listed?.title ?: row.name)
                action(source, book, label, account)
            }.also { files?.cancel() }
        } } catch (error: LibraryFailure) {
            if (error.reason == "upstream_not_found") throw CopyHidden()
            throw error
        }
        val active = withContext(Dispatchers.IO) { store.dataSource.connection.use { stillCurrent(it, grant) } }
        if (!active) throw ReaderFailure("sign_in_required")
        return result
    }

    private suspend fun <T> withUpstream(grant: Grant, action: suspend (String, Map<String, String>, LinkedAccount) -> T): T {
        val key = keyOf(grant)
        val link = ReaderLink(key)
        try {
            // The account and its libraries are asked for at once (#77): one round trip to Kavita, not two. The
            // libraries' answer is used only once the account is confirmed, and the account's failure is the one reported.
            val (account, listed) = coroutineScope {
                val sections = async { runCatching { provider.libraries(link) } }
                val account = try { provider.account(link) } catch (e: Throwable) { sections.cancel(); throw e }
                account to sections.await()
            }
            if (upstreamId(account.id) != grant.upstreamId) throw LibraryFailure(LibraryFailure.KEY_REJECTED)
            val created = account.createdAt
            if (grant.created != null && grant.created != created) throw ReaderFailure("upstream_identity_changed")
            if (grant.created == null) withContext(Dispatchers.IO) {
                store.transaction { db ->
                    if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                    db.prepareStatement("""
                        UPDATE library_reader SET upstream_created_utc=?
                        WHERE id=? AND (upstream_created_utc IS NULL OR upstream_created_utc=?)
                    """).use {
                        it.setString(1, created)
                        it.setString(2, grant.id)
                        it.setString(3, created)
                        if (it.executeUpdate() != 1) throw ReaderFailure("upstream_identity_changed")
                    }
                }
            }
            // The owner can narrow what the Kavita account allows: fewer libraries, or no downloads.
            val permissions = withContext(Dispatchers.IO) { store.dataSource.connection.use { ReaderPermissionStore.read(it, grant.id) } }
            val own = listed.getOrThrow().associate { ids.qualify(connection, upstreamId(it.id)) to it.name }
            // Another library shows what the reader's own account there sees, where readers link one, or else every
            // section the owner's link sees. The owner's permissions narrow both.
            val links = memberLinks(grant.id)
            val libraries = permissions.narrow(own + sharedSections(grant.id, links)).let { all ->
                // A reader's API key may be limited to some of their libraries (#149).
                grant.keyLibraries?.let { chosen -> all.filterKeys { it in chosen } } ?: all
            }
            // The catalog holds one age rating per book, not one per library, so the strictest of the reader's limits,
            // here and on every library where they linked their own account, applies to all they browse.
            val age = members.filter { it.readerAccounts && links[it.connection] != null }
                .fold(account.ageLimit) { limit, member -> stricter(limit, memberAges["${member.connection}/${grant.id}"]?.limit) }
            val allowed = (if (permissions.download) account else account.copy(canDownload = false)).copy(ageLimit = age)
            // Every signed-in request keeps the reader's catalogs fresh; the syncs themselves run in the background.
            val scopes = ids.byConnection(libraries.keys)
            scopes[connection]?.let { catalog.refresh(grant.id, key, it, (account.ageLimit?.rating ?: 0) > 0) }
            for (member in members) {
                val scope = scopes[member.connection] ?: continue
                val memberLink = links[member.connection] ?: continue
                // A reader's own account may see less than another's, so their sync mustn't drop what it doesn't see.
                // A new account may see sections the last sync didn't, so it reads the library again at once.
                val fresh = if (relinked.remove("${member.connection}/${grant.id}")) 0L else 15 * 60L
                memberCatalogs.getValue(member.connection).refresh(grant.id, memberLink.secret, scope, member.readerAccounts, fresh)
            }
            return action(key, libraries, allowed)
        } catch (reason: LibraryFailure) {
            if (reason.reason == "upstream_key_rejected") withContext(Dispatchers.IO) {
                store.transaction { db ->
                    // A response from an old key must not suspend a newer link.
                    db.prepareStatement("UPDATE library_reader SET active=0 WHERE id=? AND key_ciphertext=?").use {
                        it.setString(1, grant.id)
                        it.setBytes(2, grant.fence)
                        if (it.executeUpdate() == 1) {
                            db.prepareStatement("DELETE FROM reader_session WHERE reader_id=?").use { sessions ->
                                sessions.setString(1, grant.id)
                                sessions.executeUpdate()
                            }
                            vault.needsRelink(db, grant.id, VaultSlot.KAVITA)
                        }
                    }
                }
            }
            throw reason
        }
    }

    private fun stillCurrent(db: Connection, grant: Grant): Boolean = db.prepareStatement("""
        SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
        WHERE r.id=? AND r.active=1 AND r.key_ciphertext=? AND a.connection_id=? AND
        (? IS NULL OR EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.verifier=? AND s.expiry>?)) AND
        (? IS NULL OR EXISTS(SELECT 1 FROM display_device d WHERE d.principal_id=r.id AND d.verifier=? AND d.expires_at>?))
    """).use {
        it.setString(1, grant.id)
        it.setBytes(2, grant.fence)
        it.setString(3, connection)
        it.setBytes(4, grant.sessionVerifier)
        it.setBytes(5, grant.sessionVerifier)
        it.setLong(6, clock.instant().epochSecond)
        it.setBytes(7, grant.displayVerifier)
        it.setBytes(8, grant.displayVerifier)
        it.setLong(9, clock.instant().epochSecond)
        it.executeQuery().use { rows -> rows.next() }
    }

    /**
     * The WordPerch ID for a Kavita series listed live, before the catalog has read its books: the series' only book,
     * or when the catalog already split it into books, the first of them.
     */
    private fun seriesId(db: Connection, upstreamId: String): String =
        (Copies.firstOf(db, connection, upstreamId) ?: Copies.findOrCreate(db, connection, upstreamId, WHOLE_SERIES, clock)).work

    suspend fun signOut(token: String?) {
        if (token == null) return
        withContext(Dispatchers.IO) {
            val hash = verifier(token)
            val reader = store.transaction { db ->
                db.prepareStatement("DELETE FROM reader_session WHERE verifier=? RETURNING reader_id").use {
                    it.setBytes(1, hash)
                    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
                }
            }
            if (reader != null) studyOperations.invalidate(reader, session = studyOperations.seal(
                reader, "reader", Base64.getEncoder().encodeToString(hash)))
        }
    }

    private suspend fun grant(token: String?): Grant {
        if (token != null && wordperch.server.keys.ApiKeys.TOKEN.matches(token)) return keyGrant(token)
        if (token == null || !Regex("[A-Za-z0-9_-]{43}").matches(token)) throw ReaderFailure("sign_in_required")
        return grantForDigest(verifier(token))
    }

    private suspend fun grantForDigest(digest: ByteArray): Grant =
        withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("""
                    SELECT r.id,r.upstream_id,r.name,r.key_ciphertext,r.upstream_created_utc,r.key_in_vault
                    FROM library_reader r JOIN reader_session s ON s.reader_id=r.id
                    JOIN library_active_source a ON a.connection_id=r.connection_id
                    WHERE s.verifier=? AND s.expiry>? AND r.active=1 AND a.connection_id=?
                """).use {
                    it.setBytes(1, digest)
                    it.setLong(2, clock.instant().epochSecond)
                    it.setString(3, connection)
                    it.executeQuery().use { rows ->
                        if (!rows.next()) throw ReaderFailure("sign_in_required")
                        Grant(rows.getString(1), rows.getString(2), rows.getString(3), rows.getBytes(4), digest, rows.getString(5),
                            inVault = rows.getInt(6) == 1)
                    }
                }.also { renewReaderSession(db, digest, clock.instant().epochSecond) }
            }
        }

    /** A reader's script key (#149): the reader as a background task sees them, within the key's libraries. */
    private suspend fun keyGrant(token: String): Grant {
        val access = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                wordperch.server.keys.ApiKeys.authenticate(db, token, connection, clock.instant().epochSecond, touch = false)
            }
        }
        val principal = access?.principal ?: throw ReaderFailure("sign_in_required")
        return grantForSchedule(principal).copy(keyLibraries = access.libraries)
    }

    private fun scope(id: String, upstreamId: String) = "$connection/$id/$upstreamId".encodeToByteArray()

    private suspend fun grantForSchedule(reader: String): Grant = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT r.id,r.upstream_id,r.name,r.key_ciphertext,r.upstream_created_utc,r.key_in_vault FROM library_reader r
                JOIN library_active_source a ON a.connection_id=r.connection_id
                WHERE r.id=? AND r.active=1 AND a.connection_id=?
            """).use {
                it.setString(1, reader)
                it.setString(2, connection)
                it.executeQuery().use { rows ->
                    if (!rows.next()) throw ReaderFailure("sign_in_required")
                    Grant(rows.getString(1), rows.getString(2), rows.getString(3), rows.getBytes(4), null, rows.getString(5),
                        inVault = rows.getInt(6) == 1)
                }
            }
        }
    }

    private fun requireActiveSource(db: Connection) {
        if (!sourceIsActive(db, connection)) throw ReaderFailure("source_changed")
    }

    private data class ExistingReader(val id: String, val created: String?, val fence: ByteArray, val inVault: Boolean)
    private data class Grant(
        val id: String, val upstreamId: String, val name: String, val fence: ByteArray, val sessionVerifier: ByteArray?, val created: String?,
        val displayVerifier: ByteArray? = null,
        /** A reading app proved by one of the reader's app passwords (#129), not a session or a paired display. */
        val app: Boolean = false,
        /** The key is in the reader's vault and [fence] is a link generation; otherwise [fence] is the sealed key. */
        val inVault: Boolean = false,
        /** The libraries a reader's API key is limited to (#149); null for every library the reader may see. */
        val keyLibraries: Set<String>? = null,
    ) {
        val session: ByteArray get() = checkNotNull(sessionVerifier)
    }

    // ---- Reading apps over OPDS (#129): the reader's own views and checks, for an app one of their passwords proved ----

    /** The reader an app password belongs to, when it is valid, unrevoked and its reader active in this library. */
    suspend fun appAccess(login: String, secret: String): AppAccess? = withContext(Dispatchers.IO) {
        store.transaction { db -> ReadingApps.authenticate(db, login, secret, connection, clock.instant().epochSecond) }
    }

    /** Records a reading app's download against the password that asked for it. */
    suspend fun appDownloaded(access: AppAccess, book: String, title: String) = withContext(Dispatchers.IO) {
        store.transaction { db -> ReadingApps.logDownload(db, access, book, title, clock.instant().epochSecond) }
    }

    /** The reader [principal], for a request whose app password was just checked. Sessions and displays play no part. */
    private suspend fun appGrant(principal: String): Grant = grantForSchedule(principal).copy(app = true)

    suspend fun appShelf(principal: String, ask: ShelfAsk, cursor: String?): Shelf {
        val grant = appGrant(principal)
        return catalogShelf(grant, ask, cursor, "") ?: liveShelf(grant, ask, cursor, "")
    }
    suspend fun appSeries(principal: String): SeriesGroups = seriesFor(appGrant(principal))
    suspend fun appSeriesDetail(principal: String, id: String): SeriesDetail = seriesDetailFor(appGrant(principal), id)
    suspend fun appAuthors(principal: String): Authors = authorsFor(appGrant(principal))
    suspend fun appAuthorDetail(principal: String, id: String): AuthorDetail = authorDetailFor(appGrant(principal), id)
    suspend fun appSearch(principal: String, query: String): SearchResults = searchFor(appGrant(principal), query)
    suspend fun appCover(principal: String, id: String): Cover = withBook(appGrant(principal), id) { key, row, _, _ -> coverOf(key, row) }

    /** The book's original EPUB and title, with the same download checks as preparing it to read. */
    suspend fun appOriginal(principal: String, id: String): Pair<OriginalEpub, String> {
        val grant = appGrant(principal)
        val copy = prepareForGrant(grant, id)
        return originalFor(grant, copy.editionId) to copy.title
    }

    // ---- AI agents over MCP (#109): the reader's own views and checks, for an agent one of their tokens proved ----

    /** The reader an agent token belongs to, when it is valid, unrevoked and its reader active in this library. */
    suspend fun agentAccess(token: String): AgentAccess? = withContext(Dispatchers.IO) {
        store.transaction { db -> AgentTokens.authenticate(db, token, connection, clock.instant().epochSecond) }
    }

    suspend fun agentSearch(principal: String, query: String): SearchResults = searchFor(appGrant(principal), query)
    suspend fun agentShelf(principal: String, ask: ShelfAsk, cursor: String?): Shelf = appShelf(principal, ask, cursor)

    /**
     * [book] as the reader's automations name it, or null when they can no longer see it: their libraries, the owner's
     * narrowing and their age limit, as for an agent (#108).
     */
    internal suspend fun automationBook(reader: String, book: String): EventBook? {
        val grant = try { grantForSchedule(reader) } catch (_: ReaderFailure) { return null }
        if (visibleBooks(grant, setOf(book)).isEmpty()) return null
        val listed = withContext(Dispatchers.IO) { catalog.book(book) }
        return EventBook(book, listed?.title ?: "Untitled", listed?.writers.orEmpty().map { it.name })
    }

    /** Which of [books] the reader may still see: their libraries, the owner's narrowing and their age limit. */
    private suspend fun visibleBooks(grant: Grant, books: Set<String>): Set<String> {
        if (books.isEmpty()) return books
        val view = readerView(grant)
        return books.filterTo(mutableSetOf()) { id ->
            val listed = withContext(Dispatchers.IO) { catalog.book(id) }
            if (view.ready && listed != null) catalog.allows(listed, view.libraries.keys, view.age)
            else try { withBook(grant, id) { _, _, _, _ -> true } } catch (_: ReaderFailure) { false }
        }
    }

    /** Whether the reader keeps [book] private from AI. An agent is AI, so it gets none of that book's text or notes. */
    private fun privateFromAi(db: Connection, principal: String, book: String) = Intelligence.privacy(db, principal, book).private

    /**
     * What one chat turn's tools (#215) may work from in [book]: the reader's Ask scope, up to their place and never past
     * it, and how many chapters the book has. Checked on every call, so a book made private from AI, a library the reader
     * lost or the owner turning AI off stops a turn already running.
     */
    suspend fun turnScope(principal: String, book: String): Pair<wordperch.server.assistant.AskScope, Int> {
        val grant = appGrant(principal)
        withBook(grant, book) { _, _, _, _ -> }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                if (!ReaderPermissionStore.read(db, principal).allows(wordperch.server.auth.Permission.INTELLIGENCE))
                    throw ReaderFailure("permission_denied")
                if (privateFromAi(db, principal, book)) throw ReaderFailure("book_private_from_ai")
                val edition = loadEditionSummaries(db, principal, listOf(book))[book]?.editionId ?: throw ReaderFailure("passage_not_read")
                val scope = wordperch.server.assistant.askScope(db, principal, edition, book, confirmedReach(db, principal, edition).place())
                val chapters = db.prepareStatement("SELECT COUNT(*) FROM reading_resource WHERE edition_id=? AND length(text)>=?").use {
                    it.setString(1, edition); it.setInt(2, wordperch.server.display.CHAPTER_MIN_CHARS)
                    it.executeQuery().use { rows -> rows.next(); rows.getInt(1) }
                }
                scope to chapters.coerceAtLeast(1)
            }
        }
    }

    /** A book as an agent sees it: what the reader's book page shows, with how far each section has been read. */
    suspend fun agentBook(principal: String, id: String): AgentBook {
        val grant = appGrant(principal)
        val detail = bookDetail(grant, id, null)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val edition = detail.book.editionId
                val reach = edition?.let { confirmedReach(db, principal, it) }
                val hrefs = edition?.let { sectionHrefs(db, it) }.orEmpty()
                val state = readingStates(db, principal)[id]
                val hidden = privateFromAi(db, principal, id)
                AgentBook(id, detail.book.title, detail.book.author, detail.book.library, detail.series?.name, detail.series?.number,
                    detail.about?.summary, detail.about?.genres.orEmpty(), detail.about?.year, state?.status ?: "unread",
                    state?.percent ?: detail.book.progressPercent, detail.book.chapter, detail.book.chapters, hidden,
                    // Numbered as get_passage reads them: the edition's sections in order.
                    detail.sections.map { s -> AgentSection(hrefs.indexOf(s.href).takeIf { it >= 0 } ?: s.index, s.chapter, s.length,
                        if (hidden) 0 else reach?.prefix(s.href) ?: 0) })
            }
        }
    }

    /** Where the reader is in a book, and how far their confirmed reading reaches: what an agent may quote. */
    suspend fun agentPosition(principal: String, id: String): AgentPosition {
        val book = agentBook(principal, id)
        val reached = book.sections.lastOrNull { it.read > 0 }
        return AgentPosition(book.id, book.title, book.status, book.progressPercent, book.chapter, book.chapters,
            reached?.section, reached?.chapter, book.sections.isNotEmpty() && book.sections.all { it.read >= it.characters })
    }

    /**
     * The reader's notes and highlights: in one book in reading order, or newest first across the books they may still
     * see. [words] keeps only notes with the reader's own words. Books kept private from AI are left out.
     */
    suspend fun agentNotes(principal: String, book: String?, words: Boolean, limit: Int): List<AgentNote> {
        val grant = appGrant(principal)
        if (book != null) withBook(grant, book) { _, _, _, _ -> }
        val notes = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val rows = if (book != null) ReaderNoteStore.forBook(db, principal, book)
                    else ReaderNoteStore.recent(db, principal, (limit * 4).coerceAtMost(400))
                rows.filter { (!words || it.body.isNotBlank()) && !privateFromAi(db, principal, it.bookId) }
            }
        }
        val visible = visibleBooks(grant, notes.mapTo(mutableSetOf()) { it.bookId })
        return notes.filter { it.bookId in visible }.take(limit).map { agentNote(it) }
    }

    suspend fun agentNote(principal: String, id: String): AgentNote {
        val grant = appGrant(principal)
        val note = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                ReaderNoteStore.one(db, principal, id)?.first?.takeIf { !privateFromAi(db, principal, it.bookId) }
            }
        } ?: throw ReaderFailure("note_not_found")
        if (note.bookId !in visibleBooks(grant, setOf(note.bookId))) throw ReaderFailure("note_not_found")
        return agentNote(note)
    }

    private fun agentNote(note: ReaderNote) = AgentNote(note.id, note.bookId, catalog.book(note.bookId)?.title, note.chapter, note.quote,
        note.body, note.createdAt, note.updatedAt)

    /** The reader's study cards (notes they review), soonest due first; [due] keeps only those due now. */
    suspend fun agentStudyCards(principal: String, due: Boolean, limit: Int): List<AgentStudyCard> {
        val grant = appGrant(principal)
        val now = clock.instant().epochSecond
        val cards = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("""
                    SELECT n.id, n.book_id, n.chapter, n.quote, n.body, c.streak, c.due_at FROM ai_card_review c
                    JOIN reader_note n ON n.id=c.note_id AND n.principal_id=c.principal_id
                    WHERE c.principal_id=? AND (? = 0 OR c.due_at<=?) ORDER BY c.due_at, n.id LIMIT ?
                """).use {
                    it.setString(1, principal); it.setInt(2, if (due) 1 else 0); it.setLong(3, now); it.setInt(4, (limit * 4).coerceAtMost(400))
                    it.executeQuery().use { r ->
                        buildList {
                            while (r.next()) add(AgentStudyCard(r.getString(1), r.getString(2), null, r.getInt(3).takeIf { _ -> !r.wasNull() },
                                r.getString(4), r.getString(5), r.getInt(6), r.getLong(7), r.getLong(7) <= now))
                        }
                    }
                }.filter { !privateFromAi(db, principal, it.bookId) }
            }
        }
        val visible = visibleBooks(grant, cards.mapTo(mutableSetOf()) { it.bookId })
        return cards.filter { it.bookId in visible }.take(limit).map { it.copy(bookTitle = catalog.book(it.bookId)?.title) }
    }

    /**
     * A short passage of a book, only from what the reader has read gap-free from the start ([confirmedReach]), at most
     * [AGENT_PASSAGE_CHARS] a call and [AGENT_BOOK_CHARS] a book in a day for each token: a quote, never the book.
     */
    suspend fun agentPassage(access: AgentAccess, book: String, section: Int, offset: Int, length: Int): AgentPassage {
        val grant = appGrant(access.principal)
        val title = withBook(grant, book) { _, row, _, _ -> row.name }
        if (section < 0 || offset < 0 || length !in 1..AGENT_PASSAGE_CHARS) throw ReaderFailure("invalid_passage")
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                if (privateFromAi(db, access.principal, book)) throw ReaderFailure("book_private_from_ai")
                val edition = loadEditionSummaries(db, access.principal, listOf(book))[book]?.editionId ?: throw ReaderFailure("passage_not_read")
                val hrefs = sectionHrefs(db, edition)
                val href = hrefs.getOrNull(section) ?: throw ReaderFailure("invalid_passage")
                val readable = confirmedReach(db, access.principal, edition).prefix(href)
                if (offset >= readable) throw ReaderFailure("passage_not_read")
                val now = clock.instant().epochSecond
                val used = AgentTokens.quoted(db, access.token, book, now - 86_400)
                val allowed = minOf(length, readable - offset, AGENT_BOOK_CHARS - used)
                if (allowed <= 0) throw ReaderFailure("passage_allowance_used")
                val text = evidenceText(db, edition, href)
                var end = (offset + allowed).coerceAtMost(text.length)
                if (end < text.length && end > offset && text[end - 1].isHighSurrogate()) end -= 1
                val quote = text.substring(offset, end)
                AgentTokens.log(db, access, "get_passage", book, "Quoted ${quote.length} characters from $title", quote.length, now)
                AgentPassage(book, title, section, offset, end, quote, end < readable, AGENT_BOOK_CHARS - used - quote.length)
            }
        }
    }

    /** Where [quote] sits in what the reader has read of [book]: the section, start and end. Null when it isn't there. */
    private fun findRead(db: Connection, principal: String, edition: String, quote: String): Triple<String, Int, Int>? {
        val reach = confirmedReach(db, principal, edition)
        for (href in sectionHrefs(db, edition)) {
            val readable = reach.prefix(href)
            if (readable <= 0) continue
            val at = evidenceText(db, edition, href).take(readable).indexOf(quote)
            if (at >= 0) return Triple(href, at, at + quote.length)
        }
        return null
    }

    /**
     * A highlight with the agent's words on a passage the reader has read. Only with a token whose reader allowed
     * changes, and always logged against the token.
     */
    suspend fun agentAddNote(access: AgentAccess, book: String, quote: String, body: String): ReaderNote {
        if (!access.allowChanges) throw ReaderFailure("agent_changes_off")
        val text = quote.trim()
        if (text.length !in 4..1000 || body.length > 4000 || body.isBlank()) throw ReaderFailure("invalid_note")
        val grant = appGrant(access.principal)
        val title = withBook(grant, book) { _, row, _, _ -> row.name }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                if (privateFromAi(db, access.principal, book)) throw ReaderFailure("book_private_from_ai")
                val edition = loadEditionSummaries(db, access.principal, listOf(book))[book]?.editionId ?: throw ReaderFailure("passage_not_read")
                val (href, start, end) = findRead(db, access.principal, edition, text) ?: throw ReaderFailure("passage_not_read")
                val input = ReaderNoteInput(href, start, end, text, body.trim())
                ReaderNoteStore.validate(input)
                val chapter = readingPosition(db, edition, href, start).chapter
                val note = ReaderNoteStore.insert(db, access.principal, book, edition, input.copy(chapter = chapter), clock.instant().epochSecond)
                AgentTokens.log(db, access, "create_note", book, "Added a note in $title", 0, clock.instant().epochSecond)
                note
            }
        }
    }

    /**
     * A bookmark at [quote] in what the reader has read, or at their saved place when [quote] is null. Only with a token
     * whose reader allowed changes, and always logged against the token.
     */
    suspend fun agentAddBookmark(access: AgentAccess, book: String, quote: String?): ReaderBookmark {
        if (!access.allowChanges) throw ReaderFailure("agent_changes_off")
        val grant = appGrant(access.principal)
        val title = withBook(grant, book) { _, row, _, _ -> row.name }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val edition = loadEditionSummaries(db, access.principal, listOf(book))[book]?.editionId ?: throw ReaderFailure("reading_place_required")
                val (href, offset) = if (quote == null) {
                    val place = checkpoint(db, access.principal, edition) ?: throw ReaderFailure("reading_place_required")
                    place.href to place.offset
                } else {
                    val text = quote.trim()
                    if (text.length !in 4..1000) throw ReaderFailure("invalid_bookmark")
                    if (privateFromAi(db, access.principal, book)) throw ReaderFailure("book_private_from_ai")
                    findRead(db, access.principal, edition, text)?.let { it.first to it.second } ?: throw ReaderFailure("passage_not_read")
                }
                val source = evidenceText(db, edition, href)
                val excerpt = source.substring(offset.coerceIn(0, source.length)).trimStart().take(120).trimEnd()
                    .let { if (it.isNotEmpty() && it.last().isHighSurrogate()) it.dropLast(1) else it }.ifEmpty { title }
                val input = ReaderBookmarkInput(href, offset, excerpt)
                ReaderBookmarkStore.validate(input)
                val chapter = readingPosition(db, edition, href, offset).chapter
                val mark = ReaderBookmarkStore.insert(db, access.principal, book, edition, input, chapter, clock.instant().epochSecond)
                AgentTokens.log(db, access, "add_bookmark", book, "Added a bookmark in $title", 0, clock.instant().epochSecond)
                mark
            }
        }
    }

    override fun close() {
        background.coroutineContext[Job]?.cancel()
        homeEditions.close()
        studyOperations.close()
        catalog.close()
        memberCatalogs.values.forEach(Catalog::close)
        provider.close()
        members.forEach { it.provider.close() }
    }

    /** Waits for this reader's running syncs of every library, for tests. */
    internal suspend fun awaitCatalogs(principal: String) {
        catalog.awaitSync(principal)
        memberCatalogs.values.forEach { it.awaitSync(principal) }
    }

    /**
     * The link [principal] reaches [member] with: the owner's, or where readers link their own accounts, theirs, once
     * they have linked it and while the library hasn't refused it.
     */
    private suspend fun memberLink(principal: String, member: MemberLibrary): ReaderLink? {
        if (!member.readerAccounts) return member.link
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val linked = db.prepareStatement("SELECT 1 FROM library_member_account WHERE reader_id=? AND connection_id=?").use {
                    it.setString(1, principal)
                    it.setString(2, member.connection)
                    it.executeQuery().use { rows -> rows.next() }
                }
                if (!linked) null else vault.peek(db, principal, VaultSlot.library(member.connection))?.let { ReaderLink(it.reveal()) }
            }
        }
    }

    /** [memberLink] for every other library, by connection; null where the reader has none. */
    private suspend fun memberLinks(principal: String): Map<String, ReaderLink?> = members.associate { it.connection to memberLink(principal, it) }

    /**
     * The sections of the other libraries as the API writes them, with their names: what [links] see there. A library
     * that can't be reached shows none of its sections until it answers again; the others still do. One that refuses a
     * reader's own key marks it to link again, and shows them nothing until they do.
     */
    private suspend fun sharedSections(principal: String, links: Map<String, ReaderLink?>): Map<String, String> = buildMap {
        val now = clock.millis()
        for (member in members) {
            val link = links[member.connection] ?: continue
            val cacheKey = if (member.readerAccounts) "${member.connection}/$principal" else member.connection
            val cached = memberSections[cacheKey]?.takeIf { now - it.first < 60_000 }?.second
            val sections = cached ?: try {
                if (member.readerAccounts) memberAges[cacheKey] = MemberAge(member.provider.account(link).ageLimit)
                member.provider.libraries(link).associate { ids.qualify(member.connection, upstreamId(it.id)) to it.name }
                    .also { memberSections[cacheKey] = now to it }
            } catch (e: CancellationException) {
                throw e
            } catch (refused: LibraryFailure) {
                if (member.readerAccounts && refused.reason == LibraryFailure.KEY_REJECTED) {
                    memberSections.remove(cacheKey)
                    memberAges.remove(cacheKey)
                    withContext(Dispatchers.IO) { runCatching { vault.needsRelink(principal, VaultSlot.library(member.connection)) } }
                    emptyMap()
                } else memberSections[cacheKey]?.second.orEmpty()
            } catch (_: Exception) {
                memberSections[cacheKey]?.second.orEmpty()
            }
            putAll(sections)
        }
    }

    /** The other libraries whose readers link their own accounts, and where this reader stands with each (#186). */
    suspend fun libraryAccounts(token: String?): List<LibraryAccount> {
        val grant = grant(token)
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                members.filter { it.readerAccounts }.map { member ->
                    val row = db.prepareStatement("SELECT account_name, linked_at FROM library_member_account WHERE reader_id=? AND connection_id=?").use {
                        it.setString(1, grant.id)
                        it.setString(2, member.connection)
                        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) to rows.getLong(2) else null }
                    }
                    val state = row?.let { vault.state(grant.id, VaultSlot.library(member.connection)) }
                    LibraryAccount(member.key, member.name, member.credential,
                        state = when (state) { null -> "not_linked"; "linked" -> "linked"; else -> "needs_relink" },
                        account = row?.first.takeIf { state != null }, linkedAt = row?.second.takeIf { state != null })
                }
            }
        }
    }

    /**
     * Links the reader's own account on the library with [key], or replaces it, once the library accepts [secret]. Its
     * books then show for this reader alone, as that account sees them.
     */
    suspend fun linkLibraryAccount(token: String?, key: String, secret: String): List<LibraryAccount> {
        val grant = grant(token)
        val member = members.firstOrNull { it.key == key && it.readerAccounts } ?: throw ReaderFailure("library_not_found")
        val link = ReaderLink(secret.trim())
        val account = try {
            member.provider.account(link).also { member.provider.libraries(link) }
        } catch (e: CancellationException) {
            throw e
        } catch (refused: LibraryFailure) {
            throw ReaderFailure(if (refused.reason == LibraryFailure.KEY_REJECTED) "invalid_credential" else "library_unreachable")
        } catch (_: Exception) {
            throw ReaderFailure("library_unreachable")
        }
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val name = account.name.trim().take(200).ifEmpty { member.name }
                vault.link(db, grant.id, VaultSlot.library(member.connection), link.secret, label = name)
                db.prepareStatement("""
                    INSERT INTO library_member_account(reader_id, connection_id, upstream_id, account_name, linked_at) VALUES(?, ?, ?, ?, ?)
                    ON CONFLICT(reader_id, connection_id) DO UPDATE SET upstream_id=excluded.upstream_id, account_name=excluded.account_name,
                        linked_at=excluded.linked_at
                """).use {
                    it.setString(1, grant.id)
                    it.setString(2, member.connection)
                    it.setString(3, account.id.take(128))
                    it.setString(4, name)
                    it.setLong(5, clock.instant().epochSecond)
                    it.executeUpdate()
                }
            }
        }
        memberSections.remove("${member.connection}/${grant.id}")
        memberAges.remove("${member.connection}/${grant.id}")
        relinked.add("${member.connection}/${grant.id}")
        return libraryAccounts(token)
    }

    /**
     * Unlinks the reader's account on the library with [key]: its key leaves their vault and its books leave their
     * shelves. Their places and notes in those books stay, and come back if they link again.
     */
    suspend fun unlinkLibraryAccount(token: String?, key: String): List<LibraryAccount> {
        val grant = grant(token)
        if (!Regex("[a-z0-9]{1,16}").matches(key)) throw ReaderFailure("library_not_found")
        val connection = "member-$key"
        val removed = withContext(Dispatchers.IO) {
            store.transaction { db ->
                val row = db.prepareStatement("DELETE FROM library_member_account WHERE reader_id=? AND connection_id=?").use {
                    it.setString(1, grant.id)
                    it.setString(2, connection)
                    it.executeUpdate()
                }
                val handle = vault.handleOf(db, grant.id, VaultSlot.library(connection))
                handle?.let { vault.remove(db, grant.id, it) }
                row > 0 || handle != null
            }
        }
        if (!removed) throw ReaderFailure("library_not_found")
        memberSections.remove("$connection/${grant.id}")
        memberAges.remove("$connection/${grant.id}")
        return libraryAccounts(token)
    }
}

/** The stricter of two age limits; a rating of 0 or less, or none, is no limit. */
internal fun stricter(a: AgeLimit?, b: AgeLimit?): AgeLimit? {
    val first = a?.takeIf { it.rating > 0 }
    val second = b?.takeIf { it.rating > 0 }
    return when {
        first == null -> second ?: a
        second == null -> first
        else -> AgeLimit(minOf(first.rating, second.rating), first.includeUnrated && second.includeUnrated)
    }
}

/**
 * Where a reader stands with a library whose readers link their own accounts: its [id] (the library's key), [name],
 * what it calls the key ([credential]), and [state]: "linked", "needs_relink" (the library refused the key) or
 * "not_linked". [account] is the account's name there.
 */
@Serializable internal data class LibraryAccount(
    val id: String, val name: String, val credential: String, val state: String, val account: String? = null, val linkedAt: Long? = null,
)

@Serializable internal data class ReaderProfile(
    val id: String, val name: String, val role: String,
    /** What the owner lets this reader do, so the client can leave out what would be refused. */
    val permissions: ReaderPermissions = ReaderPermissions.ALL,
)
@Serializable internal data class ReaderCapabilities(val canBrowse: Boolean, val canRead: Boolean, val reason: String?)
/** The most book text one agent call returns, and the most one token may quote from one book in a day. */
internal const val AGENT_PASSAGE_CHARS = 2_000
internal const val AGENT_BOOK_CHARS = 12_000

/** A section of a book for an agent: its [characters], and how many of them from the start the reader has read. */
@Serializable internal data class AgentSection(val section: Int, val chapter: Int? = null, val characters: Int, val read: Int)
@Serializable internal data class AgentBook(
    val id: String, val title: String, val author: String? = null, val library: String, val series: String? = null,
    val number: Double? = null, val description: String? = null, val genres: List<String> = emptyList(), val year: Int? = null,
    val status: String, val progressPercent: Int, val chapter: Int? = null, val chapters: Int? = null,
    /** The reader keeps this book private from AI: no passages, notes or changes for agents. */
    val privateFromAi: Boolean = false,
    val sections: List<AgentSection> = emptyList(),
)
@Serializable internal data class AgentPosition(
    val bookId: String, val title: String, val status: String, val progressPercent: Int, val chapter: Int? = null,
    val chapters: Int? = null,
    /** The last section and chapter the reader's confirmed reading reaches into: what an agent may quote up to. */
    val readThroughSection: Int? = null, val readThroughChapter: Int? = null, val readAll: Boolean = false,
)
@Serializable internal data class AgentNote(
    val id: String, val bookId: String, val bookTitle: String? = null, val chapter: Int? = null, val quote: String,
    val note: String, val createdAt: Long, val updatedAt: Long,
)
@Serializable internal data class AgentStudyCard(
    val noteId: String, val bookId: String, val bookTitle: String? = null, val chapter: Int? = null, val quote: String,
    val note: String, val streak: Int, val dueAt: Long, val due: Boolean,
)
@Serializable internal data class AgentPassage(
    val bookId: String, val title: String, val section: Int, val start: Int, val end: Int, val text: String,
    /** More of this section has been read past [end]. */
    val more: Boolean,
    /** Characters this token may still quote from this book in the next day. */
    val allowanceLeft: Int,
)

@Serializable internal data class ShelfBook(
    val id: String, val title: String, val library: String, val author: String? = null, val progressPercent: Int = 0,
    /** The Kavita series the book belongs to when it holds several books, and the book's number in it. */
    val series: String? = null, val seriesId: ProviderId? = null, val number: Double? = null,
    val year: Int? = null,
    /** "unread", "reading" or "finished", from WordPerch's reading or the reader's progress in Kavita's own reader. */
    val status: String = "unread",
)
/** How many books the reader sees in each reading state. */
@Serializable internal data class ShelfCounts(val all: Int, val reading: Int, val unread: Int, val finished: Int)
/** A first catalog sync in progress: how many series of the library have been read so far. */
@Serializable internal data class CatalogProgress(val done: Int, val total: Int)
@Serializable internal data class ReadingListSummary(val id: ProviderId, val title: String, val count: Int, val promoted: Boolean = false, val has: Boolean = false)
@Serializable internal data class ReadingLists(val lists: List<ReadingListSummary>)
@Serializable internal data class ReadingListDetail(val id: ProviderId, val title: String, val books: List<ShelfBook>)
@Serializable internal data class ReadingListAdd(val listId: ProviderId? = null, val title: String? = null)
@Serializable internal data class UpNextOrder(val books: List<String>)
@Serializable internal data class SeriesDetail(
    val id: ProviderId, val name: String, val author: String? = null, val authorId: ProviderId? = null, val books: List<ShelfBook>,
    val summary: String? = null, val genres: List<String> = emptyList(), val firstYear: Int? = null, val lastYear: Int? = null,
    /** The book to open next: the one being read, else the first not finished. */
    val next: String? = null, val read: Int = 0,
    /** The whole volume numbers the reader's libraries lack (#136); empty when none, or when the reader hides them. */
    val missing: List<Int> = emptyList(),
)
@Serializable internal data class AuthorDetail(
    val id: ProviderId, val name: String, val books: List<ShelfBook>, val read: Int = 0, val reading: Int = 0, val series: Int = 0,
)
@Serializable internal data class SearchResults(
    val query: String, val top: ShelfBook? = null, val books: List<ShelfBook> = emptyList(),
    val series: List<SeriesGroup> = emptyList(), val authors: List<Author> = emptyList(),
    /** A near spelling that would find something, when nothing matched: "Did you mean …?" */
    val suggestion: String? = null,
    /** People and places met so far in the reader's books, never past their place. */
    val people: List<PersonResult> = emptyList(),
)

/** The people and places met so far in one book (its [scope] ends at the reader's place) whose names hold [q]. */
internal fun peopleMatching(scope: wordperch.server.assistant.AskScope, q: String, bookId: String, title: String): List<PersonResult> =
    wordperch.server.assistant.xrayIndex(scope, "book", null, null, null).entries
        .filter { it.name.contains(q, ignoreCase = true) }
        .map { PersonResult(it.name, it.kind, bookId, title, it.total, it.firstChapter) }

/** A person or place in one of the reader's books, with mentions up to where they are. */
@Serializable internal data class PersonResult(
    val name: String, val kind: String, val bookId: String, val bookTitle: String, val mentions: Int, val firstChapter: Int,
)

/**
 * The name or word in [names] nearest to [query] by spelling (F-04), when it is near enough to be a typo:
 * whole names are tried first ("Dnue" → "Dune"), then single words in them ("lanturn" → "Lantern").
 */
internal fun nearestSpelling(query: String, names: List<String>): String? {
    val q = query.trim().lowercase()
    if (q.length < 3) return null
    fun distance(a: String, b: String): Int {
        // Damerau-Levenshtein (optimal string alignment): a swap of two letters counts as one.
        val d = Array(a.length + 1) { IntArray(b.length + 1) }
        for (i in 0..a.length) d[i][0] = i
        for (j in 0..b.length) d[0][j] = j
        for (i in 1..a.length) for (j in 1..b.length) {
            val cost = if (a[i - 1] == b[j - 1]) 0 else 1
            d[i][j] = minOf(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost)
            if (i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1]) d[i][j] = minOf(d[i][j], d[i - 2][j - 2] + 1)
        }
        return d[a.length][b.length]
    }
    val allowed = when { q.length <= 4 -> 1; q.length <= 8 -> 2; else -> 3 }
    val whole = names.asSequence().map { it.trim() }.filter { it.isNotEmpty() && kotlin.math.abs(it.length - q.length) <= allowed }.distinct()
        .map { it to distance(q, it.lowercase()) }.filter { it.second in 1..allowed }.minByOrNull { it.second }
    if (whole != null) return whole.first
    if (q.contains(' ')) return null
    val words = names.asSequence().flatMap { Regex("[\\p{L}'’]{3,}").findAll(it).map { m -> m.value } }.distinct()
        .filter { kotlin.math.abs(it.length - q.length) <= allowed }
    return words.map { it to distance(q, it.lowercase()) }.filter { it.second in 1..allowed }.minByOrNull { it.second }?.first
}
/** A page of the library; [total] counts every book the reader's library account sees, when the library says. */
@Serializable internal data class Author(
    val id: ProviderId, val name: String, val books: Int? = null, val series: Int? = null,
    /** The ID of one of their books, for a cover beside their name. */
    val cover: String? = null,
    /** Books of theirs the reader finished, and "unread", "reading" or "finished" across them. */
    val read: Int = 0, val status: String = "unread",
)
@Serializable internal data class Authors(val authors: List<Author>)
@Serializable internal data class SeriesGroup(
    val id: ProviderId, val name: String, val books: Int? = null, val author: String? = null,
    /** The book whose cover stands for the series: the one being read, else the first. */
    val cover: String? = null, val firstYear: Int? = null, val lastYear: Int? = null,
    val read: Int = 0, val status: String = "unread",
)
@Serializable internal data class SeriesGroups(val series: List<SeriesGroup>)
@Serializable internal data class Shelf(
    val libraries: List<String>, val books: List<ShelfBook>, val nextCursor: String?, val total: Int? = null,
    val counts: ShelfCounts? = null, val syncing: CatalogProgress? = null,
)
internal class ReaderFailure(val reason: String) : Exception(reason)
/** The longest shelf cursor a client may send back: one carries the last book's place in the order (#77). */
internal const val MAX_CURSOR = 1024
/** What a reader asks of the shelf: a search, one writer's or series' books, a reading state and an order. */
internal data class ShelfAsk(
    val query: String = "", val author: String? = null, val series: String? = null, val status: String = "all", val sort: String = "added",
    /** One of the reader's collections or smart shelves (#135); [sort] "shelf" is its own order. */
    val shelf: String? = null,
    /** The asking device's reading speed, for a smart shelf's length rules. */
    val wpm: Int? = null,
)
/** A prepared book's original file: an EPUB, or a PDF when [pdf] (#124). */
internal data class OriginalEpub(val path: Path, val sha256: String, val pdf: Boolean = false, val title: String? = null, val comic: Comic.Kind? = null,
    /** A KEPUB or FB2, downloaded as it came rather than as the EPUB made from it (#126). */
    val ebook: Ebooks.Format? = null) {
    val contentType: String get() = ebook?.contentType ?: when (comic) {
        Comic.Kind.ZIP -> "application/vnd.comicbook+zip"
        Comic.Kind.SEVEN_ZIP -> "application/x-cb7"
        Comic.Kind.RAR -> "application/vnd.comicbook-rar"
        null -> if (pdf) "application/pdf" else "application/epub+zip"
    }

    /** A file name from the book's title, safe on every system, with the format's own extension. */
    val fileName: String get() =
        (title?.replace(Regex("[^\\p{L}\\p{N} ._'-]"), "")?.replace(Regex("\\s+"), " ")?.trim()?.take(80)?.trim('.', ' ')
            ?.takeIf { it.isNotEmpty() } ?: "book") + (ebook?.extension ?: when (comic) {
            Comic.Kind.ZIP -> ".cbz"
            Comic.Kind.SEVEN_ZIP -> ".cb7"
            Comic.Kind.RAR -> ".cbr"
            null -> if (pdf) ".pdf" else ".epub"
        })
}

/** The issue to read after this one (#125), or null at the end of the series. */
/** The next issue, and the whole numbers before it that the reader's library lacks, which reading on skips (#136). */
@Serializable internal data class NextIssue(val book: ShelfBook?, val skipped: List<Int> = emptyList())

/** How long a series page waits for its library's expected count before showing what it knows (#136). */
internal const val SERIES_TOTAL_WAIT_MS = 2_500L

/** Books in their series' order: by their numbers, 2.5 between 2 and 3, then the library's own order for the rest. */
internal fun inSeriesOrder(rows: List<CatalogBook>): List<CatalogBook> =
    rows.withIndex().sortedWith(compareBy<IndexedValue<CatalogBook>>({ it.value.number == null }, { it.value.number }, { it.index })).map { it.value }

internal fun <T> inSeriesOrder(rows: List<T>, number: (T) -> Double?): List<T> =
    rows.withIndex().sortedWith(compareBy<IndexedValue<T>>({ number(it.value) == null }, { number(it.value) }, { it.index })).map { it.value }

/** An issue number as ComicInfo or a title writes it: "2", "002", "2.5" or "#2"; null for "Annual". */
internal fun issueNumber(text: String?): Double? = text?.trim()?.removePrefix("#")?.trim()?.toDoubleOrNull()?.takeIf { it.isFinite() }

/**
 * Where [book] falls in [series] when its library doesn't say: its number, if its series or title is that series.
 * "Series 2", "Series #2" and "Series 002 (2020)" are issue 2.
 */
internal fun comicIssueNumber(book: CatalogBook, series: String): Double? {
    val name = series.trim().lowercase()
    val inSeries = book.seriesName?.trim()?.lowercase() == name
    val title = book.title.trim()
    val rest = title.takeIf { it.lowercase().startsWith(name) }?.substring(name.length)
    if (!inSeries && rest == null) return null
    book.number?.takeIf { it.isFinite() && it > 0 }?.let { return it }
    return Regex("^\\s*(?:#|no\\.?|vol\\.?|issue)?\\s*(\\d+(?:\\.\\d+)?)", RegexOption.IGNORE_CASE).find(rest ?: title.substringAfterLast(' '))
        ?.groupValues?.get(1)?.toDoubleOrNull()
}

/** A verified book on its way into the database, with the reading text version its format uses. */
private class Staged(
    val digest: String, val title: String, val publication: EpubPublication?, val textVersion: String, val layout: PdfLayout? = null,
    /** The edition already prepared from these same verified bytes, which needs no second reading. */
    val existing: String? = null,
    /** The series' revision in the catalog when its file was fetched, which a later open compares. */
    val revision: String? = null,
    /** The copy checked earlier stood for the book, without fetching its file this time. */
    val reused: Boolean = false,
)

/** A drawn PDF page: no [bytes] when the reader already has the one [tag] names. */
/** A scanned PDF's or comic's page as a chapter: `pdf-page-0001` (#124) or `comic-page-0001` (#125) and on. */
private val scanPage = Regex("pdf-page-\\d{4,}|comic-page-\\d{4,}")
/** A bookmark on a scanned page is this many steps from its top to its bottom. */
internal const val SCAN_PAGE_DEPTH = 10_000

/** The job kind that draws a PDF's pages ahead of the reader (#150); its subject is "<original digest>/<width>". */
internal const val PDF_PAGES_JOB = "pdf_pages"

internal class PageImage(val tag: String, val type: String, val bytes: ByteArray?)

internal const val EPUB_TEXT_VERSION = "wp-epub-text-1"
private val REUSABLE_TEXT_VERSIONS = listOf(EPUB_TEXT_VERSION, wordperch.server.content.KEPUB_TEXT_VERSION, wordperch.server.content.FB2_TEXT_VERSION)

/** How long a book's checked file stands for it without being fetched again while its series is unchanged (#77). */
private const val VERIFIED_SECONDS = 3600L
private const val COPY_CHECK_SECONDS = 10L
internal const val PDF_TEXT_VERSION = "wp-pdf-text-1"

/** What a reading copy's pages are, for the reader: see [wordperch.server.content.ReadingCopy.layout]. */
internal fun layoutName(layout: PdfLayout) = when {
    layout.comic -> "comic"
    layout.text -> "pdf"
    else -> "pdf-scan"
}

/**
 * A session used now ends [Store.READER_SESSION_SECONDS] from now; written at most once a day per session. A session
 * from an identity-provider sign-in lasts only as long as the provider keeps confirming it, so use doesn't extend it.
 */
internal fun renewReaderSession(db: Connection, verifier: ByteArray, now: Long): Boolean =
    db.prepareStatement("""
        UPDATE reader_session SET expiry=? WHERE verifier=? AND expiry>? AND expiry<?
            AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=reader_session.verifier)
    """).use {
        it.setLong(1, now + Store.READER_SESSION_SECONDS)
        it.setBytes(2, verifier)
        it.setLong(3, now)
        it.setLong(4, now + Store.READER_SESSION_SECONDS - 86_400)
        it.executeUpdate() == 1
    }

/** The library holding a book and the link to reach it with. Only the reader's [own] link has their progress. */
/**
 * Where a book is read from. [loan] names the loan when the reader borrowed it from another reader (#100); [order] is the
 * series' reading order, asked for alongside the reader's account when the caller will need it (#77).
 */
internal class BookSource(
    val provider: LibraryProvider, val link: ReaderLink, val own: Boolean, val loan: String? = null,
    val order: kotlinx.coroutines.Deferred<Result<List<wordperch.plugin.api.library.BookRef>>>? = null,
) {
    /** The series' files in reading order: the answer already asked for, or a new request. */
    suspend fun readingOrder(series: String): List<wordperch.plugin.api.library.BookRef> = order?.await()?.getOrThrow() ?: provider.readingOrder(link, series)
}

/** What the operator's voice may talk about: the book's title and the passage on screen, from the server's copy. */
internal class VoicePassageText(val title: String, val text: String) {
    override fun toString() = "VoicePassageText(redacted)"
}

/** About a page of text: the passage on screen and a little before it. */
internal const val VOICE_PASSAGE_CHARS = 4_000
