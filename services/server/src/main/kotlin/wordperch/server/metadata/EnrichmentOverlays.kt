package wordperch.server.metadata

import wordperch.server.content.*
import wordperch.server.library.*
import wordperch.server.reading.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.sql.Connection
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

@Serializable internal data class EnrichmentField(
    val fieldKey: String,
    val audience: String,
    val revision: Int,
    val origin: String,
    val valueText: String,
    val quote: String,
    val quoteHref: String,
    val quoteStart: Int,
    val quoteEnd: Int,
    val maxInputSpineIndex: Int,
    val maxInputHref: String,
    val maxInputEndUtf16: Int,
    val language: String,
    val recipe: String,
    val providerProfile: String,
    val protected: Boolean,
    val reviewState: String,
    val pendingCandidateRevision: Int? = null,
    val createdAt: Long,
)

@Serializable internal data class EnrichmentProjection(
    val editionId: String,
    val fields: List<EnrichmentField>,
)

@Serializable internal data class EnrichmentEditRequest(
    val audience: String = "private",
    val expectedRevision: Int,
    val operationId: String,
    val valueText: String? = null,
    val protected: Boolean? = null,
    val acceptCandidateRevision: Int? = null,
)

@Serializable internal data class CuratorGrant(val id: String, val name: String, val curator: Boolean)
@Serializable internal data class CuratorGrantUpdate(val curator: Boolean)

@Serializable internal data class PortableEnrichmentField(
    val fieldKey: String,
    val origin: String,
    val valueText: String,
    val quote: String,
    val quoteHref: String,
    val quoteStart: Int,
    val quoteEnd: Int,
    val maxInputSpineIndex: Int,
    val maxInputHref: String,
    val maxInputEndUtf16: Int,
    val language: String,
    val recipe: String,
    val protected: Boolean,
)

@Serializable internal data class PortableMetadataManifest(
    val format: String = "wordperch-metadata-bundle-v1",
    val mode: String,
    val sourceSha256: String,
    val textVersion: String,
    val fields: List<PortableEnrichmentField>,
)

@Serializable internal data class MetadataExportRequest(
    val editionId: String,
    val mode: String = "filtered", // "filtered" | "curated-full"
    val audience: String = "private",
    val revealSpoilers: Boolean = false,
)

@Serializable internal data class MetadataImportSummary(
    val dryRun: Boolean,
    val bundleSha256: String,
    val create: Int,
    val merge: Int,
    val conflict: Int,
    val protected: Int,
    val skipped: Int,
    val unbound: Int,
    val unboundId: String? = null,
)

private val fieldKeyFormat = Regex("[a-z0-9_./-]{3,160}")
private const val MAX_BUNDLE_ENTRIES = 64
private const val MAX_BUNDLE_EXPANDED_BYTES = 4 * 1024 * 1024

internal fun isCurator(db: Connection, principal: String): Boolean =
    db.prepareStatement("SELECT 1 FROM enrichment_curator_grant WHERE principal_id=?").use {
        it.setString(1, principal)
        it.executeQuery().use { rows -> rows.next() }
    }

internal fun listCuratorGrants(db: Connection, source: String): List<CuratorGrant> =
    db.prepareStatement("""
        SELECT r.id, r.name, g.principal_id IS NOT NULL
        FROM library_reader r
        LEFT JOIN enrichment_curator_grant g ON g.principal_id=r.id
        WHERE r.connection_id=? AND r.active=1
        ORDER BY lower(r.name), r.id
    """).use {
        it.setString(1, source)
        it.executeQuery().use { rows ->
            buildList {
                while (rows.next()) add(CuratorGrant(rows.getString(1), rows.getString(2), rows.getBoolean(3)))
            }
        }
    }

