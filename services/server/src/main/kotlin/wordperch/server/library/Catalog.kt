package wordperch.server.library

import wordperch.reader.ShelfRules
import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.server.library.matching.BookMatching
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.SeriesListing

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import org.slf4j.LoggerFactory
import wordperch.server.install.Store
import wordperch.server.jobs.JobFailure
import wordperch.server.jobs.JobKind
import wordperch.server.jobs.JobRun
import wordperch.server.jobs.Jobs
import java.sql.Connection
import java.sql.ResultSet
import java.time.Clock
import java.util.concurrent.ConcurrentHashMap

/**
 * The reader's libraries as Kavita describes them, kept on this server so lists, series, authors and search answer
 * at once instead of asking Kavita once per book.
 *
 * Kavita keeps the books of a series as chapters of one series. Here each of those books is a book of its own: a
 * WordPerch work in `library_series` with this library's copy of it in `library_copy` (chapter "0" for a series' only
 * book, so IDs from before the catalog still work). A Kavita series with several books is a series. A sync runs with
 * one reader's key: the whole series list each time (one call per 200 series), and the books of each series only when
 * Kavita says the series changed. Rows are shared by every reader of the same Kavita; each query narrows them to the
 * libraries and age rating the asking reader's account allows, so a reader never sees a book their own Kavita account
 * would hide.
 */
