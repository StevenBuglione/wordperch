package wordperch.server

import java.sql.Connection
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

@Serializable
internal data class DisplayCinemaBook(
    val id: String,
    val title: String,
    val library: String,
    val author: String? = null,
    val editionId: String? = null,
    val sectionHref: String? = null,
    val progressPercent: Int = 0,
    val coverPath: String,
)

@Serializable
internal data class DisplayCinemaNote(
    val id: String,
    val title: String,
    val bookTitle: String,
    val chapter: String,
    val body: String,
    val createdAt: Long,
)

@Serializable
internal data class DisplayCinemaBoard(
    val id: String,
    val title: String,
    val kind: String,
    val bookTitle: String,
    val subtitle: String,
    val createdAt: Long,
)

@Serializable
internal data class DisplayCinemaHome(
    val deviceName: String,
    val readerName: String,
    val canRead: Boolean,
    val featured: DisplayCinemaBook? = null,
    val books: List<DisplayCinemaBook>,
    val notes: List<DisplayCinemaNote>,
    val boards: List<DisplayCinemaBoard>,
    val presentation: DisplayPresentationView? = null,
)

@Serializable
internal data class DisplaySectionInfo(val href: String, val index: Int, val length: Int)

@Serializable
internal data class DisplayBookOpen(
    val editionId: String,
    val title: String,
    val author: String? = null,
    val href: String,
    val offset: Int,
    val sections: List<DisplaySectionInfo>,
    val text: String,
    val sha256: String,
)

@Serializable
internal data class DisplaySectionContent(val href: String, val text: String, val sha256: String)

@Serializable
internal data class DisplayProgressSave(val href: String, val offset: Int)

@Serializable
internal data class DisplayEnrichmentItem(
    val fieldKey: String,
    val title: String,
    val category: String,
    val valueText: String,
    val quote: String,
    val quoteHref: String,
)

@Serializable
internal data class DisplayBookDetail(
    val book: DisplayCinemaBook,
    val canRead: Boolean,
    val sections: List<DisplaySectionInfo>,
    val enrichments: List<DisplayEnrichmentItem>,
    val notes: List<DisplayCinemaNote>,
    val boards: List<DisplayCinemaBoard>,
)

internal fun enrichmentCategory(fieldKey: String): String = when {
    fieldKey.contains("recap", ignoreCase = true) || fieldKey.contains("summary", ignoreCase = true) -> "Chapter recap"
    fieldKey.contains("cast", ignoreCase = true) || fieldKey.contains("character", ignoreCase = true) -> "The cast"
    fieldKey.contains("quiz", ignoreCase = true) || fieldKey.contains("question", ignoreCase = true) -> "Chapter quiz"
    else -> "Book guide"
}

internal fun loadBookDetail(
    db: Connection,
    principal: String,
    book: DisplayCinemaBook,
    canRead: Boolean,
): DisplayBookDetail {
    val editionId = book.editionId
    val sections = if (editionId != null) {
        val list = ArrayList<DisplaySectionInfo>()
        var idx = 0
        db.prepareStatement("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid").use { stmt ->
            stmt.setString(1, editionId)
            stmt.executeQuery().use { rows ->
                while (rows.next()) list.add(DisplaySectionInfo(rows.getString(1), idx++, rows.getInt(2)))
            }
        }
        list
    } else emptyList()

    val enrichments = if (editionId != null) {
        readEnrichments(db, principal, editionId, revealAllForCurator = false).fields.map { field ->
            DisplayEnrichmentItem(
                fieldKey = field.fieldKey,
                title = field.fieldKey.replace('_', ' ').replaceFirstChar { it.uppercase() },
                category = enrichmentCategory(field.fieldKey),
                valueText = field.valueText,
                quote = field.quote,
                quoteHref = field.quoteHref,
            )
        }
    } else emptyList()

    val notes = if (editionId != null) {
        val list = ArrayList<DisplayCinemaNote>()
        db.prepareStatement("""
            SELECT id, href, content, created_at
            FROM saved_study_note
            WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC
            LIMIT 24
        """).use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, editionId)
            stmt.executeQuery().use { rows ->
                while (rows.next()) {
                    val rawBody = rows.getString(3).trim()
                    val firstLine = rawBody.lineSequence().firstOrNull()?.trim()?.removePrefix("#")?.trim().orEmpty()
                    list.add(
                        DisplayCinemaNote(
                            id = rows.getString(1),
                            title = firstLine.ifEmpty { "Study note" }.take(80),
                            bookTitle = book.title,
                            chapter = rows.getString(2),
                            body = rawBody.take(480),
                            createdAt = rows.getLong(4),
                        )
                    )
                }
            }
        }
        list
    } else emptyList()

    val boards = loadDisplayBoards(db, principal, 24).filter {
        it.bookTitle.equals(book.title, ignoreCase = true)
    }

    return DisplayBookDetail(book, canRead, sections, enrichments, notes, boards)
}

private val cinemaJson = Json { ignoreUnknownKeys = true }

internal data class EditionSummary(
    val editionId: String,
    val author: String?,
    val sectionHref: String?,
    val progressPercent: Int,
    val hasCheckpoint: Boolean,
)