internal fun setCuratorGrant(db: Connection, source: String, principal: String, curator: Boolean, now: Long): CuratorGrant {
    val name = db.prepareStatement("SELECT name FROM library_reader WHERE id=? AND connection_id=? AND active=1").use {
        it.setString(1, principal)
        it.setString(2, source)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    } ?: throw ReaderFailure("provider_reader_not_found")
    if (curator) {
        db.prepareStatement("INSERT OR REPLACE INTO enrichment_curator_grant(principal_id, granted_at) VALUES(?,?)").use {
            it.setString(1, principal)
            it.setLong(2, now)
            it.executeUpdate()
        }
    } else {
        db.prepareStatement("DELETE FROM enrichment_curator_grant WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeUpdate()
        }
        // A later re-grant must never revive a shared request that lost its authority.
        db.prepareStatement("""
            UPDATE metadata_job SET state='cancelled', fence=NULL, lease_until=NULL,
                reason='curator_grant_required', updated_at=?
            WHERE principal_id=? AND visibility='shared' AND state IN ('queued','running')
        """).use {
            it.setLong(1, now)
            it.setString(2, principal)
            it.executeUpdate()
        }
        db.prepareStatement("""
            UPDATE metadata_schedule SET paused=1, etag=lower(hex(randomblob(16))), updated_at=?
            WHERE principal_id=? AND visibility='shared' AND paused=0
        """).use {
            it.setLong(1, now)
            it.setString(2, principal)
            it.executeUpdate()
        }
    }
    return CuratorGrant(principal, name, curator)
}

internal fun spineIndexForHref(db: Connection, edition: String, href: String): Int =
    db.prepareStatement("SELECT min(spine_index) FROM reading_block WHERE edition_id=? AND href=?").use {
        it.setString(1, edition)
        it.setString(2, href)
        it.executeQuery().use { rows ->
            if (!rows.next() || rows.getObject(1) == null) throw ReaderFailure("invalid_anchor")
            rows.getInt(1)
        }
    }

/**
 * Checks whether the reader's contiguous confirmed reading prefix covers every spine resource
 * through maxInputHref and at least maxInputEndUtf16 UTF-16 units in maxInputHref.
 */
internal fun coversInputScope(db: Connection, principal: String, edition: String, maxInputHref: String, maxInputEndUtf16: Int): Boolean {
    if (maxInputHref.isEmpty() || maxInputEndUtf16 <= 0) return true
    val prefix = confirmedPrefix(db, principal, edition, maxInputHref)
    return prefix >= maxInputEndUtf16
}

internal fun publishEnrichmentRevision(
    db: Connection,
    edition: String,
    audience: String,
    ownerPrincipal: String,
    fieldKey: String,
    origin: String,
    valueText: String,
    quote: String,
    quoteHref: String,
    quoteStart: Int,
    quoteEnd: Int,
    maxInputSpineIndex: Int,
    maxInputHref: String,
    maxInputEndUtf16: Int,
    language: String,
    recipe: String,
    providerProfile: String,
    protected: Boolean,
    editorPrincipal: String,
    now: Long,
    operationId: String? = null,
    requestJson: String? = null,
): EnrichmentField {
    require(audience in setOf("private", "shared"))
    require(fieldKeyFormat.matches(fieldKey)) { "Invalid field key." }
    val scopedOwner = if (audience == "shared") "" else ownerPrincipal

    val active = latestPublishedRow(db, edition, audience, scopedOwner, fieldKey)
    val maxRevision = maxRevisionNumber(db, edition, audience, scopedOwner, fieldKey)
    val nextRevision = maxRevision + 1

    // Generated or imported updates never overwrite a protected human edit; record them as candidates.
    val reviewState = if (active != null && active.protected && origin in setOf("generated", "imported")) {
        "candidate"
    } else {
        "published"
    }
    val effectiveProtected = if (reviewState == "candidate") false else protected

    val id = UUID.randomUUID().toString()
    db.prepareStatement("""
        INSERT INTO enrichment_field_revision(
            id, edition_id, audience, owner_principal_id, field_key, revision, origin,
            value_text, quote, quote_href, quote_start, quote_end,
            max_input_spine_index, max_input_href, max_input_end_utf16,
            language, recipe, provider_profile, protected, review_state,
            editor_principal_id, operation_id, request_json, created_at
        ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
    """).use {
        it.setString(1, id)
        it.setString(2, edition)
        it.setString(3, audience)
        it.setString(4, scopedOwner)
        it.setString(5, fieldKey)
        it.setInt(6, nextRevision)
        it.setString(7, origin)
        it.setString(8, valueText)
        it.setString(9, quote)
        it.setString(10, quoteHref)
        it.setInt(11, quoteStart)
        it.setInt(12, quoteEnd)
        it.setInt(13, maxInputSpineIndex)
        it.setString(14, maxInputHref)
        it.setInt(15, maxInputEndUtf16)
        it.setString(16, language)
        it.setString(17, recipe)
        it.setString(18, providerProfile)
        it.setInt(19, if (effectiveProtected) 1 else 0)
        it.setString(20, reviewState)
        it.setString(21, editorPrincipal)
        if (operationId == null) it.setNull(22, java.sql.Types.VARCHAR) else it.setString(22, operationId)
        if (requestJson == null) it.setNull(23, java.sql.Types.VARCHAR) else it.setString(23, requestJson)
        it.setLong(24, now)
        it.executeUpdate()
    }
    return EnrichmentField(
        fieldKey, audience, nextRevision, origin, valueText, quote, quoteHref, quoteStart, quoteEnd,
        maxInputSpineIndex, maxInputHref, maxInputEndUtf16, language, recipe, providerProfile,
        effectiveProtected, reviewState, pendingCandidateRevision = null, createdAt = now,
    )
}

