package wordperch.server

import com.google.crypto.tink.Aead
import com.google.crypto.tink.InsecureSecretKeyAccess
import com.google.crypto.tink.TinkProtoKeysetFormat
import com.google.crypto.tink.aead.AeadConfig2026
import com.google.crypto.tink.aead.PredefinedAeadParameters
import com.google.crypto.tink.KeysetHandle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardOpenOption.CREATE_NEW
import java.nio.file.StandardOpenOption.WRITE
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.attribute.PosixFilePermission
import java.nio.file.attribute.PosixFilePermissions
import java.security.GeneralSecurityException
import java.security.DigestInputStream
import java.security.MessageDigest
import java.sql.Connection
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
) : AutoCloseable {
    private val connection = source.id
    private val kavita = Kavita(base, trust)
    private val sharedBoot = UUID.randomUUID().toString()
    private val evidenceWriter = EvidenceWriter(sharedBoot)

    suspend fun invite(ownerSession: String?, upstreamName: String): ReaderInvitation = withContext(Dispatchers.IO) {
        store.transaction { db ->
            if (store.ownerForSession(db, ownerSession) == null) throw ReaderFailure("owner_required")
            requireActiveSource(db)
            issueReaderInvitation(db, connection, upstreamName, clock.instant().epochSecond)
        }
    }

    suspend fun signIn(key: String, invitation: String?): String {
        val account = kavita.account(key)
        val created = account.creation()
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                requireActiveSource(db)
                val previous = db.prepareStatement("""
                    SELECT id,upstream_created_utc,key_ciphertext FROM library_reader WHERE connection_id=? AND upstream_id=?
                """).use {
                    it.setString(1, connection)
                    it.setInt(2, account.id)
                    it.executeQuery().use { rows ->
                        if (rows.next()) ExistingReader(rows.getString(1), rows.getString(2), rows.getBytes(3)) else null
                    }
                }
                val keyBytes = key.encodeToByteArray()
                val previousKey = previous?.let { stored ->
                    try {
                        cipher.decrypt(stored.encryptedKey, scope(stored.id, account.id))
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
                    if (!consumeReaderInvitation(db, invitation, connection, account.username, clock.instant().epochSecond)) {
                        throw ReaderFailure("invitation_invalid_or_expired")
                    }
                } else if (previous == null && !allowNew) {
                    throw ReaderFailure("reader_admission_closed")
                }
                val principal = previous?.id ?: UUID.randomUUID().toString()
                val payload = if (sameKey) checkNotNull(previous).encryptedKey else cipher.encrypt(keyBytes, scope(principal, account.id))
                db.prepareStatement("DELETE FROM reader_session WHERE expiry<=?").use {
                    it.setLong(1, clock.instant().epochSecond)
                    it.executeUpdate()
                }
                db.prepareStatement("""
                    INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,upstream_created_utc)
                    VALUES(?,?,?,?,?,1,?)
                    ON CONFLICT(connection_id,upstream_id) DO UPDATE SET
                        name=excluded.name,key_ciphertext=excluded.key_ciphertext,active=1,upstream_created_utc=excluded.upstream_created_utc
                """).use {
                    it.setString(1, principal)
                    it.setString(2, connection)
                    it.setInt(3, account.id)
                    it.setString(4, account.username)
                    it.setBytes(5, payload)
                    it.setString(6, created)
                    it.executeUpdate()
                }
                val token = secretToken()
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,?)").use {
                    it.setBytes(1, verifier(token))
                    it.setString(2, principal)
                    it.setLong(3, clock.instant().epochSecond + Store.SESSION_SECONDS)
                    it.executeUpdate()
                }
                token
            }
        }
    }

    suspend fun profile(token: String?): ReaderProfile {
        val grant = grant(token)
        return ReaderProfile(grant.id, grant.name, "reader")
    }

    suspend fun readerCapabilities(token: String?): ReaderCapabilities {
        val grant = grant(token)
        return withUpstream(grant) { _, libraries, account ->
            val available = libraries.isNotEmpty()
            val reading = available && account.canDownload()
            val current = withContext(Dispatchers.IO) { store.dataSource.connection.use { stillCurrent(it, grant) } }
            if (!current) throw ReaderFailure("sign_in_required")
            ReaderCapabilities(
                canBrowse = true,
                canRead = reading,
                reason = if (reading) null else if (!available) "no_library_grants" else "download_denied",
            )
        }
    }

    suspend fun shelf(token: String?, query: String, cursor: String?): Shelf {
        val grant = grant(token)
        val page = if (cursor == null) 1 else decodeCursor(cursor, grant, query)
        val upstream = withUpstream(grant) { key, libraries, _ ->
            val offset = (page - 1) * pageSize
            val result = when {
                libraries.isEmpty() -> KavitaPage(emptyList(), false)
                query.isEmpty() -> kavita.series(key, page, pageSize)
                else -> {
                    val candidates = kavita.search(key, query).filter { it.libraryId in libraries }.drop(offset).take(pageSize + 1)
                    KavitaPage(candidates.take(pageSize), candidates.size > pageSize)
                }
            }
            Triple(libraries, result.rows.filter { it.libraryId in libraries }, result.hasMore)
        }
        return withContext(Dispatchers.IO) {
            val cards = store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                upstream.second.map { row ->
                    ShelfBook(seriesId(db, row.id), row.name, upstream.first.getValue(row.libraryId))
                }
            }
            Shelf(upstream.first.values.sorted(), cards, if (upstream.third && page < 1000) encodeCursor(grant, query, page + 1) else null)
        }
    }

    private fun cursorContext(grant: Grant, query: String) =
        "catalog/$connection/${grant.id}/${grant.session.toHexString()}/$query".encodeToByteArray()

    private fun encodeCursor(grant: Grant, query: String, page: Int): String {
        val deadline = clock.instant().epochSecond + 15 * 60
        return Base64.getUrlEncoder().withoutPadding()
            .encodeToString(cipher.encrypt("$page:$deadline".encodeToByteArray(), cursorContext(grant, query)))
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

    suspend fun detail(token: String?, id: String): ShelfBook = withBook(token, id) { _, row, label, _ ->
        ShelfBook(id, row.name, label)
    }

    suspend fun cover(token: String?, id: String): Cover = withBook(token, id) { key, row, _, _ ->
        kavita.cover(key, row.id)
    }

    suspend fun prepare(token: String?, id: String): ReadingCopy = prepareForGrant(grant(token), id)

    private suspend fun prepareForGrant(grant: Grant, id: String): ReadingCopy {
        val staged = withBook(grant, id) { key, row, _, account ->
            if (!account.canDownload()) throw ReaderFailure("download_denied")
            val chapters = kavita.chapters(key, row.id)
            if (chapters.size != 1) throw ReaderFailure("edition_selection_required")
            withContext(Dispatchers.IO) {
                val path = Files.createTempFile(staging, "epub-", ".part")
                try {
                    val digest = kavita.acquire(key, chapters.single(), path)
                    val publication = Epub.readPublication(path)
                    val originals = Files.createDirectories(staging.resolve("originals"))
                    FileChannel.open(path, WRITE).use { it.force(true) }
                    // The same content digest always names the same verified bytes.
                    Files.move(path, originals.resolve("$digest.epub"), ATOMIC_MOVE)
                    Triple(digest, row.name, publication)
                } finally {
                    // A cancelled client still releases its private temporary bytes.
                    withContext(NonCancellable + Dispatchers.IO) { Files.deleteIfExists(path) }
                }
            }
        }
        val blockDescriptors = withContext(Dispatchers.Default) { readingBlocks(staged.third.resources) }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val textVersion = "wp-epub-text-1"
                db.prepareStatement("INSERT OR IGNORE INTO reading_edition VALUES(?,?,?,?)").use {
                    it.setString(1, UUID.randomUUID().toString())
                    it.setString(2, id)
                    it.setString(3, staged.first)
                    it.setString(4, textVersion)
                    it.executeUpdate()
                }
                val edition = db.prepareStatement("""
                    SELECT id FROM reading_edition WHERE series_id=? AND source_sha256=? AND text_version=?
                """).use {
                    it.setString(1, id)
                    it.setString(2, staged.first)
                    it.setString(3, textVersion)
                    it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
                }
                db.prepareStatement("INSERT OR IGNORE INTO reading_resource VALUES(?,?,?,?)").use { insert ->
                    for (resource in staged.third.resources) {
                        insert.setString(1, edition)
                        insert.setString(2, resource.href)
                        insert.setString(3, resource.text)
                        insert.setString(4, resource.textSha256)
                        insert.addBatch()
                    }
                    insert.executeBatch()
                }
                db.prepareStatement("INSERT OR IGNORE INTO reading_block VALUES(?,?,?,?,?,?,?)").use { insert ->
                    for (block in blockDescriptors) {
                        insert.setString(1, edition)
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
                    it.setString(1, edition)
                    it.setString(2, Json.encodeToString(staged.third.metadata))
                    it.executeUpdate()
                }
                ReadingCopy(edition, staged.second, staged.first, textVersion)
            }
        }
    }

    suspend fun original(token: String?, edition: String): OriginalEpub {
        val digest = withEdition(token, edition) { db, _ ->
            db.prepareStatement("SELECT source_sha256 FROM reading_edition WHERE id=?").use {
                it.setString(1, edition)
                it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
            }
        }
        check(digest.matches(Regex("[a-f0-9]{64}")))
        return withContext(Dispatchers.IO) {
            val path = staging.resolve("originals").resolve("$digest.epub")
            if (!Files.isRegularFile(path, NOFOLLOW_LINKS)) throw ReaderFailure("edition_requires_prepare")
            val size = Files.size(path)
            if (size !in 1..MAX_EPUB_BYTES) throw ReaderFailure("edition_requires_prepare")
            val checksum = MessageDigest.getInstance("SHA-256")
            DigestInputStream(Files.newInputStream(path), checksum).use { bytes ->
                var total = 0L
                val buffer = ByteArray(32 * 1024)
                while (total <= size) {
                    val count = bytes.read(buffer)
                    if (count < 0) break
                    total += count
                }
                if (total != size) {
                    throw ReaderFailure("edition_requires_prepare")
                }
            }
            if (checksum.digest().toHexString() != digest) throw ReaderFailure("edition_requires_prepare")
            OriginalEpub(path, digest)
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

    suspend fun readCheckpoint(token: String?, edition: String): Checkpoint? =
        withEdition(token, edition) { db, user -> checkpoint(db, user, edition) }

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

    private suspend fun displayGrant(token: String?): Pair<DisplayDevice, Grant> {
        if (token == null || !Regex("[A-Za-z0-9_-]{43}").matches(token)) throw ReaderFailure("sign_in_required")
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val now = clock.instant().epochSecond
                db.prepareStatement("""
                    SELECT d.id, d.name, d.expires_at, r.id, r.upstream_id, r.name, r.key_ciphertext, r.upstream_created_utc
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
                        val grant = Grant(rows.getString(4), rows.getInt(5), rows.getString(6), rows.getBytes(7), null, rows.getString(8))
                        device to grant
                    }
                }
            }
        }
    }

    suspend fun displayHome(token: String?, query: String): DisplayCinemaHome {
        val (device, grant) = displayGrant(token)
        val trimmed = query.trim()
        val upstream = withUpstream(grant) { key, libraries, account ->
            val rows = when {
                libraries.isEmpty() -> emptyList()
                trimmed.isEmpty() -> kavita.series(key, 1, 48).rows.filter { it.libraryId in libraries }
                else -> kavita.search(key, trimmed).filter { it.libraryId in libraries }.take(48)
            }
            Triple(libraries, rows, account.canDownload())
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val paired = upstream.second.map { row ->
                    val sid = seriesId(db, row.id)
                    Triple(sid, row.name, upstream.first.getValue(row.libraryId))
                }
                val summaries = loadEditionSummaries(db, grant.id, paired.map { it.first })
                val books = paired.map { (sid, title, libName) ->
                    val summary = summaries[sid]
                    DisplayCinemaBook(
                        id = sid,
                        title = title,
                        library = libName,
                        author = summary?.author,
                        editionId = summary?.editionId,
                        sectionHref = summary?.sectionHref,
                        progressPercent = summary?.progressPercent ?: 0,
                        coverPath = "display/covers/$sid",
                    )
                }
                val featured = books.firstOrNull { summaries[it.id]?.hasCheckpoint == true } ?: books.firstOrNull()
                val notes = loadDisplayNotes(db, grant.id)
                val boards = loadDisplayBoards(db, grant.id)
                val presentation = readDisplayPresentation(db, grant.id, device.id)?.let {
                    acknowledgeDisplayPresentation(db, device.id, grant.id, it.revision)
                }
                DisplayCinemaHome(
                    deviceName = device.name,
                    readerName = grant.name,
                    canRead = upstream.third,
                    featured = featured,
                    books = books,
                    notes = notes,
                    boards = boards,
                    presentation = presentation,
                )
            }
        }
    }

    suspend fun displayCover(token: String?, id: String): Cover {
        val (_, grant) = displayGrant(token)
        return withBook(grant, id) { key, row, _, _ -> kavita.cover(key, row.id) }
    }

    suspend fun displayBookDetail(token: String?, id: String): DisplayBookDetail {
        val (_, grant) = displayGrant(token)
        val (title, libraryLabel, canRead) = withBook(grant, id) { _, row, label, account ->
            Triple(row.name, label, account.canDownload())
        }
        return withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                val summary = loadEditionSummaries(db, grant.id, listOf(id))[id]
                val book = DisplayCinemaBook(
                    id = id,
                    title = title,
                    library = libraryLabel,
                    author = summary?.author,
                    editionId = summary?.editionId,
                    sectionHref = summary?.sectionHref,
                    progressPercent = summary?.progressPercent ?: 0,
                    coverPath = "display/covers/$id",
                )
                loadBookDetail(db, grant.id, book, canRead)
            }
        }
    }

    suspend fun openDisplayBook(token: String?, id: String): DisplayBookOpen {
        val (_, grant) = displayGrant(token)
        val copy = prepareForGrant(grant, id)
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
                val checkpoint = db.prepareStatement("SELECT href, utf16_offset FROM reading_checkpoint WHERE principal_id=? AND edition_id=?").use { stmt ->
                    stmt.setString(1, grant.id)
                    stmt.setString(2, copy.editionId)
                    stmt.executeQuery().use { rows -> if (rows.next()) rows.getString(1) to rows.getInt(2) else null }
                }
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
                    author = author,
                    href = targetHref,
                    offset = targetOffset.coerceIn(0, content.first.length),
                    sections = sections,
                    text = content.first,
                    sha256 = content.second,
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

    suspend fun saveDisplayProgress(token: String?, edition: String, input: DisplayProgressSave) {
        val (_, grant) = displayGrant(token)
        withEdition(grant, edition) { db, user ->
            val maxLen = db.prepareStatement("SELECT LENGTH(text) FROM reading_resource WHERE edition_id=? AND href=?").use { stmt ->
                stmt.setString(1, edition)
                stmt.setString(2, input.href)
                stmt.executeQuery().use { rows -> if (rows.next()) rows.getInt(1) else throw ReaderFailure("book_not_found") }
            }
            val safeOffset = input.offset.coerceIn(0, maxLen)
            db.prepareStatement("""
                INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision)
                VALUES(?, ?, ?, ?, 1)
                ON CONFLICT(principal_id, edition_id) DO UPDATE SET
                    href = excluded.href,
                    utf16_offset = excluded.utf16_offset,
                    revision = reading_checkpoint.revision + 1
            """).use { stmt ->
                stmt.setString(1, user)
                stmt.setString(2, edition)
                stmt.setString(3, input.href)
                stmt.setInt(4, safeOffset)
                stmt.executeUpdate()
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

    suspend fun runStudyWork(work: StudyWork, provider: LocalReadingProvider): StudyPrompt {
        if (work.profile != provider.profile) throw ReaderFailure("study_profile_changed")
        val grant = if (work.scheduledAt == null) grantForDigest(work.session) else grantForSchedule(work.reader)
        return generateStudyPrompt(grant, work.edition, work.href, provider, scheduled = work.scheduledAt != null)
    }

    private suspend fun generateStudyPrompt(grant: Grant, edition: String, href: String, provider: LocalReadingProvider,
                                            scheduled: Boolean = false): StudyPrompt {
        val source = withEdition(grant, edition) { db, user ->
            requireStudyGrant(db, user, provider.profile, scheduled)
            studySource(db, user, edition, href)
        }
        val prompt = provider.studyPrompt(href, source)
        withEdition(grant, edition) { db, user ->
            requireStudyGrant(db, user, provider.profile, scheduled)
        }
        return prompt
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
        for (item in request.items.distinctBy { it.seriesId }) {
            withBook(grant, item.seriesId) { _, _, _, account ->
                if (!account.canDownload()) throw ReaderFailure("download_denied")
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
        for (item in request.items.distinctBy { it.seriesId }) {
            withBook(grant, item.seriesId) { _, _, _, account ->
                if (!account.canDownload()) throw ReaderFailure("download_denied")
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
        if (chosen == null) {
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
        try {
            val copy = prepareForGrant(grant, job.seriesId)
            val bound = withContext(Dispatchers.IO) {
                store.transaction { db ->
                    if (!canUseProvider(db, grant.id, chosen.profile)) throw ReaderFailure("provider_grant_required")
                    if (job.visibility == "shared" && !isCurator(db, grant.id)) throw ReaderFailure("curator_grant_required")
                    bindMetadataJobEdition(db, job, copy.editionId, copy.sourceSha256, clock.instant().epochSecond)
                }
            }
            if (!bound) return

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
                                    if (text.isNotBlank()) add(Triple(rs.getString(1), rs.getInt(2), text))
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

            var completed = 0
            for ((href, spineIndex, text) in resources) {
                val sliceEnd = text.length.coerceAtMost(800)
                val safeEnd = if (wordperch.reader.validOffsets(text, 0, sliceEnd)) sliceEnd else sliceEnd - 1
                if (safeEnd < 12) continue
                val slice = text.substring(0, safeEnd)
                val generated = chosen.chapterSummary(href, slice, job.language)
                // Revalidate live upstream access and provider grant before publishing each stage.
                withEdition(grant, copy.editionId) { db, user ->
                    if (!canUseProvider(db, user, chosen.profile)) throw ReaderFailure("provider_grant_required")
                    if (job.visibility == "shared" && !isCurator(db, user)) throw ReaderFailure("curator_grant_required")
                    val stillFenced = db.prepareStatement(
                        "SELECT 1 FROM metadata_job WHERE id=? AND state='running' AND fence=?"
                    ).use {
                        it.setString(1, job.id)
                        it.setString(2, job.fence)
                        it.executeQuery().use { rs -> rs.next() }
                    }
                    if (!stillFenced) throw ReaderFailure("metadata_job_fenced")
                    publishEnrichmentRevision(
                        db = db,
                        edition = copy.editionId,
                        audience = job.visibility,
                        ownerPrincipal = user,
                        fieldKey = "chapter/${href.lowercase().replace(Regex("[^a-z0-9_./-]"), "_")}/summary",
                        origin = "generated",
                        valueText = generated.summary,
                        quote = generated.quote,
                        quoteHref = generated.href,
                        quoteStart = generated.start,
                        quoteEnd = generated.end,
                        maxInputSpineIndex = spineIndex,
                        maxInputHref = href,
                        maxInputEndUtf16 = safeEnd,
                        language = job.language,
                        recipe = job.recipe,
                        providerProfile = chosen.profile,
                        protected = false,
                        editorPrincipal = user,
                        now = clock.instant().epochSecond,
                    )
                }
                completed++
            }
            withContext(Dispatchers.IO) {
                store.transaction { db ->
                    finishMetadataJob(db, job, "succeeded", completed, resources.size, null, clock.instant().epochSecond)
                }
            }
        } catch (failure: ReaderFailure) {
            val state = if (failure.reason in setOf("provider_grant_required", "curator_grant_required", "download_denied", "source_changed_reselect")) "blocked" else "failed"
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job, state, 0, 1, failure.reason, clock.instant().epochSecond) }
            }
        } catch (_: KavitaFailure) {
            withContext(Dispatchers.IO) {
                store.transaction { db -> finishMetadataJob(db, job, "failed", 0, 1, "library_unavailable", clock.instant().epochSecond) }
            }
        }
    }

    private suspend fun <T> withEdition(token: String?, edition: String, action: (Connection, String) -> T): T =
        withEdition(grant(token), edition, action)

    private suspend fun <T> withEdition(grant: Grant, edition: String, action: (Connection, String) -> T): T =
        withNamedEdition(grant, edition) { db, user, _ -> action(db, user) }

    private suspend fun <T> withNamedEdition(grant: Grant, edition: String, action: (Connection, String, String) -> T): T {
        val id = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
                    it.setString(1, edition)
                    it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
                }
            }
        } ?: throw ReaderFailure("book_not_found")
        val title = withBook(grant, id) { _, row, _, account ->
            if (!account.canDownload()) throw ReaderFailure("download_denied")
            row.name
        }
        return withContext(Dispatchers.IO) {
            store.transaction { db ->
                if (!stillCurrent(db, grant)) throw ReaderFailure("sign_in_required")
                action(db, grant.id, title)
            }
        }
    }

    private suspend fun <T> withBook(token: String?, id: String, action: suspend (String, KavitaSeries, String, KavitaAccount) -> T): T =
        withBook(grant(token), id, action)

    private suspend fun <T> withBook(grant: Grant, id: String, action: suspend (String, KavitaSeries, String, KavitaAccount) -> T): T {
        val upstreamId = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("SELECT upstream_id FROM library_series WHERE id=? AND connection_id=?").use {
                    it.setString(1, id)
                    it.setString(2, connection)
                    it.executeQuery().use { rows -> if (rows.next()) rows.getInt(1) else null }
                }
            }
        } ?: throw ReaderFailure("book_not_found")
        val result = try {
            withUpstream(grant) { key, libraries, account ->
                val row = try {
                    kavita.detail(key, upstreamId)
                } catch (error: KavitaFailure) {
                    // Some item-level access checks return 401 even for a valid current key.
                    if (error.reason in setOf("upstream_key_rejected", "upstream_access_denied", "upstream_not_found")) {
                        throw ReaderFailure("book_not_found")
                    }
                    throw error
                }
                val label = libraries[row.libraryId] ?: throw ReaderFailure("book_not_found")
                action(key, row, label, account)
            }
        } catch (error: KavitaFailure) {
            if (error.reason == "upstream_not_found") throw ReaderFailure("book_not_found")
            throw error
        }
        val active = withContext(Dispatchers.IO) { store.dataSource.connection.use { stillCurrent(it, grant) } }
        if (!active) throw ReaderFailure("sign_in_required")
        return result
    }

    private suspend fun <T> withUpstream(grant: Grant, action: suspend (String, Map<Int, String>, KavitaAccount) -> T): T {
        val key = cipher.decrypt(grant.encryptedKey, scope(grant.id, grant.upstreamId)).decodeToString()
        try {
            val account = kavita.account(key)
            if (account.id != grant.upstreamId) throw KavitaFailure("upstream_key_rejected")
            val created = account.creation()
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
            val libraries = kavita.libraries(key).associate { it.id to it.name }
            return action(key, libraries, account)
        } catch (reason: KavitaFailure) {
            if (reason.reason == "upstream_key_rejected") withContext(Dispatchers.IO) {
                store.transaction { db ->
                    // A response from an old key must not suspend a newer link.
                    db.prepareStatement("UPDATE library_reader SET active=0 WHERE id=? AND key_ciphertext=?").use {
                        it.setString(1, grant.id)
                        it.setBytes(2, grant.encryptedKey)
                        if (it.executeUpdate() == 1) db.prepareStatement("DELETE FROM reader_session WHERE reader_id=?").use { sessions ->
                            sessions.setString(1, grant.id)
                            sessions.executeUpdate()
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
        (? IS NULL OR EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.verifier=? AND s.expiry>?))
    """).use {
        it.setString(1, grant.id)
        it.setBytes(2, grant.encryptedKey)
        it.setString(3, connection)
        it.setBytes(4, grant.sessionVerifier)
        it.setBytes(5, grant.sessionVerifier)
        it.setLong(6, clock.instant().epochSecond)
        it.executeQuery().use { rows -> rows.next() }
    }

    private fun seriesId(db: Connection, upstreamId: Int): String {
        db.prepareStatement("INSERT OR IGNORE INTO library_series VALUES(?,?,?)").use {
            it.setString(1, UUID.randomUUID().toString())
            it.setString(2, connection)
            it.setInt(3, upstreamId)
            it.executeUpdate()
        }
        return db.prepareStatement("SELECT id FROM library_series WHERE connection_id=? AND upstream_id=?").use {
            it.setString(1, connection)
            it.setInt(2, upstreamId)
            it.executeQuery().use { rows -> check(rows.next()); rows.getString(1) }
        }
    }

    suspend fun signOut(token: String?) {
        if (token == null) return
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                db.prepareStatement("DELETE FROM reader_session WHERE verifier=?").use {
                    it.setBytes(1, verifier(token))
                    it.executeUpdate()
                }
            }
        }
    }

    private suspend fun grant(token: String?): Grant {
        if (token == null || !Regex("[A-Za-z0-9_-]{43}").matches(token)) throw ReaderFailure("sign_in_required")
        return grantForDigest(verifier(token))
    }

    private suspend fun grantForDigest(digest: ByteArray): Grant =
        withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("""
                    SELECT r.id,r.upstream_id,r.name,r.key_ciphertext,r.upstream_created_utc
                    FROM library_reader r JOIN reader_session s ON s.reader_id=r.id
                    JOIN library_active_source a ON a.connection_id=r.connection_id
                    WHERE s.verifier=? AND s.expiry>? AND r.active=1 AND a.connection_id=?
                """).use {
                    it.setBytes(1, digest)
                    it.setLong(2, clock.instant().epochSecond)
                    it.setString(3, connection)
                    it.executeQuery().use { rows ->
                        if (!rows.next()) throw ReaderFailure("sign_in_required")
                        Grant(rows.getString(1), rows.getInt(2), rows.getString(3), rows.getBytes(4), digest, rows.getString(5))
                    }
                }
            }
        }

    private fun scope(id: String, upstreamId: Int) = "$connection/$id/$upstreamId".encodeToByteArray()

    private suspend fun grantForSchedule(reader: String): Grant = withContext(Dispatchers.IO) {
        store.dataSource.connection.use { db ->
            db.prepareStatement("""
                SELECT r.id,r.upstream_id,r.name,r.key_ciphertext,r.upstream_created_utc FROM library_reader r
                JOIN library_active_source a ON a.connection_id=r.connection_id
                WHERE r.id=? AND r.active=1 AND a.connection_id=?
            """).use {
                it.setString(1, reader)
                it.setString(2, connection)
                it.executeQuery().use { rows ->
                    if (!rows.next()) throw ReaderFailure("sign_in_required")
                    Grant(rows.getString(1), rows.getInt(2), rows.getString(3), rows.getBytes(4), null, rows.getString(5))
                }
            }
        }
    }

    private fun requireActiveSource(db: Connection) {
        if (!sourceIsActive(db, connection)) throw ReaderFailure("source_changed")
    }

    private data class ExistingReader(val id: String, val created: String?, val encryptedKey: ByteArray)
    private data class Grant(
        val id: String, val upstreamId: Int, val name: String, val encryptedKey: ByteArray, val sessionVerifier: ByteArray?, val created: String?,
    ) {
        val session: ByteArray get() = checkNotNull(sessionVerifier)
    }

    override fun close() = kavita.close()
}

@Serializable internal data class ReaderProfile(val id: String, val name: String, val role: String)
@Serializable internal data class ReaderCapabilities(val canBrowse: Boolean, val canRead: Boolean, val reason: String?)
@Serializable internal data class ShelfBook(val id: String, val title: String, val library: String)
@Serializable internal data class Shelf(val libraries: List<String>, val books: List<ShelfBook>, val nextCursor: String?)
internal class ReaderFailure(val reason: String) : Exception(reason)
internal data class OriginalEpub(val path: Path, val sha256: String)