internal class Catalog(
    private val store: Store,
    private val library: LibraryProvider,
    private val connection: String,
    private val clock: Clock,
    /** How each library's IDs read in the API; queries answer across every library in it. */
    private val ids: LibraryIds = LibraryIds(connection),
    /**
     * Whether the library's progress is this reader's own. It isn't for a library reached through the owner's link,
     * whose progress would be the owner's.
     */
    private val ownProgress: Boolean = true,
    /**
     * Whether this process syncs the catalogue: from readers' requests and from the job queue. Off when the front door
     * runs catalogue syncs (S7), since two syncs of one reader and library can delete each other's series.
     */
    private val syncs: Boolean = wordperch.server.frontdoor.KotlinRunners.runs(wordperch.server.frontdoor.KotlinRunner.CATALOG_SYNC),
    /**
     * Whether this process runs the syncs readers' requests queue. Off when the front door runs them (S7, S14): a request
     * still queues one, and the front door finds the reader's key itself, so nothing waits here for a run.
     */
    private val runs: Boolean = syncs && wordperch.server.frontdoor.KotlinRunners.runs(wordperch.server.frontdoor.KotlinRunner.CATALOG_SYNC_RUNS),
) : AutoCloseable {
    init {
        // Entries stored before #187 get their checked ISBN-13 once, so new copies can match them.
        fillIsbn13()
    }

    private val log = LoggerFactory.getLogger(Catalog::class.java)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val running = ConcurrentHashMap<String, Job>()
    private val json = Json

    /**
     * The server's job queue (#150). Once it is set, syncs run there: the owner sees each one in Admin → Jobs and can
     * pause or cancel it, and a restart resumes one it interrupted.
     */
    @Volatile var jobs: Jobs? = null
        set(value) {
            field = value
            // Without syncs here, the queue leaves catalogue syncs for the process that runs them.
            if (syncs) value?.kind(CatalogSyncKind.ID) { CatalogSyncKind() }?.catalogs?.put(connection, this)
        }

    /** What a reader's queued sync runs with: their key and libraries, kept only while their job is open. */
    private class SyncInputs(val key: String, val libraries: Set<String>, val restricted: Boolean)
    private val pending = ConcurrentHashMap<String, SyncInputs>()
    /** Readers whose sync is asking the library for their key again (after a restart or a resume). */
    private val wanting = ConcurrentHashMap.newKeySet<String>()

    /**
     * Asks the library for a reader's key and libraries again, for a sync a restart or a resume left without them:
     * the library reaches Kavita for the reader, which calls [refresh] with them.
     */
    @Volatile internal var resolve: (suspend (String) -> Unit)? = null

    private fun subject(principal: String) = "$connection/$principal"

    /** Starts a sync for this reader unless one is running or the last finished within [freshSeconds]. */
    fun refresh(principal: String, key: String, libraries: Set<String>, restricted: Boolean, freshSeconds: Long = 15 * 60) {
        if (!syncs) return
        val queue = jobs
        if (queue != null && runs && (principal in wanting || pending.containsKey(principal))) {
            pending[principal] = SyncInputs(key, libraries, restricted)
            return
        }
        if (!scope.isActive || running[principal]?.isActive == true) return
        val last = syncState(principal)
        val now = clock.instant().epochSecond
        // After an upgrade that reads books differently, the first request syncs at once rather than after the wait.
        val upgraded = formatChecked.add(principal) && outdated()
        if (!upgraded && last?.finishedAt != null && now - last.finishedAt < freshSeconds && last.failure == null) return
        // After a failure, try again only every two minutes, so an unreachable Kavita isn't asked on every request.
        // A sync the owner cancelled waits as long as a finished one would.
        if (last?.failure != null && now - last.startedAt < (if (last.failure == STOPPED_BY_OWNER) freshSeconds else 120)) return
        if (queue != null) {
            // Kept only for a run in this process; another process's run finds the key itself.
            if (runs) pending[principal] = SyncInputs(key, libraries, restricted)
            // A sync already waiting or held back by the owner stays as it is.
            // When the front door runs the syncs, nothing here knows one is under way, as `pending` does above: one
            // that ends between reading its state and this submit would be queued again. While the state said one was
            // under way, a job that finished since holds the next back, checked in the submit's own transaction.
            val underWay = last == null || (last.failure == null && (last.finishedAt == null || last.startedAt > last.finishedAt))
            val unless = if (!runs && !upgraded && underWay && freshSeconds > 0) freshSeconds else null
            queue.submit(CatalogSyncKind.ID, subject(principal), "Sync the library", principal, unlessFinishedWithin = unless)
            return
        }
        // Claimed atomically: two requests at once must not both sync, since each sync removes the series it
        // didn't see itself, and a second one running alongside would remove the first one's.
        val job = scope.launch(start = CoroutineStart.LAZY) {
            try {
                sync(principal, key, libraries, restricted)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // A transport can report an interrupted request as an ordinary I/O failure.
                coroutineContext.ensureActive()
                failed(principal, e)
            } finally {
                running.remove(principal, coroutineContext[Job])
            }
        }
        var claimed = false
        running.compute(principal) { _, current -> if (current?.isActive == true) current else { claimed = true; job } }
        if (claimed) job.start() else job.cancel()
    }

    private val syncing = ConcurrentHashMap<String, Mutex>()

    private val formatChecked = ConcurrentHashMap.newKeySet<String>()

    private fun outdated(): Boolean = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT 1 FROM catalog_series WHERE connection_id=? AND detail_changed_at IS NOT NULL AND detail_changed_at NOT LIKE ? LIMIT 1").use {
            it.setString(1, connection); it.setString(2, "$FORMAT:%"); it.executeQuery().use { r -> r.next() }
        }
    }

    /** Records why a sync stopped; the last finished sync, if any, keeps answering. */
    private fun failed(principal: String, e: Exception): String {
        val reason = (e as? LibraryFailure)?.reason ?: e.javaClass.simpleName
        log.warn("Catalog sync stopped: {}", reason)
        stopped(principal, reason)
        return reason
    }

    private fun stopped(principal: String, reason: String) =
        update(principal) { it.prepareStatement("UPDATE catalog_sync SET failure=? WHERE principal_id=? AND connection_id=? AND (finished_at IS NULL OR started_at > finished_at)").use { s ->
            s.setString(1, reason); s.setString(2, principal); s.setString(3, connection); s.executeUpdate()
        } }

    /** Waits for a running sync, for tests and the first page a reader opens. A sync the owner paused isn't waited for. */
    suspend fun awaitSync(principal: String) {
        jobs?.let { it.await(CatalogSyncKind.ID, subject(principal)); return }
        running[principal]?.join()
    }

    /** Runs a sync from the job queue: with the key its reader's last request left, or one the library finds again. */
    internal suspend fun runJob(job: JobRun) {
        val principal = job.principal ?: throw JobFailure("library_changed")
        try {
            val inputs = pending[principal] ?: run {
                wanting += principal
                try {
                    resolve?.invoke(principal)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ReaderFailure) {
                    throw JobFailure("reader_signed_out", e)
                } catch (e: LibraryFailure) {
                    throw JobFailure(if (e.reason == LibraryFailure.KEY_REJECTED) e.reason else "library_unreachable", e)
                } finally {
                    wanting -= principal
                }
                pending[principal]
            } ?: throw JobFailure("reader_signed_out")
            try {
                sync(principal, inputs.key, inputs.libraries, inputs.restricted) { done, total -> job.progress(done.toLong(), total.toLong()) }
            } catch (e: CancellationException) {
                // Paused, cancelled or the server stopping: readers stop seeing it as under way.
                withContext(NonCancellable + Dispatchers.IO) {
                    runCatching { stopped(principal, if (jobs?.openState(CatalogSyncKind.ID, subject(principal)) == null) STOPPED_BY_OWNER else "paused") }
                }
                throw e
            } catch (e: Exception) {
                currentCoroutineContext().ensureActive()
                val reason = failed(principal, e)
                throw JobFailure(if (reason == LibraryFailure.KEY_REJECTED) reason else "library_unreachable", e)
            }
        } finally {
            pending.remove(principal)
        }
    }

    /**
     * Brings the catalog up to date with what this reader's Kavita account can see in [libraries]. A series this reader
     * no longer sees there is gone from Kavita, unless an age limit ([restricted]) could be hiding it from them.
     */
    suspend fun sync(
        principal: String, key: String, libraries: Set<String>, restricted: Boolean = false,
        progress: suspend (done: Int, total: Int) -> Unit = { _, _ -> },
    ) = syncing.computeIfAbsent(principal) { Mutex() }.withLock { syncNow(principal, key, libraries, restricted, progress) }

    private suspend fun syncNow(principal: String, key: String, libraries: Set<String>, restricted: Boolean, progress: suspend (Int, Int) -> Unit) {
        val generation = clock.millis()
        update(principal) { db ->
            db.prepareStatement("""
                INSERT INTO catalog_sync(principal_id, connection_id, started_at, finished_at, series_total, series_done, failure)
                VALUES(?,?,?,NULL,0,0,NULL)
                ON CONFLICT(principal_id, connection_id) DO UPDATE SET started_at=excluded.started_at,
                    series_done=0, failure=NULL
            """).use { it.setString(1, principal); it.setString(2, connection); it.setLong(3, clock.instant().epochSecond); it.executeUpdate() }
        }
        val link = ReaderLink(key)
        val listed = ArrayList<SeriesListing>()
        var page = 1
        while (true) {
            val (rows, more) = library.catalog(link, PageRequest(page, 200))
            listed += rows
            if (!more || rows.isEmpty() || page >= 500) break
            page++
        }
        val stale = store.transaction { db ->
            val stale = ArrayList<String>()
            val previous = HashMap<String, Triple<String?, String?, Int>>()
            db.prepareStatement("SELECT upstream_id, detail_changed_at, changed_at, book_count FROM catalog_series WHERE connection_id=?").use {
                it.setString(1, connection)
                it.executeQuery().use { r -> while (r.next()) previous[r.getString(1)] = Triple(r.getString(2), r.getString(3), r.getInt(4)) }
            }
            val oldProgress = HashMap<String, Int>()
            db.prepareStatement("SELECT upstream_series, pages_read FROM catalog_progress WHERE principal_id=? AND connection_id=? AND upstream_chapter='0'").use {
                it.setString(1, principal); it.setString(2, connection)
                it.executeQuery().use { r -> while (r.next()) oldProgress[r.getString(1)] = r.getInt(2) }
            }
            val upsert = db.prepareStatement("""
                INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, word_count, seen)
                VALUES(?,?,?,?,?,?,?,?,?)
                ON CONFLICT(connection_id, upstream_id) DO UPDATE SET library_id=excluded.library_id, name=excluded.name,
                    sort_name=excluded.sort_name, added_at=excluded.added_at, changed_at=excluded.changed_at,
                    word_count=excluded.word_count, seen=excluded.seen
            """)
            val progress = db.prepareStatement("""
                INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
                VALUES(?,?,?,'0',?,?)
                ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
                    pages_read=excluded.pages_read, last_read_at=excluded.last_read_at
            """)
            for (row in listed) {
                val id = upstreamId(row.id)
                val name = readerTitle(row.name.trim()).ifBlank { row.name }
                // The provider's revision changes whenever the series' books do; it is kept as it came.
                val changed = row.revision
                upsert.setString(1, connection); upsert.setString(2, id); upsert.setString(3, upstreamId(row.section))
                upsert.setString(4, name); upsert.setString(5, sortKey(readerTitle(row.sortName?.ifBlank { null } ?: name)))
                upsert.setString(6, row.createdAt); upsert.setString(7, changed); upsert.setLong(8, row.wordCount); upsert.setLong(9, generation)
                upsert.addBatch()
                if (ownProgress) {
                    progress.setString(1, principal); progress.setString(2, connection); progress.setString(3, id)
                    progress.setInt(4, row.pagesRead); progress.setString(5, row.lastReadAt?.takeIf { row.pagesRead > 0 })
                    progress.addBatch()
                }
                val before = previous[id]
                // A series with several books is read again when its reading moved, for each book's own progress.
                val moved = ownProgress && (before?.third ?: 0) > 1 && oldProgress[id] != row.pagesRead
                if (before == null || before.first != "$FORMAT:$changed" || moved) stale += id
            }
            upsert.executeBatch(); upsert.close()
            progress.executeBatch(); progress.close()
            stale
        }.also { version.incrementAndGet() }
        update(principal) { db ->
            db.prepareStatement("UPDATE catalog_sync SET series_total=?, series_done=? WHERE principal_id=? AND connection_id=?").use {
                it.setInt(1, listed.size); it.setInt(2, listed.size - stale.size); it.setString(3, principal); it.setString(4, connection); it.executeUpdate()
            }
        }
        progress(listed.size - stale.size, listed.size)
        val byId = listed.associateBy { upstreamId(it.id) }
        val gate = Semaphore(6)
        var done = listed.size - stale.size
        coroutineScope {
            stale.chunked(48).forEach { chunk ->
                chunk.map { id ->
                    async {
                        gate.withPermit {
                            try { id to library.books(link, id) } catch (e: CancellationException) { throw e } catch (e: LibraryFailure) {
                                if (e.reason == "upstream_key_rejected") throw e
                                id to null
                            }
                        }
                    }
                }.awaitAll().forEach { (id, books) ->
                    if (books != null) store.transaction { db -> storeBooks(db, principal, byId.getValue(id), books) }.also { version.incrementAndGet() }
                }
                done += chunk.size
                update(principal) { db ->
                    db.prepareStatement("UPDATE catalog_sync SET series_done=? WHERE principal_id=? AND connection_id=?").use {
                        it.setInt(1, done); it.setString(2, principal); it.setString(3, connection); it.executeUpdate()
                    }
                }
                progress(done, listed.size)
            }
        }
        store.transaction { db ->
            if (!restricted && libraries.isNotEmpty()) db.prepareStatement("""
                DELETE FROM catalog_series WHERE connection_id=? AND seen<? AND library_id IN (${sqlList(libraries)})
                AND NOT EXISTS (SELECT 1 FROM catalog_sync s WHERE s.connection_id=catalog_series.connection_id AND s.principal_id<>? AND (s.finished_at IS NULL OR s.started_at > s.finished_at))
            """).use { it.setString(1, connection); it.setLong(2, generation); it.setString(3, principal); it.executeUpdate() }
            db.prepareStatement("UPDATE catalog_sync SET finished_at=?, series_done=series_total WHERE principal_id=? AND connection_id=?").use {
                it.setLong(1, clock.instant().epochSecond); it.setString(2, principal); it.setString(3, connection); it.executeUpdate()
            }
        }.also { version.incrementAndGet() }
        log.info("Catalog sync finished: {} series, {} read again", listed.size, stale.size)
    }

    private fun storeBooks(db: Connection, principal: String, series: SeriesListing, books: List<BookListing>) {
        val seriesName = readerTitle(series.name.trim()).ifBlank { series.name }
        val seriesId = upstreamId(series.id)
        val single = books.size == 1
        val isbns = books.associate { upstreamId(it.id) to BookMatching.isbn13(it.isbn) }
        val ids = bookIds(db, seriesId, books.map { upstreamId(it.id) }, single) { chapter -> isbns[chapter]?.let { identifiedWork(db, it) } }
        // Books no library listed before are news to readers' automations (#108), except on a library's first sync.
        val known = db.prepareStatement("SELECT 1 FROM catalog_book WHERE book_id=? LIMIT 1").use { st ->
            ids.values.map { it.work }.distinct().filter { work -> st.setString(1, work); st.executeQuery().use { it.next() } }.toSet()
        }
        val firstSync = db.prepareStatement("SELECT NOT EXISTS (SELECT 1 FROM catalog_sync WHERE connection_id=? AND finished_at IS NOT NULL)").use {
            it.setString(1, connection); it.executeQuery().use { r -> r.next() && r.getInt(1) == 1 }
        }
        db.prepareStatement("DELETE FROM catalog_book WHERE connection_id=? AND upstream_series=?").use {
            it.setString(1, connection); it.setString(2, seriesId); it.executeUpdate()
        }
        val insert = db.prepareStatement("""
            INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, position, number, title, sort_title,
                summary, genres, release_year, language, isbn, word_count, pages, age_rating, readable, added_at, copy_id, tags, format, isbn13)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
        """)
        val writer = db.prepareStatement("INSERT OR IGNORE INTO catalog_writer VALUES(?,?,?,?,?,?)")
        val progress = db.prepareStatement("""
            INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at)
            VALUES(?,?,?,?,?,?)
            ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
                pages_read=excluded.pages_read, last_read_at=excluded.last_read_at
        """)
        books.forEachIndexed { index, c ->
            val chapter = upstreamId(c.id)
            val title = if (single) seriesName else listOf(c.titleName, c.volumeName, c.title).firstNotNullOfOrNull { t ->
                t?.trim()?.takeIf { it.any(Char::isLetter) && !it.matches(Regex("(?i)(vol(ume)?\\.?|book|chapter)?\\s*[0-9.]+")) }
            }?.let(::readerTitle)?.let { seriesSuffixFree(it, seriesName) } ?: c.number?.let { "$seriesName ${formatNumber(it)}" } ?: "$seriesName ${index + 1}"
            val chapterKey = if (single) WHOLE_SERIES else chapter
            insert.setString(1, connection); insert.setString(2, seriesId); insert.setString(3, chapterKey); insert.setString(4, ids.getValue(chapter).work)
            insert.setInt(5, index)
            c.number.let { n -> if (n != null) insert.setDouble(6, n) else insert.setNull(6, java.sql.Types.REAL) }
            insert.setString(7, title); insert.setString(8, sortKey(title))
            // A line such as "book by J. K. Rowling" is a tagging stub, not a description.
            insert.setString(9, c.summary?.let(::plainText)?.takeIf { it.length >= 60 })
            insert.setString(10, json.encodeToString(ListSerializer(String.serializer()),
                c.genres.mapNotNull { genreName(it) }.distinctBy { it.lowercase() }.take(6)))
            val year = c.releaseDate?.take(4)?.toIntOrNull()?.takeIf { it in 2..9999 }
            if (year != null) insert.setInt(11, year) else insert.setNull(11, java.sql.Types.INTEGER)
            insert.setString(12, c.language?.trim()?.ifBlank { null })
            insert.setString(13, c.isbn?.trim()?.ifBlank { null })
            insert.setLong(14, c.wordCount); insert.setInt(15, c.pages); insert.setInt(16, c.ageRating)
            insert.setInt(17, if (c.formats.isEmpty() || c.formats.any { it.lowercase() in READABLE_FORMATS }) 1 else 0)
            insert.setString(18, c.createdAt ?: series.createdAt)
            insert.setString(19, ids.getValue(chapter).id)
            insert.setString(20, json.encodeToString(ListSerializer(String.serializer()),
                c.tags.mapNotNull { genreName(it) }.distinctBy { it.lowercase() }.take(12)))
            insert.setString(21, formatOf(c.formats))
            insert.setString(22, isbns[chapter])
            insert.addBatch()
            // A name with no letters is a tagging slip, such as an ISBN in the writer field.
            c.writers.mapNotNull { p -> p.name?.trim()?.takeIf { n -> n.any(Char::isLetter) }?.let { upstreamId(p.id) to it } }.distinctBy { it.first }
                .forEachIndexed { at, (person, name) ->
                    writer.setString(1, connection); writer.setString(2, seriesId); writer.setString(3, chapterKey)
                    writer.setString(4, person); writer.setString(5, name); writer.setInt(6, at); writer.addBatch()
                }
            if (!single && ownProgress) {
                progress.setString(1, principal); progress.setString(2, connection); progress.setString(3, seriesId); progress.setString(4, chapterKey)
                progress.setInt(5, c.pagesRead); progress.setString(6, c.lastReadAt?.takeIf { c.pagesRead > 0 }); progress.addBatch()
            }
        }
        insert.executeBatch(); insert.close()
        writer.executeBatch(); writer.close()
        if (!firstSync) for (work in ids.values.map { it.work }.distinct() - known)
            wordperch.server.automation.Automations.emitToAll(db, wordperch.plugin.api.ReaderEvents.BOOK_ADDED, work, work,
                kotlinx.serialization.json.JsonObject(emptyMap()), clock.instant().epochSecond)
        progress.executeBatch(); progress.close()
        // The writer of most of the series' books, earliest named first on a tie, as the series list shows it.
        val named = books.flatMap { c ->
            c.writers.mapNotNull { p -> p.name?.trim()?.takeIf { n -> n.any(Char::isLetter) }?.let { upstreamId(p.id) to it } }.distinctBy { it.first }
                .mapIndexed { at, (person, name) -> Triple(person, name, at) }
        }
        val author = named.groupBy { it.first }.entries.sortedWith(compareByDescending<Map.Entry<String, List<Triple<String, String, Int>>>> { it.value.size }
            .thenBy { e -> e.value.minOf { it.third } }).firstOrNull()?.value?.first()?.second
        db.prepareStatement("UPDATE catalog_series SET book_count=?, detail_changed_at=? || ':' || changed_at, first_book=?, author=? WHERE connection_id=? AND upstream_id=?").use {
            it.setInt(1, books.size); it.setInt(2, FORMAT); it.setString(3, books.firstOrNull()?.let { b -> ids[upstreamId(b.id)]?.work })
            it.setString(4, author); it.setString(5, connection); it.setString(6, seriesId); it.executeUpdate()
        }
    }

    /**
     * This library's copy of each book in a series, and through it the book's work. A series' only book keeps the
     * series' original copy (chapter [WHOLE_SERIES]). When a series that had one book gains more, that copy moves to the
     * book it always was, so its reading stays with it.
     */
    private fun bookIds(db: Connection, series: String, chapters: List<String>, single: Boolean, identified: (String) -> String? = { null }): Map<String, LibraryCopy> {
        fun find(chapter: String) = Copies.at(db, connection, series, chapter)
        // A copy the library didn't list before joins the work another library has under the same identifier (#187).
        fun create(chapter: String, book: String = chapter) = Copies.findOrCreate(db, connection, series, chapter, clock) { identified(book) }
        // A series listed live before the catalog read it already has a copy, as a work of its own (Library.seriesId).
        // The first time the catalog lists that copy, it joins the identified work too, if nothing refers to its own yet.
        fun adopt(copy: LibraryCopy, book: String): LibraryCopy {
            val listed = db.prepareStatement("SELECT 1 FROM catalog_book WHERE book_id=? LIMIT 1").use {
                it.setString(1, copy.work); it.executeQuery().use { r -> r.next() }
            }
            if (listed) return copy
            val joined = identified(book)?.takeIf { it != copy.work } ?: return copy
            return if (Copies.join(db, copy, joined, clock)) copy.copy(work = joined) else copy
        }
        if (single) return mapOf(chapters.single() to create(WHOLE_SERIES, chapters.single()).let { adopt(it, chapters.single()) })
        find(WHOLE_SERIES)?.let { whole ->
            // Which book the series' only-book copy stood for: the one the catalog had, or before the catalog, the first.
            val was = db.prepareStatement("SELECT c.upstream_chapter FROM catalog_book c WHERE c.copy_id=?").use {
                it.setString(1, whole.id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
            }
            val target = was?.takeIf { it != WHOLE_SERIES && it in chapters } ?: chapters.first().takeIf { was == null || was == WHOLE_SERIES }
            if (target != null && find(target) == null) {
                Copies.moveTo(db, whole.id, target)
                if (was == null) adopt(whole, target)
            }
        }
        return chapters.associateWith { create(it) }
    }

    /**
     * The work a new copy with ISBN-13 [isbn] belongs to (#187): the only work in the catalog with that identifier, when
     * this library holds no copy of it. Within one library nothing is linked, and an identifier two works share decides
     * nothing.
     */
    private fun identifiedWork(db: Connection, isbn: String): String? {
        val works = db.prepareStatement("SELECT DISTINCT book_id FROM catalog_book WHERE isbn13=? LIMIT 2").use {
            it.setString(1, isbn); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }
        val work = works.singleOrNull() ?: return null
        val here = db.prepareStatement("SELECT 1 FROM library_copy WHERE work_id=? AND connection_id=? LIMIT 1").use {
            it.setString(1, work); it.setString(2, connection); it.executeQuery().use { r -> r.next() }
        }
        return work.takeUnless { here }
    }

    /** Fills [isbn13] for entries stored before it existed, so matching sees them too (#187). */
    private fun fillIsbn13() = store.transaction { db ->
        val found = db.prepareStatement("SELECT rowid, isbn FROM catalog_book WHERE isbn13 IS NULL AND isbn IS NOT NULL AND connection_id=?").use {
            it.setString(1, connection)
            it.executeQuery().use { r -> buildList { while (r.next()) BookMatching.isbn13(r.getString(2))?.let { isbn -> add(r.getLong(1) to isbn) } } }
        }
        if (found.isNotEmpty()) db.prepareStatement("UPDATE catalog_book SET isbn13=? WHERE rowid=?").use { st ->
            for ((row, isbn) in found) { st.setString(1, isbn); st.setLong(2, row); st.addBatch() }
            st.executeBatch()
        }
    }

    fun syncState(principal: String): SyncState? = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT started_at, finished_at, series_total, series_done, failure FROM catalog_sync WHERE principal_id=? AND connection_id=?
        """).use {
            it.setString(1, principal); it.setString(2, connection)
            it.executeQuery().use { r ->
                if (!r.next()) null else SyncState(r.getLong(1), r.getLong(2).takeIf { !r.wasNull() }, r.getInt(3), r.getInt(4), r.getString(5))
            }
        }
    }

    /** True once a sync of this reader's has finished: a later one runs over the books it read. */
    fun ready(principal: String): Boolean = syncState(principal)?.let { it.finishedAt != null && it.seriesTotal > 0 } ?: false

    // ---- Queries ----

    private val bookColumns = """
        b.book_id, b.title, b.upstream_series, b.upstream_chapter, b.number, b.position, b.summary, b.genres, b.release_year, b.language,
        b.isbn, b.word_count, b.pages, b.readable, b.added_at, s.name, s.book_count, s.library_id,
        (SELECT group_concat(w.person_id || char(31) || w.name, char(30)) FROM (SELECT person_id, name FROM catalog_writer w
            WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            ORDER BY w.position) w) AS writers, b.connection_id, b.tags
    """

    private fun readBook(r: ResultSet): CatalogBook {
        val from = r.getString(20)
        val writers = r.getString(19)?.split('\u001e')?.mapNotNull { pair ->
            pair.split('\u001f').takeIf { it.size == 2 }?.let { (id, name) -> CatalogPerson(ids.qualify(from, id), name) }
        }.orEmpty()
        val count = r.getInt(17)
        return CatalogBook(
            id = r.getString(1), title = r.getString(2), upstreamSeries = ids.qualify(from, r.getString(3)), upstreamChapter = r.getString(4),
            number = r.getDouble(5).takeIf { !r.wasNull() }, position = r.getInt(6), summary = r.getString(7)?.let { plainText(it) }?.ifBlank { null },
            genres = runCatching { json.decodeFromString(ListSerializer(String.serializer()), r.getString(8)) }.getOrDefault(emptyList())
                .mapNotNull { genreName(it) },
            year = r.getInt(9).takeIf { !r.wasNull() }, language = r.getString(10), isbn = r.getString(11), wordCount = r.getLong(12),
            pages = r.getInt(13), readable = r.getInt(14) == 1, addedAt = r.getString(15),
            seriesName = r.getString(16).takeIf { count > 1 }, seriesBooks = count, libraryId = ids.qualify(from, r.getString(18)), writers = writers,
            connection = from,
            tags = runCatching { json.decodeFromString(ListSerializer(String.serializer()), r.getString(21)) }.getOrDefault(emptyList())
                .mapNotNull { genreName(it) },
        )
    }

    /**
     * The SQL condition for books in [libraries], as the API writes their IDs, within [age]. Each library's sections are
     * matched in that library only, so two libraries' sections with the same ID never stand for each other.
     */
    private fun visible(libraries: Collection<String>, age: AgeLimit?): String {
        val scopes = ids.byConnection(libraries)
        if (scopes.size < 2) return seen(scopes, age, "b", "s")
        // A work with copies in several libraries the reader sees is listed once (#187): through the first of those
        // libraries in the owner's order, or the oldest entry within one.
        val rank = { b: String -> scopes.keys.withIndex().joinToString(" ", "CASE $b.connection_id ", " END") { (i, c) -> "WHEN ${sqlList(listOf(c))} THEN $i" } }
        return "${seen(scopes, age, "b", "s")} AND NOT EXISTS (SELECT 1 FROM catalog_book b2 JOIN catalog_series s2 ON s2.connection_id=b2.connection_id " +
            "AND s2.upstream_id=b2.upstream_series WHERE b2.book_id=b.book_id AND b2.rowid<>b.rowid AND ${seen(scopes, age, "b2", "s2")} " +
            "AND (${rank("b2")} < ${rank("b")} OR (b2.connection_id=b.connection_id AND b2.rowid<b.rowid)))"
    }

    private fun seen(scopes: Map<String, Set<String>>, age: AgeLimit?, b: String, s: String): String {
        val libs = if (scopes.isEmpty()) "0" else scopes.entries.joinToString(" OR ", "(", ")") { (from, sections) ->
            "($b.connection_id=${sqlList(listOf(from))} AND $s.library_id IN (${sqlList(sections)}))"
        }
        val limit = age?.rating?.takeIf { it > 0 } ?: return libs
        return "$libs AND ($b.age_rating BETWEEN 1 AND $limit${if (age.includeUnrated) " OR $b.age_rating <= 0" else ""})"
    }

    /** The ones of [ids] the reader may see: in their libraries and within their age rating. */
    fun visibleBooks(libraries: Collection<String>, age: AgeLimit?, ids: Collection<String>): Set<String> {
        if (ids.isEmpty()) return emptySet()
        return store.dataSource.connection.use { db ->
            ids.distinct().chunked(400).flatMap { chunk ->
                db.prepareStatement("""
                    SELECT b.book_id FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
                    WHERE ${visible(libraries, age)} AND b.book_id IN (${chunk.joinToString(",") { "?" }})
                """).use { q ->
                    chunk.forEachIndexed { i, id -> q.setString(i + 1, id) }
                    q.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
                }
            }.toSet()
        }
    }

    /** SQL built a piece at a time, with each piece's arguments in the order they bind. */
    private class Sql {
        val text = StringBuilder()
        val args = ArrayList<Any>()
        fun add(sql: String, vararg values: Any): Sql { text.append(sql); args.addAll(values); return this }
        fun bind(st: java.sql.PreparedStatement) = args.forEachIndexed { i, a ->
            when (a) { is Int -> st.setInt(i + 1, a); is Long -> st.setLong(i + 1, a); is Double -> st.setDouble(i + 1, a); else -> st.setString(i + 1, a.toString()) }
        }
    }

    /** One part of a shelf's order: an expression that is never null, and whether it runs high to low. */
    private class OrderPart(val sql: String, val descending: Boolean = false, val args: List<Any> = emptyList())

    /**
     * The order of [sort], made total by the book's series and place in it, so a cursor can continue after any book.
     * A search ranks exact and leading title matches, then series matches, first ([rank]).
     */
    private fun orderOf(sort: String, rank: OrderPart?, collection: String? = null): List<OrderPart> {
        val place = listOf(OrderPart("length(b.upstream_series)"), OrderPart("b.upstream_series"), OrderPart("b.position"), OrderPart("b.connection_id"))
        val parts = when (sort) {
            "title" -> listOf(OrderPart("b.sort_title")) + place
            "author" -> listOf(OrderPart("(b.author_key IS NULL)"), OrderPart("COALESCE(b.author_key, '')"), OrderPart("b.sort_title")) + place
            "series" -> listOf(OrderPart("b.position"), OrderPart("COALESCE(b.number, 0)"), OrderPart("b.connection_id"), OrderPart("b.upstream_series"))
            // A collection's own order (#135). Its books are the only ones listed; one it no longer holds sorts last.
            "shelf" -> listOf(OrderPart("COALESCE((SELECT k.position FROM reader_shelf_book k WHERE k.shelf_id=? AND k.book_id=b.book_id), 2147483647)",
                args = listOf(collection ?: "")), OrderPart("b.book_id"), OrderPart("b.connection_id"))
            else -> listOf(OrderPart("s.added_at", true), OrderPart("length(b.upstream_series)", true), OrderPart("b.upstream_series", true),
                OrderPart("b.position"), OrderPart("b.connection_id"))
        }
        return listOfNotNull(rank) + parts
    }

    private fun Sql.part(p: OrderPart) = add(p.sql, *p.args.toTypedArray())

    /** Only the books after [after] in the order [parts]: a tuple comparison that runs high to low where a part does. */
    private fun Sql.after(parts: List<OrderPart>, after: List<Any>) {
        add(" AND (")
        parts.forEachIndexed { i, p ->
            if (i > 0) add(" OR ")
            add("(")
            for (j in 0 until i) { part(parts[j]); add(" IS ? AND ", after[j]) }
            part(p); add(if (p.descending) " < ?" else " > ?", after[i])
            add(")")
        }
        add(")")
    }

    private val joined = "FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series"

    /** The SQL condition for [query]'s books among those the reader may see, or null when it can match none. */
    private fun conditionOf(libraries: Collection<String>, age: AgeLimit?, query: BookQuery): Sql? {
        val where = Sql().add(visible(libraries, age))
        // A writer or series ID names one library's writer or series.
        query.author?.let { id ->
            val (from, person) = ids.parse(id) ?: ("" to "")
            where.add(" AND b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?)", from, person)
        }
        query.series?.let { id ->
            val (from, series) = ids.parse(id) ?: ("" to "")
            where.add(" AND b.connection_id=? AND b.upstream_series=?", from, series)
        }
        query.only?.let { only -> where.add(" AND b.book_id IN (${only.joinToString(",") { "?" }.ifEmpty { "NULL" }})", *only.toTypedArray()) }
        query.except?.takeIf { it.isNotEmpty() }?.let { except -> where.add(" AND b.book_id NOT IN (${except.joinToString(",") { "?" }})", *except.toTypedArray()) }
        // A smart shelf's rules (#135).
        query.rules?.let { r -> where.add(" AND (${r.sql})", *r.args.toTypedArray()) }
        query.text?.trim()?.takeIf { it.isNotEmpty() }?.let { text ->
            val match = ftsQuery(text) ?: return null
            where.add(" AND b.rowid IN (SELECT rowid FROM catalog_search WHERE catalog_search MATCH ?)", match)
        }
        return where
    }

    private fun rankOf(query: BookQuery): OrderPart? {
        val text = query.text?.trim()?.lowercase()?.takeIf { it.isNotEmpty() } ?: return null
        val prefix = text.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"
        return OrderPart("CASE WHEN lower(b.title)=? THEN 0 WHEN lower(b.title) LIKE ? ESCAPE '\\' THEN 1 WHEN lower(s.name) LIKE ? ESCAPE '\\' THEN 2 ELSE 3 END",
            args = listOf(text, prefix, prefix))
    }

    /**
     * A page of books the reader may see, narrowed and ordered as [query] says: from the start, or after the book whose
     * place in the order is [BookQuery.after]. The order is sorted on its keys alone; each book's facts are read for the
     * page only. [BookPage.total] counts them all when [BookQuery.counted].
     */
    fun books(libraries: Collection<String>, age: AgeLimit?, query: BookQuery): BookPage = store.dataSource.connection.use { db ->
        val where = conditionOf(libraries, age, query) ?: return@use BookPage(emptyList(), if (query.counted) 0 else null, emptyList())
        val total = if (!query.counted) null else Sql().add("SELECT count(*) $joined WHERE ").add(where.text.toString(), *where.args.toTypedArray()).let { sql ->
            db.prepareStatement(sql.text.toString()).use { st -> sql.bind(st); st.executeQuery().use { r -> r.next(); r.getInt(1) } }
        }
        if (query.limit <= 0) return@use BookPage(emptyList(), total, emptyList())
        val parts = orderOf(query.sort, rankOf(query), query.collection)
        val page = Sql().add("SELECT b.rowid")
        parts.forEach { page.add(", "); page.part(it) }
        page.add(" $joined WHERE ").add(where.text.toString(), *where.args.toTypedArray())
        query.after?.let { page.after(parts, it) }
        page.add(" ORDER BY ")
        parts.forEachIndexed { i, p -> if (i > 0) page.add(", "); page.part(p); if (p.descending) page.add(" DESC") }
        page.add(" LIMIT ? OFFSET ?", query.limit, query.offset)
        val keys = db.prepareStatement(page.text.toString()).use { st ->
            page.bind(st)
            st.executeQuery().use { r -> buildList { while (r.next()) add(r.getLong(1) to List(parts.size) { i -> r.getObject(i + 2) }) } }
        }
        if (keys.isEmpty()) return@use BookPage(emptyList(), total, emptyList())
        val byRow = db.prepareStatement("SELECT $bookColumns, b.rowid, b.age_rating $joined WHERE b.rowid IN (${keys.joinToString(",") { "?" }})").use { st ->
            keys.forEachIndexed { i, (row, _) -> st.setLong(i + 1, row) }
            st.executeQuery().use { r -> buildMap { while (r.next()) put(r.getLong(22), readBook(r).copy(ageRating = r.getInt(23))) } }
        }
        // A book removed between the two reads is left out, with its place.
        val kept = keys.filter { it.first in byRow }
        BookPage(kept.map { byRow.getValue(it.first) }, total, kept.map { (_, key) -> key.map { v -> if (v is Int) v.toLong() else v } })
    }

    /** How many of [query]'s books there are, and how many of them are in each of [groups]. */
    fun counts(libraries: Collection<String>, age: AgeLimit?, query: BookQuery, groups: List<Collection<String>>): List<Int> =
        store.dataSource.connection.use { db ->
            val where = conditionOf(libraries, age, query) ?: return@use List(groups.size + 1) { 0 }
            val sql = Sql().add("SELECT count(*)")
            for (g in groups) sql.add(", COALESCE(sum(b.book_id IN (${g.joinToString(",") { "?" }.ifEmpty { "NULL" }})), 0)", *g.toTypedArray())
            sql.add(" $joined WHERE ").add(where.text.toString(), *where.args.toTypedArray())
            db.prepareStatement(sql.text.toString()).use { st -> sql.bind(st); st.executeQuery().use { r -> r.next(); List(groups.size + 1) { r.getInt(it + 1) } } }
        }

    /**
     * Every book in every library with what Home picks from (#99): titles, series, places, lengths, genres, tags and
     * writers, but no summaries. Built once for each version of the catalog, then narrowed to each reader with [allows].
     */
    fun everyBook(): List<CatalogBook> {
        val now = version.get()
        snapshot?.takeIf { it.first == now }?.let { return it.second }
        val built = store.dataSource.connection.use { db ->
            val writers = HashMap<String, MutableList<CatalogPerson>>()
            db.prepareStatement("SELECT connection_id, upstream_series, upstream_chapter, person_id, name FROM catalog_writer ORDER BY position").use { st ->
                st.executeQuery().use { r -> while (r.next()) writers.getOrPut(r.getString(1) + '\u001f' + r.getString(2) + '\u001f' + r.getString(3)) { ArrayList(1) }
                    .add(CatalogPerson(ids.qualify(r.getString(1), r.getString(4)), r.getString(5))) }
            }
            fun list(raw: String?) = if (raw == null || raw == "[]") emptyList() else runCatching { json.decodeFromString(ListSerializer(String.serializer()), raw) }
                .getOrDefault(emptyList()).mapNotNull { genreName(it) }
            db.prepareStatement("""
                SELECT b.book_id, b.title, b.upstream_series, b.upstream_chapter, b.number, b.position, b.genres, b.release_year, b.word_count, b.pages,
                    b.readable, b.added_at, s.name, s.book_count, s.library_id, b.connection_id, b.tags, b.age_rating, b.language
                $joined ORDER BY b.position, COALESCE(b.number, 0), b.connection_id, b.upstream_series
            """).use { st ->
                st.executeQuery().use { r -> buildList { while (r.next()) {
                    val from = r.getString(16)
                    val count = r.getInt(14)
                    add(CatalogBook(
                        id = r.getString(1), title = r.getString(2), upstreamSeries = ids.qualify(from, r.getString(3)), upstreamChapter = r.getString(4),
                        number = r.getDouble(5).takeIf { !r.wasNull() }, position = r.getInt(6), summary = null, genres = list(r.getString(7)),
                        year = r.getInt(8).takeIf { !r.wasNull() }, language = r.getString(19), isbn = null, wordCount = r.getLong(9), pages = r.getInt(10),
                        readable = r.getInt(11) == 1, addedAt = r.getString(12), seriesName = r.getString(13).takeIf { count > 1 }, seriesBooks = count,
                        libraryId = ids.qualify(from, r.getString(15)), writers = writers[from + '\u001f' + r.getString(3) + '\u001f' + r.getString(4)].orEmpty(),
                        ageRating = r.getInt(18), connection = from, tags = list(r.getString(17)),
                    ))
                } } }
            }
        }
        snapshot = now to built
        return built
    }

    @Volatile private var snapshot: Pair<Long, List<CatalogBook>>? = null
    @Volatile private var indexed: Triple<Long, Map<String, CatalogBook>, Map<String, List<CatalogBook>>>? = null

    /** The snapshot's books by ID, and by series in each series' own order: Home's rows look books up here, not one query each (#77). */
    fun snapshotIndex(): Pair<Map<String, CatalogBook>, Map<String, List<CatalogBook>>> {
        val now = version.get()
        indexed?.takeIf { it.first == now }?.let { return it.second to it.third }
        val all = everyBook()
        val built = Triple(now, all.associateBy { it.id }, all.groupBy { it.upstreamSeries })
        indexed = built
        return built.second to built.third
    }

    /**
     * A smart shelf's rules (#135), apart from read state, as one SQL condition: every rule must match, and a rule matches
     * any of its values. [wpm] turns a length in hours into words; a book whose length isn't known matches no length rule.
     * [reader] is whose ratings count.
     */
    fun ruleCondition(rules: ShelfRules, reader: String, wpm: Int, now: java.time.Instant): RuleCondition {
        val parts = ArrayList<String>()
        val args = ArrayList<Any>()
        fun marks(n: Int) = List(n) { "?" }.joinToString(",")
        if (rules.authors.isNotEmpty()) {
            val people = rules.authors.mapNotNull { ids.parse(it) }
            parts += if (people.isEmpty()) "0" else people.joinToString(" OR ", "(", ")") { (from, person) ->
                args += from; args += person
                "(b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?))"
            }
        }
        if (rules.series.isNotEmpty()) {
            val series = rules.series.mapNotNull { ids.parse(it) }
            parts += if (series.isEmpty()) "0" else series.joinToString(" OR ", "(", ")") { (from, id) -> args += from; args += id; "(b.connection_id=? AND b.upstream_series=?)" }
        }
        if (rules.genres.isNotEmpty()) {
            val names = rules.genres.map { it.trim().trimStart('#').trim().lowercase() }.filter { it.isNotEmpty() }.distinct()
            parts += "EXISTS (SELECT 1 FROM json_each(b.genres) g WHERE lower(g.value) IN (${marks(names.size).ifEmpty { "NULL" }}))"
            args.addAll(names)
        }
        if (rules.formats.isNotEmpty()) { parts += "b.format IN (${marks(rules.formats.size)})"; args.addAll(rules.formats) }
        if (rules.ratings.isNotEmpty()) {
            val given = rules.ratings.filter { it != "unrated" }
            val any = ArrayList<String>()
            if (given.isNotEmpty()) {
                any += "EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id AND r.rating IN (${marks(given.size)}))"
                args += reader; args.addAll(given)
            }
            if ("unrated" in rules.ratings) { any += "NOT EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id)"; args += reader }
            parts += any.joinToString(" OR ", "(", ")")
        }
        rules.addedWithinDays?.let { days ->
            parts += "substr(b.added_at, 1, 10) >= ?"
            args += java.time.LocalDate.ofInstant(now, java.time.ZoneOffset.UTC).minusDays(days.toLong()).toString()
        }
        val perHour = 60L * wpm
        rules.minHours?.let { parts += "b.word_count > 0 AND b.word_count >= ?"; args += (it * perHour).toLong().coerceAtMost(Int.MAX_VALUE.toLong()).toInt() }
        rules.maxHours?.let { parts += "b.word_count > 0 AND b.word_count <= ?"; args += (it * perHour).toLong().coerceAtMost(Int.MAX_VALUE.toLong()).toInt() }
        if (rules.libraries.isNotEmpty()) {
            val scopes = ids.byConnection(rules.libraries)
            parts += if (scopes.isEmpty()) "0" else scopes.entries.joinToString(" OR ", "(", ")") { (from, sections) ->
                "(b.connection_id=${sqlList(listOf(from))} AND s.library_id IN (${sqlList(sections)}))"
            }
        }
        return RuleCondition(parts.ifEmpty { listOf("1") }.joinToString(" AND "), args)
    }

    /** One book, wherever it is: callers check the reader may see its library. */
    /**
     * Every book in every library, once each, for the household Home edition (#99). It is never shown as it is: each
     * reader's Home narrows it to the books they may open.
     */
    fun household(): List<CatalogBook> = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT $bookColumns FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
            ORDER BY b.book_id, b.connection_id=? DESC
        """).use { st -> st.setString(1, connection); st.executeQuery().use { r -> buildList { while (r.next()) add(readBook(r)) } } }
    }.distinctBy { it.id }

    /** One library's entry for book [id]: the catalog row of its copy [copy]. Found through the book's own index. */
    fun bookByCopy(id: String, copy: String): CatalogBook? = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT $bookColumns, b.age_rating FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
            WHERE b.book_id=? AND b.copy_id=?
        """).use { st -> st.setString(1, id); st.setString(2, copy); st.executeQuery().use { r -> if (r.next()) readBook(r).copy(ageRating = r.getInt(22)) else null } }
    }

    fun book(id: String): CatalogBook? = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT $bookColumns, b.age_rating FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
            WHERE b.book_id=? ORDER BY b.connection_id=? DESC LIMIT 1
        """).use { st -> st.setString(1, id); st.setString(2, connection); st.executeQuery().use { r -> if (r.next()) readBook(r).copy(ageRating = r.getInt(22)) else null } }
    }

    /** May a reader with these libraries and this age limit see [book]? */
    fun allows(book: CatalogBook, libraries: Collection<String>, age: AgeLimit?): Boolean {
        if (book.libraryId !in libraries) return false
        val limit = age?.rating?.takeIf { it > 0 } ?: return true
        return if (book.ageRating <= 0) age.includeUnrated else book.ageRating <= limit
    }

    /**
     * Kavita series with more than one book the reader may see, A to Z. With [match], a full-text query, only series
     * whose name or writers it matches.
     */
    /** The revision Kavita last gave [series], as the catalog stored it; null when the catalog doesn't list the series. */
    fun revision(series: String): String? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT changed_at FROM catalog_series WHERE connection_id=? AND upstream_id=?").use {
            it.setString(1, connection); it.setString(2, series)
            it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
    }

    /**
     * This library's newest series the reader may see, newest first as Kavita lists them, each with its main writer: Home's
     * own shelf, read from the snapshot rather than asked of Kavita on every visit (#77). With [only], just those series.
     */
    fun newestSeries(libraries: Collection<String>, age: AgeLimit?, limit: Int, only: Collection<String>? = null): List<Pair<UpstreamSeries, String?>> {
        if (only != null && only.isEmpty()) return emptyList()
        return store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT s.upstream_id, s.library_id, s.name, s.author FROM catalog_series s
                WHERE s.connection_id=? ${if (only == null) "" else "AND s.upstream_id IN (${only.joinToString(",") { "?" }})"}
                AND EXISTS (SELECT 1 FROM catalog_book b WHERE b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
                    AND ${visible(libraries, age)})
                ORDER BY s.added_at DESC, length(s.upstream_id) DESC, s.upstream_id DESC LIMIT ?
            """).use { st ->
                var i = 0
                st.setString(++i, connection)
                only?.forEach { st.setString(++i, it) }
                st.setInt(++i, limit)
                st.executeQuery().use { r -> buildList {
                    while (r.next()) add(UpstreamSeries(r.getString(1), ids.qualify(connection, r.getString(2)), r.getString(3)) to r.getString(4))
                } }
            }
        }
    }

    fun series(libraries: Collection<String>, age: AgeLimit?, match: String? = null): List<CatalogSeries> = store.dataSource.connection.use { db ->
        // Each series' first book and main writer are kept with it at sync (V77), so the list reads one row per book.
        db.prepareStatement("""
            SELECT s.upstream_id, s.name, count(*), min(b.release_year), max(b.release_year), s.added_at, s.first_book, s.author, s.connection_id
            FROM catalog_series s JOIN catalog_book b ON b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
            WHERE s.book_count > 1 AND ${visible(libraries, age)}
            ${if (match == null) "" else """AND (s.connection_id, s.upstream_id) IN (SELECT m.connection_id, m.upstream_series FROM catalog_search f
                JOIN catalog_book m ON m.rowid = f.rowid WHERE catalog_search MATCH ?)"""}
            GROUP BY s.connection_id, s.upstream_id ORDER BY s.sort_name, s.connection_id=${sqlList(listOf(connection))} DESC
        """).use { st ->
            match?.let { st.setString(1, it) }
            st.executeQuery().use { r -> buildList { while (r.next()) add(CatalogSeries(ids.qualify(r.getString(9), r.getString(1)), r.getString(2), r.getInt(3), r.getString(8),
                r.getInt(4).takeIf { !r.wasNull() }, r.getInt(5).takeIf { !r.wasNull() }, r.getString(6), r.getString(7))) } }
        }
    }

    /**
     * Writers of books the reader may see, A to Z by surname, with how many of their books there are. With [only],
     * just those writers, by library and the library's person ID.
     */
    fun authors(libraries: Collection<String>, age: AgeLimit?, only: Collection<Pair<String, String>>? = null): List<CatalogAuthor> {
        if (only != null && only.isEmpty()) return emptyList()
        return store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT w.person_id, w.name, count(DISTINCT b.book_id), count(DISTINCT CASE WHEN s.book_count > 1 THEN s.upstream_id END), min(b.book_id),
                    w.connection_id
                FROM catalog_writer w
                JOIN catalog_book b ON b.connection_id=w.connection_id AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
                JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
                WHERE ${visible(libraries, age)}
                ${if (only == null) "" else "AND (w.connection_id, w.person_id) IN (VALUES ${only.joinToString(",") { "(?,?)" }})"}
                GROUP BY w.connection_id, w.person_id
            """).use { st ->
                only?.forEachIndexed { i, (from, person) -> st.setString(2 * i + 1, from); st.setString(2 * i + 2, person) }
                st.executeQuery().use { r -> buildList { while (r.next()) add(CatalogAuthor(ids.qualify(r.getString(6), r.getString(1)), r.getString(2), r.getInt(3), r.getInt(4), r.getString(5))) } }
            }.sortedWith(compareBy({ surnameKey(it.name) }, { it.name.lowercase() }))
        }
    }

    /** Writers whose own name has every word of [text], each as the start of a word, accents and case aside. */
    fun authorsMatching(libraries: Collection<String>, age: AgeLimit?, text: String): List<CatalogAuthor> {
        val match = ftsQuery(text, "writers") ?: return emptyList()
        val terms = searchTerms(text).map(::folded)
        // The index finds the books; each of their writers' own names must then have every word.
        val people = store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT DISTINCT w.connection_id, w.person_id, w.name FROM catalog_search f JOIN catalog_book b ON b.rowid = f.rowid
                JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
                WHERE catalog_search MATCH ?
            """).use { st -> st.setString(1, match); st.executeQuery().use { r -> buildList { while (r.next()) add(Triple(r.getString(1), r.getString(2), r.getString(3))) } } }
        }.filter { (_, _, name) -> val words = searchTerms(name).map(::folded); terms.all { t -> words.any { it.startsWith(t) } } }
        return authors(libraries, age, people.map { it.first to it.second }.distinct())
    }

    /** The titles, series and writers the reader may see, for suggesting a spelling when a search finds nothing. */
    fun names(libraries: Collection<String>, age: AgeLimit?): List<String> = store.dataSource.connection.use { db ->
        val where = visible(libraries, age)
        db.prepareStatement("""
            SELECT b.title $joined WHERE $where UNION SELECT s.name $joined WHERE $where
            UNION SELECT w.name $joined JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                AND w.upstream_chapter=b.upstream_chapter WHERE $where
        """).use { st -> st.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } } }
    }

    /** The Kavita series of each of these books. */
    /**
     * What the catalog knows of series [id]'s expected book count (#136), and whether it was read for the series as it
     * is now and within a week. Null for a series the catalog doesn't have.
     */
    fun seriesTotal(id: String, now: Long): SeriesTotal? {
        val (from, series) = ids.parse(id) ?: return null
        val upstream = series.toLongOrNull() ?: return null
        return store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT total_count, total_for IS changed_at AND total_checked_at >= ? FROM catalog_series WHERE connection_id=? AND upstream_id=?
            """).use { st ->
                st.setLong(1, now - SERIES_TOTAL_SECONDS); st.setString(2, from); st.setLong(3, upstream)
                st.executeQuery().use { r ->
                    if (!r.next()) null else {
                        val total = r.getInt(1).takeIf { !r.wasNull() }
                        SeriesTotal(from, series, total, r.getInt(2) == 1)
                    }
                }
            }
        }
    }

    /** Keeps the count [total] read for series [upstream] just now, for the series as it is now. */
    fun keepSeriesTotal(from: String, upstream: String, total: Int?, now: Long) {
        val id = upstream.toLongOrNull() ?: return
        store.dataSource.connection.use { db ->
            db.prepareStatement("UPDATE catalog_series SET total_count=?, total_for=changed_at, total_checked_at=? WHERE connection_id=? AND upstream_id=?").use { st ->
                if (total != null && total in 1..100_000) st.setInt(1, total) else st.setNull(1, java.sql.Types.INTEGER)
                st.setLong(2, now); st.setString(3, from); st.setLong(4, id)
                st.executeUpdate()
            }
        }
    }

    fun seriesOf(books: Collection<String>): Map<String, String> = if (books.isEmpty()) emptyMap() else store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT book_id, upstream_series, connection_id FROM catalog_book WHERE book_id IN (${books.joinToString(",") { "?" }})
            ORDER BY connection_id=?
        """).use { st ->
            books.forEachIndexed { i, id -> st.setString(i + 1, id) }; st.setString(books.size + 1, connection)
            // The first library's copy is read last, so it is the one kept.
            st.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), this@Catalog.ids.qualify(r.getString(3), r.getString(2))) } }
        }
    }

    /** The writers of each of these books, by WordPerch book ID. */
    fun writersOf(books: Collection<String>): Map<String, List<String>> = if (books.isEmpty()) emptyMap() else store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT b.book_id, w.person_id, b.connection_id FROM catalog_book b
            JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            WHERE b.book_id IN (${books.joinToString(",") { "?" }})
        """).use { st ->
            books.forEachIndexed { i, id -> st.setString(i + 1, id) }
            st.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1) to ids.qualify(r.getString(3), r.getString(2))) } }
        }.groupBy({ it.first }, { it.second })
    }

    /** The reader's progress in Kavita's own reader, by WordPerch book ID: pages read and the book's pages. */
    fun kavitaProgress(principal: String): Map<String, KavitaProgress> = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT b.book_id, p.pages_read, b.pages, p.last_read_at FROM catalog_progress p
            JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
            WHERE p.principal_id=? AND p.connection_id=? AND p.pages_read > 0
        """).use { st ->
            st.setString(1, principal); st.setString(2, connection)
            st.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), KavitaProgress(r.getInt(2), r.getInt(3), r.getString(4))) } }
        }
    }

    private fun update(principal: String, block: (Connection) -> Unit) = store.transaction { db -> block(db) }.also { version.incrementAndGet() }

    override fun close() {
        // No background refresh may outlive its database or the Kavita client. A queued sync of this library's finds
        // it gone and says the library changed.
        if (syncs) jobs?.kind(CatalogSyncKind.ID) { CatalogSyncKind() }?.catalogs?.remove(connection, this)
        runBlocking { scope.coroutineContext.job.cancelAndJoin() }
    }

    companion object {
        /** The failure a sync the owner cancelled records, so the reader's next visit doesn't start it again at once. */
        const val STOPPED_BY_OWNER = "cancelled"
        /** Raised when the way books are read from Kavita changes, so the next sync reads every series again. */
        /** 6: tags (#99). 7: each book's format, for smart shelves (#135). */
        const val FORMAT = 7
        /** A title's sort key: lower case, without a leading article. */
        fun sortKey(title: String): String = title.lowercase().trim().replace(Regex("^(the|a|an)\\s+"), "").take(SORT_KEY_CHARS)

        /** How much of a title orders a shelf: titles alike this far are told apart by their series and place in it. */
        const val SORT_KEY_CHARS = 80

        /** Bumped whenever any catalog changes, so what is built from the whole catalog is built again. */
        internal val version = java.util.concurrent.atomic.AtomicLong()

        /** Accents and case left out, as the search index leaves them out. */
        internal fun folded(text: String): String =
            java.text.Normalizer.normalize(text, java.text.Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").lowercase()

        /** The words of a search, as the index splits them. */
        internal fun searchTerms(text: String): List<String> = Regex("[\\p{L}\\p{N}]+").findAll(text).map { it.value }.take(8).toList()

        /**
         * A full-text query for [text]: every word, each as the start of a word, in [columns] or anywhere. Null when the
         * text has no words to look for.
         */
        internal fun ftsQuery(text: String, columns: String? = null): String? {
            val terms = searchTerms(text).takeIf { it.isNotEmpty() } ?: return null
            val all = terms.joinToString(" AND ") { "\"$it\"*" }
            return if (columns == null) all else "{$columns} : ($all)"
        }
        /** "Frank Herbert" sorts under H; "Le Guin, Ursula K." already leads with the surname. */
        fun surnameKey(name: String): String {
            val n = name.trim().lowercase()
            if (',' in n) return n
            val parts = n.split(Regex("\\s+")).filter { it.isNotEmpty() }
            return if (parts.size < 2) n else (parts.last() + " " + parts.dropLast(1).joinToString(" "))
        }
        fun plainText(html: String): String = html.replace(Regex("<[^>]+>"), " ")
            // Markdown link debris some taggers leave: "[Source][1]" and "[1]: https://…".
            .replace(Regex("\\[\\d+]:\\s*\\S+"), " ").replace(Regex("\\[([^\\]]*)]\\[\\d+]"), "").replace(Regex("\\(?https?://\\S+\\)?"), " ").replace("&amp;", "&").replace("&quot;", "\"")
            .replace("&#39;", "'").replace("&nbsp;", " ").replace(Regex("\\s+"), " ").trim()
            // Taggers often label the blurb: "SUMMARY: Fat Charlie Nancy…" or "Description: …".
            .replace(Regex("^(?i)(summary|description|synopsis|blurb)\\s*:\\s*"), "").take(2000)
        /** A genre worth showing: not a hashtag stub such as "#genre", and with a letter in it. */
        fun genreName(raw: String?): String? = raw?.trim()?.trimStart('#')?.trim()?.takeIf { g ->
            g.any(Char::isLetter) && !raw.trim().startsWith("#") && g.lowercase() !in setOf("genre", "genres", "tag", "tags", "unknown", "general")
        }?.replaceFirstChar(Char::uppercaseChar)
        /**
         * A book's title without the series tag a file's metadata often adds, since the page shows the series anyway:
         * "Grave Peril (The Dresden Files, Book 3)" and "Still Life: A Chief Inspector Gamache Novel" lose their tails.
         */
        fun seriesSuffixFree(title: String, series: String): String {
            val words = series.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.length > 2 && it !in setOf("the", "and") }
            fun names(part: String) = part.lowercase().let { p -> words.isNotEmpty() && words.count { it in p } * 2 >= words.size }
            var t = title.trim()
            Regex("\\s*[(\\[]([^()\\[\\]]*)[)\\]]$").find(t)?.let { m ->
                val inside = m.groupValues[1]
                if (names(inside) || inside.contains(Regex("(?i)\\b(book|series|trilogy|vol\\.?|volume)\\s*\\d|#\\s*\\d"))) t = t.removeRange(m.range).trim()
            }
            Regex("(?i):\\s*an?\\s+([^:]*\\bnovel\\b[^:]*)$").find(t)?.let { m -> if (m.range.first > 0) t = t.removeRange(m.range).trim() }
            return t.ifBlank { title }
        }
        fun formatNumber(n: Double): String = if (n % 1.0 == 0.0) n.toLong().toString() else n.toString()
    }
}

internal data class SyncState(val startedAt: Long, val finishedAt: Long?, val seriesTotal: Int, val seriesDone: Int, val failure: String?) {
    /** A sync is under way: none has finished, or one started after the last finished. */
    val running: Boolean get() = failure == null && (finishedAt == null || startedAt > finishedAt)
}
internal data class CatalogPerson(val id: String, val name: String)
internal data class CatalogBook(
    val id: String, val title: String, val upstreamSeries: String, val upstreamChapter: String, val number: Double?, val position: Int,
    val summary: String?, val genres: List<String>, val year: Int?, val language: String?, val isbn: String?, val wordCount: Long,
    val pages: Int, val readable: Boolean, val addedAt: String, val seriesName: String?, val seriesBooks: Int, val libraryId: String,
    val writers: List<CatalogPerson>, val ageRating: Int = 0,
    /** The library this copy is in. [upstreamSeries], [libraryId] and the writers' IDs are as the API writes them. */
    val connection: String = "",
    /** The library's own tags for the book, such as "Winter" (#99). */
    val tags: List<String> = emptyList(),
) {
    val author: String? get() = writers.firstOrNull()?.name
}
/** A series' expected book count as the catalog keeps it; [fresh] when there's no need to ask the library again. */
internal data class SeriesTotal(val connection: String, val upstream: String, val total: Int?, val fresh: Boolean)

/** How long a series' expected count is trusted before the library is asked again. */
internal const val SERIES_TOTAL_SECONDS = 7 * 24 * 60 * 60L

internal data class CatalogSeries(
    val id: String, val name: String, val books: Int, val author: String?, val firstYear: Int?, val lastYear: Int?, val addedAt: String, val firstBook: String?,
)
internal data class CatalogAuthor(val id: String, val name: String, val books: Int, val series: Int, val cover: String? = null)
internal data class KavitaProgress(val pagesRead: Int, val pages: Int, val lastReadAt: String?)
internal data class BookQuery(
    val text: String? = null, val author: String? = null, val series: String? = null, val only: Collection<String>? = null,
    val except: Collection<String>? = null, val sort: String = "added", val offset: Int = 0, val limit: Int = 30,
    /** A smart shelf's rules (#135), as [Catalog.ruleCondition] writes them; read state is in [only] and [except]. */
    val rules: RuleCondition? = null,
    /** A collection whose order "shelf" sorts by (#135). */
    val collection: String? = null,
    /** The place in the order of the book to continue after, one of [BookPage.keys]. */
    val after: List<Any>? = null,
    /** Whether to count every book that matches, for [BookPage.total]. */
    val counted: Boolean = false,
)

/** A smart shelf's rules as an SQL condition over `b` (catalog_book) and `s` (catalog_series), with its arguments. */
internal data class RuleCondition(val sql: String, val args: List<Any>)

/** A page of books, with each one's place in the order ([keys]) for continuing after it. */
internal data class BookPage(val rows: List<CatalogBook>, val total: Int?, val keys: List<List<Any>>)

/**
 * A title as a reader would write it: no leading "(1999) ", and "Dune--The Heir" as "Dune: The Heir". Libraries name
 * series after their folders; the catalog stores what a reader should see. The Kavita provider cleans the names it
 * lists live by the same rule.
 */
internal fun readerTitle(name: String): String = name.replaceFirst(Regex("^\\(\\d{4}\\)\\s+"), "")
    .replace(Regex("(?<=\\w)\\s*-{2,}\\s*(?=\\w)"), ": ").ifBlank { name }

/**
 * Library IDs as an SQL list of text literals, for the visibility filters that are built into a query's text. IDs are
 * the provider's, so each is quoted; [upstreamId] has already refused control characters.
 */
internal fun sqlList(ids: Collection<String>): String = ids.joinToString(",") { "'" + it.replace("'", "''") + "'" }

/** The files WordPerch reads: EPUB, PDF (#124), comic archives as CBZ, CB7 and CBR or their plain names (#125), KEPUB and FB2 (#126). */
internal val READABLE_FORMATS = setOf(".epub", ".pdf", ".cbz", ".cb7", ".cbr", ".zip", ".7z", ".rar", ".kepub", ".fb2")

/**
 * A book's format for smart shelves (#135): "epub", "pdf" or "comic", from its files' extensions; null when none reads. A
 * KEPUB or FB2 is read as the EPUB made from it (#126), so it is an EPUB here too.
 */
internal fun formatOf(extensions: List<String>): String? = extensions.map { it.lowercase() }.firstNotNullOfOrNull { ext ->
    when (ext) { ".epub", ".kepub", ".fb2" -> "epub"; ".pdf" -> "pdf"; in READABLE_FORMATS -> "comic"; else -> null }
}

/** Kavita syncs in the job queue (#150): one kind for every library on the server, each sync run by its own catalog. */
internal class CatalogSyncKind : JobKind {
    override val id = ID
    // Syncs are short and each reader's runs on its own; several at once, as before the queue.
    override val lanes = 8
    val catalogs = ConcurrentHashMap<String, Catalog>()

    override suspend fun run(job: JobRun) {
        val catalog = catalogs[job.subject.substringBeforeLast('/')] ?: throw JobFailure("library_changed")
        catalog.runJob(job)
    }

    override fun advice(reason: String) = when (reason) {
        "reader_signed_out" -> "This reader isn't signed in any more, so the server can't reach Kavita for them. Their next sync starts by itself when they open WordPerch again."
        LibraryFailure.KEY_REJECTED -> "Kavita refused this reader's key. They sign in with Kavita again in Settings, and their next sync starts by itself."
        "library_changed" -> "The library this sync was for has been replaced or removed. Nothing to do: the current library syncs when its readers open it."
        "library_unreachable" -> "The library didn't answer. Check that Kavita is running and that the server can reach it, then try again."
        else -> Jobs.advice(reason)
    }

    companion object {
        const val ID = "catalog_sync"
    }
}