internal fun readEnrichments(
    db: Connection,
    principal: String,
    edition: String,
    revealAllForCurator: Boolean = false,
): EnrichmentProjection {
    val rows = db.prepareStatement("""
        SELECT audience, owner_principal_id, field_key, revision, origin, value_text,
               quote, quote_href, quote_start, quote_end,
               max_input_spine_index, max_input_href, max_input_end_utf16,
               language, recipe, provider_profile, protected, review_state, created_at
        FROM enrichment_field_revision
        WHERE edition_id=? AND (audience='shared' OR (audience='private' AND owner_principal_id=?))
        ORDER BY audience, field_key, revision DESC
    """).use {
        it.setString(1, edition)
        it.setString(2, principal)
        it.executeQuery().use { rs ->
            buildList {
                while (rs.next()) {
                    add(EnrichmentField(
                        fieldKey = rs.getString(3),
                        audience = rs.getString(1),
                        revision = rs.getInt(4),
                        origin = rs.getString(5),
                        valueText = rs.getString(6),
                        quote = rs.getString(7),
                        quoteHref = rs.getString(8),
                        quoteStart = rs.getInt(9),
                        quoteEnd = rs.getInt(10),
                        maxInputSpineIndex = rs.getInt(11),
                        maxInputHref = rs.getString(12),
                        maxInputEndUtf16 = rs.getInt(13),
                        language = rs.getString(14),
                        recipe = rs.getString(15),
                        providerProfile = rs.getString(16),
                        protected = rs.getInt(17) == 1,
                        reviewState = rs.getString(18),
                        createdAt = rs.getLong(19),
                    ))
                }
            }
        }
    }
    val grouped = rows.groupBy { it.audience to it.fieldKey }
    val visible = buildList {
        for ((_, revisions) in grouped) {
            val active = revisions.firstOrNull { it.reviewState == "published" } ?: continue
            if (!revealAllForCurator && !coversInputScope(db, principal, edition, active.maxInputHref, active.maxInputEndUtf16)) {
                continue
            }
            val latestCandidate = revisions.firstOrNull { it.reviewState == "candidate" && it.revision > active.revision }
                ?.takeIf { candidate ->
                    revealAllForCurator || coversInputScope(db, principal, edition, candidate.maxInputHref, candidate.maxInputEndUtf16)
                }
            add(active.copy(pendingCandidateRevision = latestCandidate?.revision))
        }
    }
    return EnrichmentProjection(edition, visible.sortedWith(compareBy({ it.maxInputSpineIndex }, { it.fieldKey }, { it.audience })))
}