internal fun loadEditionSummaries(db: Connection, principal: String, seriesIds: List<String>): Map<String, EditionSummary> {
    if (seriesIds.isEmpty()) return emptyMap()
    val result = LinkedHashMap<String, EditionSummary>()
    for (seriesId in seriesIds) {
        val edition = db.prepareStatement("""
            SELECT e.id, m.fields, c.href, c.utf16_offset
            FROM reading_edition e
            LEFT JOIN edition_metadata m ON m.edition_id = e.id
            LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
            WHERE e.series_id = ?
            ORDER BY (c.revision IS NOT NULL) DESC, e.rowid DESC
            LIMIT 1
        """).use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, seriesId)
            stmt.executeQuery().use { rows ->
                if (!rows.next()) null else {
                    val editionId = rows.getString(1)
                    val metaJson = rows.getString(2)
                    val ckHref = rows.getString(3)
                    val ckOffset = if (ckHref != null) rows.getInt(4) else 0
                    val author = metaJson?.let { raw ->
                        runCatching {
                            cinemaJson.parseToJsonElement(raw).jsonObject["creators"]?.jsonArray
                                ?.firstOrNull()?.jsonPrimitive?.content
                        }.getOrNull()
                    }
                    val pct = if (ckHref != null) computeProgressPercent(db, editionId, ckHref, ckOffset) else 0
                    EditionSummary(editionId, author, ckHref, pct, ckHref != null)
                }
            }
        }
        if (edition != null) result[seriesId] = edition
    }
    return result
}

private fun computeProgressPercent(db: Connection, editionId: String, href: String, offset: Int): Int {
    var total = 0L
    var read = 0L
    var found = false
    db.prepareStatement("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid").use { stmt ->
        stmt.setString(1, editionId)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val rowHref = rows.getString(1)
                val len = rows.getLong(2).coerceAtLeast(0L)
                if (!found) {
                    if (rowHref == href) {
                        read += offset.toLong().coerceIn(0L, len)
                        found = true
                    } else {
                        read += len
                    }
                }
                total += len
            }
        }
    }
    if (total <= 0L) return 0
    return ((read * 100L) / total).toInt().coerceIn(0, 100)
}

internal fun loadDisplayNotes(db: Connection, principal: String, limit: Int = 24): List<DisplayCinemaNote> {
    val notes = ArrayList<DisplayCinemaNote>()
    db.prepareStatement("""
        SELECT n.id, n.href, n.content, n.created_at, COALESCE(m.fields, '')
        FROM saved_study_note n
        LEFT JOIN edition_metadata m ON m.edition_id = n.edition_id
        WHERE n.principal_id = ?
        ORDER BY n.created_at DESC
        LIMIT ?
    """).use { stmt ->
        stmt.setString(1, principal)
        stmt.setInt(2, limit)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val rawBody = rows.getString(3).trim()
                val firstLine = rawBody.lineSequence().firstOrNull()?.trim()?.removePrefix("#")?.trim().orEmpty()
                val title = firstLine.ifEmpty { "Study note" }.take(80)
                val metaRaw = rows.getString(5)
                val bookTitle = if (metaRaw.isNotEmpty()) {
                    runCatching { cinemaJson.parseToJsonElement(metaRaw).jsonObject["title"]?.jsonPrimitive?.content }.getOrNull()
                } else null
                notes.add(
                    DisplayCinemaNote(
                        id = rows.getString(1),
                        title = title,
                        bookTitle = bookTitle ?: "Saved study note",
                        chapter = rows.getString(2),
                        body = rawBody.take(360),
                        createdAt = rows.getLong(4),
                    )
                )
            }
        }
    }
    db.prepareStatement("""
        SELECT id, vault_path, content_markdown, created_at
        FROM legacy_markdown_note
        WHERE principal_id = ? AND status = 'imported'
        ORDER BY created_at DESC
        LIMIT ?
    """).use { stmt ->
        stmt.setString(1, principal)
        stmt.setInt(2, limit)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val md = rows.getString(3).trim()
                val heading = md.lineSequence().firstOrNull { it.trim().startsWith("#") }
                    ?.trim()?.trimStart('#')?.trim()
                    ?: rows.getString(2).substringAfterLast('/').removeSuffix(".md")
                notes.add(
                    DisplayCinemaNote(
                        id = rows.getString(1),
                        title = heading.ifEmpty { "Note" }.take(80),
                        bookTitle = "Vault note",
                        chapter = rows.getString(2),
                        body = md.take(360),
                        createdAt = rows.getLong(4),
                    )
                )
            }
        }
    }
    return notes.sortedByDescending { it.createdAt }.take(limit)
}

internal fun loadDisplayBoards(db: Connection, principal: String, limit: Int = 24): List<DisplayCinemaBoard> {
    val boards = ArrayList<DisplayCinemaBoard>()
    db.prepareStatement("""
        SELECT id, scene_json, created_at
        FROM legacy_board
        WHERE principal_id = ?
        ORDER BY created_at DESC
        LIMIT ?
    """).use { stmt ->
        stmt.setString(1, principal)
        stmt.setInt(2, limit)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val obj = runCatching { cinemaJson.parseToJsonElement(rows.getString(2)).jsonObject }.getOrNull()
                boards.add(
                    DisplayCinemaBoard(
                        id = rows.getString(1),
                        title = obj?.get("title")?.jsonPrimitive?.content ?: "Saved board",
                        kind = obj?.get("kind")?.jsonPrimitive?.content ?: "Board",
                        bookTitle = obj?.get("sourceTitle")?.jsonPrimitive?.content ?: "WordPerch",
                        subtitle = obj?.get("subtitle")?.jsonPrimitive?.content ?: "",
                        createdAt = rows.getLong(3),
                    )
                )
            }
        }
    }
    return boards
}
