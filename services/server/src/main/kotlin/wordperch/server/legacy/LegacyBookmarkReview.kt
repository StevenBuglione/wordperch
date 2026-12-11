package wordperch.server.legacy

import java.sql.Connection
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull

@Serializable internal data class LegacyBookmarkReview(
    val record: Int,
    val disposition: String,
    val sourceSha256: String? = null,
    val legacyIndex: Int? = null,
    val legacyUtf16Offset: Int? = null,
)

@Serializable internal data class LegacyReview(
    val inventory: LegacyInventory,
    val bookmarks: List<LegacyBookmarkReview>,
)

internal fun reviewLegacyBookmarks(db: Connection): List<LegacyBookmarkReview> {
    val columns = db.createStatement().use { statement ->
        statement.executeQuery("PRAGMA table_info(books)").use { rows ->
            buildSet { while (rows.next()) add(rows.getString("name")) }
        }
    }
    val progressColumns = db.createStatement().use { statement ->
        statement.executeQuery("PRAGMA table_info(progress)").use { rows ->
            buildSet { while (rows.next()) add(rows.getString("name")) }
        }
    }
    require(setOf("id", "payload").all(progressColumns::contains)) { "Unrecognized V1 progress schema." }
    val hasFingerprint = setOf("id", "sha").all(columns::contains)
    val query = if (hasFingerprint) """
        SELECT length(p.payload), CASE WHEN length(p.payload)<=32768 THEN p.payload END, b.sha
        FROM progress p LEFT JOIN books b ON p.id=b.id ORDER BY p.id LIMIT 10001
    """ else """
        SELECT length(p.payload), CASE WHEN length(p.payload)<=32768 THEN p.payload END, NULL
        FROM progress p ORDER BY p.id LIMIT 10001
    """
    return db.createStatement().use { statement ->
        statement.executeQuery(query).use { rows ->
            buildList {
                while (rows.next()) {
                    require(size < 10_000) { "The dry run supports at most 10,000 bookmark records per archive." }
                    val record = size + 1
                    val payload = rows.getString(2)
                    val expected = rows.getString(3)?.takeIf { it.matches(Regex("[a-f0-9]{64}")) }
                    add(reviewBookmark(record, payload, expected))
                }
            }
        }
    }
}

private fun reviewBookmark(record: Int, input: String?, digest: String?): LegacyBookmarkReview {
    val payload = try {
        input?.let(Json::parseToJsonElement) as? JsonObject
    } catch (_: IllegalArgumentException) {
        null
    } ?: return LegacyBookmarkReview(record, "invalid_payload")
    val index = (payload["index"] as? JsonPrimitive)?.intOrNull?.takeIf { it >= 0 }
    val offset = (payload["textOffset"] as? JsonPrimitive)?.intOrNull?.takeIf { it >= 0 }
    val declared = (payload["edition"] as? JsonPrimitive)?.takeIf(JsonPrimitive::isString)?.content
    val disposition = when {
        index == null -> "invalid_legacy_index"
        payload.containsKey("textOffset") && offset == null -> "invalid_legacy_offset"
        offset == null -> "coarse_position"
        digest == null -> "verified_epub_required"
        declared != null && declared != digest -> "edition_digest_conflict"
        else -> "reanchor_review_required"
    }
    return LegacyBookmarkReview(record, disposition, digest, index, offset)
}