internal fun editEnrichmentField(
    db: Connection,
    principal: String,
    edition: String,
    fieldKey: String,
    request: EnrichmentEditRequest,
    now: Long,
): EnrichmentField {
    if (!fieldKeyFormat.matches(fieldKey)) throw ReaderFailure("invalid_enrichment_edit")
    if (request.audience !in setOf("private", "shared")) throw ReaderFailure("invalid_enrichment_edit")
    if (request.audience == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
    val scopedOwner = if (request.audience == "shared") "" else principal
    val serialized = Json.encodeToString(request)

    // Idempotent replay check.
    db.prepareStatement("""
        SELECT revision, origin, value_text, quote, quote_href, quote_start, quote_end,
               max_input_spine_index, max_input_href, max_input_end_utf16,
               language, recipe, provider_profile, protected, review_state, created_at, request_json
        FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=? AND operation_id=?
    """).use {
        it.setString(1, edition)
        it.setString(2, request.audience)
        it.setString(3, scopedOwner)
        it.setString(4, fieldKey)
        it.setString(5, request.operationId)
        it.executeQuery().use { rs ->
            if (rs.next()) {
                if (rs.getString(17) != serialized) throw ReaderFailure("operation_reused")
                return EnrichmentField(
                    fieldKey, request.audience, rs.getInt(1), rs.getString(2), rs.getString(3),
                    rs.getString(4), rs.getString(5), rs.getInt(6), rs.getInt(7),
                    rs.getInt(8), rs.getString(9), rs.getInt(10),
                    rs.getString(11), rs.getString(12), rs.getString(13),
                    rs.getInt(14) == 1, rs.getString(15), null, rs.getLong(16),
                )
            }
        }
    }

    val active = latestPublishedRow(db, edition, request.audience, scopedOwner, fieldKey)
        ?: throw ReaderFailure("enrichment_not_found")
    if (active.revision != request.expectedRevision) throw ReaderFailure("enrichment_conflict")

    if (request.acceptCandidateRevision != null) {
        val candidate = loadRevisionRow(db, edition, request.audience, scopedOwner, fieldKey, request.acceptCandidateRevision)
            ?: throw ReaderFailure("enrichment_not_found")
        if (candidate.reviewState != "candidate") throw ReaderFailure("invalid_enrichment_edit")
        val nextProtected = request.protected ?: false
        return publishEnrichmentRevision(
            db, edition, request.audience, principal, fieldKey,
            origin = candidate.origin, valueText = candidate.valueText,
            quote = candidate.quote, quoteHref = candidate.quoteHref,
            quoteStart = candidate.quoteStart, quoteEnd = candidate.quoteEnd,
            maxInputSpineIndex = candidate.maxInputSpineIndex,
            maxInputHref = candidate.maxInputHref, maxInputEndUtf16 = candidate.maxInputEndUtf16,
            language = candidate.language, recipe = candidate.recipe,
            providerProfile = candidate.providerProfile,
            protected = nextProtected, editorPrincipal = principal, now = now,
            operationId = request.operationId, requestJson = serialized,
        )
    }

    val updatedText = request.valueText?.trim() ?: active.valueText
    if (updatedText.length !in 1..2000 || updatedText.any(Char::isISOControl)) {
        throw ReaderFailure("invalid_enrichment_edit")
    }
    // Human edits protect the field by default unless explicitly unlocked.
    val nextProtected = request.protected ?: true
    return publishEnrichmentRevision(
        db, edition, request.audience, principal, fieldKey,
        origin = "human", valueText = updatedText,
        quote = active.quote, quoteHref = active.quoteHref,
        quoteStart = active.quoteStart, quoteEnd = active.quoteEnd,
        maxInputSpineIndex = active.maxInputSpineIndex,
        maxInputHref = active.maxInputHref, maxInputEndUtf16 = active.maxInputEndUtf16,
        language = active.language, recipe = active.recipe,
        providerProfile = "",
        protected = nextProtected, editorPrincipal = principal, now = now,
        operationId = request.operationId, requestJson = serialized,
    )
}

internal fun exportEnrichmentBundle(
    db: Connection,
    principal: String,
    request: MetadataExportRequest,
): ByteArray {
    if (request.mode !in setOf("filtered", "curated-full")) throw ReaderFailure("invalid_enrichment_export")
    if (request.audience !in setOf("private", "shared")) throw ReaderFailure("invalid_enrichment_export")
    val revealAll = if (request.mode == "curated-full") {
        if (!request.revealSpoilers) throw ReaderFailure("spoiler_consent_required")
        if (request.audience == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
        true
    } else false

    val (sourceSha256, textVersion) = db.prepareStatement(
        "SELECT source_sha256, text_version FROM reading_edition WHERE id=?"
    ).use {
        it.setString(1, request.editionId)
        it.executeQuery().use { rs ->
            if (!rs.next()) throw ReaderFailure("book_not_found")
            rs.getString(1) to rs.getString(2)
        }
    }

    val projection = readEnrichments(db, principal, request.editionId, revealAllForCurator = revealAll)
    val fields = projection.fields
        .filter { it.audience == request.audience }
        .map { f ->
            PortableEnrichmentField(
                f.fieldKey, f.origin, f.valueText, f.quote, f.quoteHref, f.quoteStart, f.quoteEnd,
                f.maxInputSpineIndex, f.maxInputHref, f.maxInputEndUtf16, f.language, f.recipe, f.protected,
            )
        }
    val manifest = PortableMetadataManifest(
        format = "wordperch-metadata-bundle-v1",
        mode = request.mode,
        sourceSha256 = sourceSha256,
        textVersion = textVersion,
        fields = fields,
    )
    val bytes = ByteArrayOutputStream()
    ZipOutputStream(bytes).use { zip ->
        val entry = ZipEntry("manifest.json")
        entry.time = 0L
        zip.putNextEntry(entry)
        zip.write(Json.encodeToString(manifest).encodeToByteArray())
        zip.closeEntry()
    }
    return bytes.toByteArray()
}

internal fun importEnrichmentBundle(
    db: Connection,
    principal: String,
    zipBytes: ByteArray,
    audience: String,
    dryRun: Boolean,
    operationId: String?,
    now: Long,
): MetadataImportSummary {
    if (audience !in setOf("private", "shared")) throw ReaderFailure("invalid_enrichment_import")
    if (audience == "shared" && !isCurator(db, principal)) throw ReaderFailure("curator_grant_required")
    val bundleSha = sha256(zipBytes)

    if (!dryRun) {
        val op = operationId ?: throw ReaderFailure("invalid_enrichment_import")
        db.prepareStatement(
            "SELECT bundle_sha256, result_json FROM metadata_import_receipt WHERE principal_id=? AND operation_id=?"
        ).use {
            it.setString(1, principal)
            it.setString(2, op)
            it.executeQuery().use { rs ->
                if (rs.next()) {
                    if (rs.getString(1) != bundleSha) throw ReaderFailure("operation_reused")
                    return Json.decodeFromString<MetadataImportSummary>(rs.getString(2))
                }
            }
        }
    }

    val manifest = parseSafeMetadataBundle(zipBytes)
    if (manifest.format != "wordperch-metadata-bundle-v1") throw ReaderFailure("unsupported_metadata_bundle")

    val matchedEdition = db.prepareStatement(
        "SELECT id FROM reading_edition WHERE source_sha256=? AND text_version=? LIMIT 1"
    ).use {
        it.setString(1, manifest.sourceSha256)
        it.setString(2, manifest.textVersion)
        it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) else null }
    }

    if (matchedEdition == null) {
        val unboundId = if (dryRun) null else {
            val id = UUID.randomUUID().toString()
            db.prepareStatement(
                "INSERT INTO metadata_unbound_import(id, principal_id, source_sha256, text_version, manifest_json, created_at) VALUES(?,?,?,?,?,?)"
            ).use {
                it.setString(1, id)
                it.setString(2, principal)
                it.setString(3, manifest.sourceSha256)
                it.setString(4, manifest.textVersion)
                it.setString(5, Json.encodeToString(manifest))
                it.setLong(6, now)
                it.executeUpdate()
            }
            id
        }
        val summary = MetadataImportSummary(dryRun, bundleSha, 0, 0, 0, 0, 0, manifest.fields.size, unboundId)
        if (!dryRun && operationId != null) recordImportReceipt(db, principal, operationId, bundleSha, summary, now)
        return summary
    }

    val scopedOwner = if (audience == "shared") "" else principal
    var created = 0
    var merged = 0
    var conflict = 0
    var protectedCount = 0
    var skipped = 0

    for (incoming in manifest.fields) {
        if (!fieldKeyFormat.matches(incoming.fieldKey)) throw ReaderFailure("invalid_enrichment_import")
        // Verify cited quote locally against the matched edition's canonical text.
        if (incoming.quoteHref.isNotEmpty()) {
            val text = evidenceText(db, matchedEdition, incoming.quoteHref)
            if (!wordperch.reader.validOffsets(text, incoming.quoteStart, incoming.quoteEnd) ||
                text.substring(incoming.quoteStart, incoming.quoteEnd) != incoming.quote
            ) {
                conflict++
                continue
            }
        }
        val existing = latestPublishedRow(db, matchedEdition, audience, scopedOwner, incoming.fieldKey)
        if (existing != null && existing.valueText == incoming.valueText && existing.quote == incoming.quote &&
            existing.maxInputHref == incoming.maxInputHref && existing.maxInputEndUtf16 == incoming.maxInputEndUtf16
        ) {
            skipped++
            continue
        }
        if (existing != null && existing.protected) {
            protectedCount++
            if (!dryRun) {
                publishEnrichmentRevision(
                    db, matchedEdition, audience, principal, incoming.fieldKey,
                    origin = "imported", valueText = incoming.valueText,
                    quote = incoming.quote, quoteHref = incoming.quoteHref,
                    quoteStart = incoming.quoteStart, quoteEnd = incoming.quoteEnd,
                    maxInputSpineIndex = incoming.maxInputSpineIndex,
                    maxInputHref = incoming.maxInputHref, maxInputEndUtf16 = incoming.maxInputEndUtf16,
                    language = incoming.language, recipe = incoming.recipe,
                    providerProfile = "", protected = false, editorPrincipal = principal, now = now,
                )
            }
            continue
        }
        if (existing == null) created++ else merged++
        if (!dryRun) {
            publishEnrichmentRevision(
                db, matchedEdition, audience, principal, incoming.fieldKey,
                origin = "imported", valueText = incoming.valueText,
                quote = incoming.quote, quoteHref = incoming.quoteHref,
                quoteStart = incoming.quoteStart, quoteEnd = incoming.quoteEnd,
                maxInputSpineIndex = incoming.maxInputSpineIndex,
                maxInputHref = incoming.maxInputHref, maxInputEndUtf16 = incoming.maxInputEndUtf16,
                language = incoming.language, recipe = incoming.recipe,
                providerProfile = "", protected = incoming.protected, editorPrincipal = principal, now = now,
            )
        }
    }

    val summary = MetadataImportSummary(dryRun, bundleSha, created, merged, conflict, protectedCount, skipped, 0)
    if (!dryRun && operationId != null) recordImportReceipt(db, principal, operationId, bundleSha, summary, now)
    return summary
}

private fun parseSafeMetadataBundle(zipBytes: ByteArray): PortableMetadataManifest {
    var entries = 0
    var totalExpanded = 0
    var manifestJson: String? = null
    try {
        ZipInputStream(ByteArrayInputStream(zipBytes)).use { zip ->
            while (true) {
                val entry = zip.nextEntry ?: break
                entries++
                if (entries > MAX_BUNDLE_ENTRIES) throw ReaderFailure("invalid_enrichment_import")
                val name = entry.name
                if (name.startsWith("/") || name.contains("..") || name.contains("\\")) {
                    throw ReaderFailure("invalid_enrichment_import")
                }
                val buffer = ByteArrayOutputStream()
                val chunk = ByteArray(4096)
                while (true) {
                    val read = zip.read(chunk)
                    if (read < 0) break
                    totalExpanded += read
                    if (totalExpanded > MAX_BUNDLE_EXPANDED_BYTES) throw ReaderFailure("invalid_enrichment_import")
                    buffer.write(chunk, 0, read)
                }
                if (name == "manifest.json") {
                    manifestJson = buffer.toByteArray().decodeToString(throwOnInvalidSequence = true)
                }
            }
        }
    } catch (failure: ReaderFailure) {
        throw failure
    } catch (_: Exception) {
        throw ReaderFailure("invalid_enrichment_import")
    }
    val raw = manifestJson ?: throw ReaderFailure("invalid_enrichment_import")
    return try {
        Json.decodeFromString<PortableMetadataManifest>(raw)
    } catch (_: IllegalArgumentException) {
        throw ReaderFailure("invalid_enrichment_import")
    }
}

private fun recordImportReceipt(
    db: Connection, principal: String, operationId: String, bundleSha: String,
    summary: MetadataImportSummary, now: Long,
) {
    db.prepareStatement(
        "INSERT INTO metadata_import_receipt(principal_id, operation_id, bundle_sha256, result_json, created_at) VALUES(?,?,?,?,?)"
    ).use {
        it.setString(1, principal)
        it.setString(2, operationId)
        it.setString(3, bundleSha)
        it.setString(4, Json.encodeToString(summary))
        it.setLong(5, now)
        it.executeUpdate()
    }
}

private fun maxRevisionNumber(db: Connection, edition: String, audience: String, owner: String, fieldKey: String): Int =
    db.prepareStatement("""
        SELECT coalesce(max(revision), 0) FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=?
    """).use {
        it.setString(1, edition)
        it.setString(2, audience)
        it.setString(3, owner)
        it.setString(4, fieldKey)
        it.executeQuery().use { rs -> check(rs.next()); rs.getInt(1) }
    }

private fun latestPublishedRow(db: Connection, edition: String, audience: String, owner: String, fieldKey: String): EnrichmentField? =
    db.prepareStatement("""
        SELECT revision, origin, value_text, quote, quote_href, quote_start, quote_end,
               max_input_spine_index, max_input_href, max_input_end_utf16,
               language, recipe, provider_profile, protected, review_state, created_at
        FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=? AND review_state='published'
        ORDER BY revision DESC LIMIT 1
    """).use {
        it.setString(1, edition)
        it.setString(2, audience)
        it.setString(3, owner)
        it.setString(4, fieldKey)
        it.executeQuery().use { rs ->
            if (!rs.next()) null else EnrichmentField(
                fieldKey, audience, rs.getInt(1), rs.getString(2), rs.getString(3),
                rs.getString(4), rs.getString(5), rs.getInt(6), rs.getInt(7),
                rs.getInt(8), rs.getString(9), rs.getInt(10),
                rs.getString(11), rs.getString(12), rs.getString(13),
                rs.getInt(14) == 1, rs.getString(15), null, rs.getLong(16),
            )
        }
    }

private fun loadRevisionRow(
    db: Connection, edition: String, audience: String, owner: String, fieldKey: String, revision: Int,
): EnrichmentField? =
    db.prepareStatement("""
        SELECT revision, origin, value_text, quote, quote_href, quote_start, quote_end,
               max_input_spine_index, max_input_href, max_input_end_utf16,
               language, recipe, provider_profile, protected, review_state, created_at
        FROM enrichment_field_revision
        WHERE edition_id=? AND audience=? AND owner_principal_id=? AND field_key=? AND revision=?
    """).use {
        it.setString(1, edition)
        it.setString(2, audience)
        it.setString(3, owner)
        it.setString(4, fieldKey)
        it.setInt(5, revision)
        it.executeQuery().use { rs ->
            if (!rs.next()) null else EnrichmentField(
                fieldKey, audience, rs.getInt(1), rs.getString(2), rs.getString(3),
                rs.getString(4), rs.getString(5), rs.getInt(6), rs.getInt(7),
                rs.getInt(8), rs.getString(9), rs.getInt(10),
                rs.getString(11), rs.getString(12), rs.getString(13),
                rs.getInt(14) == 1, rs.getString(15), null, rs.getLong(16),
            )
        }
    }
