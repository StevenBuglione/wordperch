package wordperch.server.assistant

import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.sql.Connection
import java.util.UUID

@Serializable internal data class AssistantCandidateOption(
    val optionId: String,
    val ordinal: Int,
    val label: String,
    val seriesId: String? = null,
    val editionId: String? = null,
    val href: String? = null,
    val requestedWpm: Int? = null,
)

@Serializable internal data class AssistantTurnRequest(
    val query: String,
    val editionId: String? = null,
    val href: String = "",
    val offset: Int = 0,
    val screenRevision: Int = 0,
    val targetDisplayId: String? = null,
    val pendingTurnId: String? = null,
    val temporaryChapterHref: String? = null,
    val assistantName: String = "Jeff",
    val operationId: String? = null,
    val availableCandidates: List<AssistantCandidateOption> = emptyList(),
)

@Serializable internal data class AssistantActionReceipt(
    val action: String,
    val appliedWpm: Int? = null,
    val chosenSeriesId: String? = null,
    val chosenEditionId: String? = null,
    val chosenHref: String? = null,
    val presentationRevision: Int? = null,
    val cancelled: Boolean = false,
)

@Serializable internal data class AssistantCitation(
    val editionId: String,
    val href: String,
    val start: Int,
    val end: Int,
    val quote: String,
)

@Serializable internal data class AssistantTurnResponse(
    val turnId: String,
    val assistantName: String,
    val intent: String,
    val reply: String,
    val citations: List<AssistantCitation> = emptyList(),
    val receipt: AssistantActionReceipt? = null,
    val pendingOptions: List<AssistantCandidateOption> = emptyList(),
    val pendingExpiresAt: Long? = null,
    val usedTemporaryChapter: String? = null,
)

@Serializable internal data class DisplayPresentationView(
    val displayId: String,
    val editionId: String? = null,
    val revision: Int,
    val componentKind: String,
    val title: String,
    val quote: String,
    val href: String,
    val start: Int,
    val end: Int,
    val draftText: String,
    val noteId: String? = null,
    val noteRevision: Int? = null,
    val ackRevision: Int,
    val updatedAt: Long,
)

@Serializable internal data class AudioTicketView(
    val id: String,
    val deviceId: String,
    val turnId: String,
    val mediaSha256: String,
    val expiresAt: Long,
)

internal val paceRegex = Regex("""(?i)\b(?:(?:set\s+pace|pace|wpm)\s*(?:to)?\s*(\d{2,4})|(\d{2,4})\s*wpm)\b""")
internal val chapterRegex = Regex("""(?i)\bchapter\s+(\d{1,3})\b""")
internal val ordinalWords = mapOf("first" to 1, "1st" to 1, "one" to 1, "1" to 1, "second" to 2, "2nd" to 2, "two" to 2, "2" to 2, "third" to 3, "3rd" to 3, "three" to 3, "3" to 3)
internal val ordinalRegex = Regex("""(?i)\b(?:the\s+)?(first|1st|one|second|2nd|two|third|3rd|three|[1-9])\b""")

internal fun executeAssistantTurn(
    db: Connection,
    principal: String,
    request: AssistantTurnRequest,
    now: Long,
): AssistantTurnResponse {
    val query = request.query.trim()
    if (query.isEmpty() || query.length > 1000 || query.any(Char::isISOControl)) {
        throw ReaderFailure("invalid_assistant_turn")
    }
    val assistantName = request.assistantName.trim().takeIf { it.length in 1..40 && it.none(Char::isISOControl) } ?: "Jeff"

    // Idempotent replay by operationId.
    if (request.operationId != null) {
        db.prepareStatement("SELECT response_json FROM assistant_turn WHERE principal_id=? AND operation_id=?").use {
            it.setString(1, principal)
            it.setString(2, request.operationId)
            it.executeQuery().use { rs ->
                if (rs.next()) return Json.decodeFromString<AssistantTurnResponse>(rs.getString(1))
            }
        }
    }

    // Verify target display belongs to this principal if specified.
    if (request.targetDisplayId != null) {
        requireOwnedDisplay(db, principal, request.targetDisplayId)
    }

    val turnId = UUID.randomUUID().toString()

    // 1. Handle resolution or cancellation of a pending clarification turn (A1).
    if (request.pendingTurnId != null) {
        val pending = db.prepareStatement("""
            SELECT screen_revision, pending_options_json, pending_expires_at
            FROM assistant_turn WHERE id=? AND principal_id=?
        """).use {
            it.setString(1, request.pendingTurnId)
            it.setString(2, principal)
            it.executeQuery().use { rs ->
                if (!rs.next()) throw ReaderFailure("assistant_turn_not_found")
                Triple(rs.getInt(1), rs.getString(2), rs.getLong(3).takeUnless { rs.wasNull() })
            }
        }
        val (savedScreenRev, rawOptions, expiresAt) = pending
        if (rawOptions == null || expiresAt == null || expiresAt <= now) {
            throw ReaderFailure("clarification_expired")
        }
        if (query.equals("cancel", ignoreCase = true) || query.contains("never mind", ignoreCase = true)) {
            db.prepareStatement("UPDATE assistant_turn SET pending_options_json=NULL, pending_expires_at=NULL WHERE id=?").use {
                it.setString(1, request.pendingTurnId)
                it.executeUpdate()
            }
            val resp = AssistantTurnResponse(
                turnId, assistantName, "cancel_clarification",
                "Cancelled pending selection. Your current reading position was not changed.",
                receipt = AssistantActionReceipt("cancel", cancelled = true),
            )
            persistTurn(db, turnId, principal, request, assistantName, "cancel_clarification", null, null, resp, now)
            return resp
        }
        if (request.screenRevision != savedScreenRev) {
            throw ReaderFailure("screen_revision_changed")
        }
        val options = Json.decodeFromString<List<AssistantCandidateOption>>(rawOptions)
        val matchedOrd = ordinalRegex.find(query)?.groupValues?.get(1)?.lowercase()?.let { ordinalWords[it] ?: it.toIntOrNull() }
        val chosen = options.firstOrNull { it.ordinal == matchedOrd }
            ?: options.firstOrNull { it.optionId == query || it.label.equals(query, ignoreCase = true) }
            ?: throw ReaderFailure("invalid_clarification_choice")
        db.prepareStatement("UPDATE assistant_turn SET pending_options_json=NULL, pending_expires_at=NULL WHERE id=?").use {
            it.setString(1, request.pendingTurnId)
            it.executeUpdate()
        }
        val receipt = AssistantActionReceipt(
            action = "open_selection",
            appliedWpm = chosen.requestedWpm,
            chosenSeriesId = chosen.seriesId,
            chosenEditionId = chosen.editionId,
            chosenHref = chosen.href,
        )
        val resp = AssistantTurnResponse(
            turnId, assistantName, "clarification_resolved",
            "Selected ${chosen.label}${chosen.requestedWpm?.let { " at $it WPM" }.orEmpty()}.",
            receipt = receipt,
        )
        persistTurn(db, turnId, principal, request, assistantName, "clarification_resolved", null, null, resp, now)
        return resp
    }

    // 2. Deterministic navigation / open request with multiple ambiguous candidates (A1).
    val requestedWpm = paceRegex.find(query)?.let { m -> (m.groupValues[1].ifEmpty { m.groupValues[2] }).toIntOrNull() }?.coerceIn(60, 2400)
    val requestedChapter = chapterRegex.find(query)?.groupValues?.get(1)?.toIntOrNull()
    if (request.availableCandidates.size > 1 && query.contains("open", ignoreCase = true)) {
        val options = request.availableCandidates.mapIndexed { idx, opt ->
            opt.copy(
                ordinal = idx + 1,
                href = opt.href ?: requestedChapter?.let { "chapter-$it.xhtml" },
                requestedWpm = opt.requestedWpm ?: requestedWpm,
            )
        }
        val expires = now + 120
        val resp = AssistantTurnResponse(
            turnId, assistantName, "clarify_selection",
            "Multiple matching editions were found. Choose one by number on this screen.",
            pendingOptions = options,
            pendingExpiresAt = expires,
        )
        persistTurn(db, turnId, principal, request, assistantName, "clarify_selection", Json.encodeToString(options), expires, resp, now)
        return resp
    }

    // 3. Pure deterministic pace command without inference call (A1).
    if (requestedWpm != null && !query.contains("?") && request.availableCandidates.isEmpty()) {
        val resp = AssistantTurnResponse(
            turnId, assistantName, "set_pace",
            "Set reading pace to $requestedWpm WPM.",
            receipt = AssistantActionReceipt("set_pace", appliedWpm = requestedWpm),
        )
        persistTurn(db, turnId, principal, request, assistantName, "set_pace", null, null, resp, now)
        return resp
    }

    // 4. Grounded spoiler-safe passage lookup (A2) — respects confirmed reading coverage
    //    plus an optional single-turn temporaryChapterHref that never alters confirmed_reading_range.
    val editionId = request.editionId
    if (editionId != null) {
        val citations = findPermittedCitations(db, principal, editionId, query, request.temporaryChapterHref)
        val reply = if (citations.isNotEmpty()) {
            "Found ${citations.size} verified passage match${if (citations.size == 1) "" else "es"} within your permitted reading scope."
        } else {
            "No grounded match was found within your confirmed reading scope. Your bookmark was not changed."
        }
        val resp = AssistantTurnResponse(
            turnId = turnId,
            assistantName = assistantName,
            intent = "grounded_lookup",
            reply = reply,
            citations = citations,
            usedTemporaryChapter = request.temporaryChapterHref?.takeIf { citations.any { c -> c.href == it } },
        )
        persistTurn(db, turnId, principal, request, assistantName, "grounded_lookup", null, null, resp, now)
        return resp
    }

    val resp = AssistantTurnResponse(turnId, assistantName, "noop", "Select a book or command to continue.")
    persistTurn(db, turnId, principal, request, assistantName, "noop", null, null, resp, now)
    return resp
}

private fun findPermittedCitations(
    db: Connection,
    principal: String,
    editionId: String,
    query: String,
    temporaryChapterHref: String?,
): List<AssistantCitation> {
    val terms = Regex("[A-Za-z0-9]{3,}").findAll(query.lowercase()).map { it.value }
        .filterNot { it in setOf("the", "who", "what", "when", "where", "why", "how", "about", "does", "did", "was", "were", "are", "and", "for", "from", "with", "that", "this", "chapter", "tell") }
        .distinct().toList()
    if (terms.isEmpty()) return emptyList()

    val resources = db.prepareStatement("""
        SELECT b.href, r.text
        FROM reading_block b
        JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
        WHERE b.edition_id=?
        GROUP BY b.href
        ORDER BY min(b.spine_index)
    """).use {
        it.setString(1, editionId)
        it.executeQuery().use { rs ->
            buildList { while (rs.next()) add(rs.getString(1) to rs.getString(2)) }
        }
    }

    val matches = mutableListOf<AssistantCitation>()
    for ((href, fullText) in resources) {
        val permittedEnd = if (href == temporaryChapterHref) {
            fullText.length
        } else {
            confirmedPrefix(db, principal, editionId, href)
        }
        if (permittedEnd <= 0) continue
        val safeEnd = if (wordperch.reader.validOffsets(fullText, 0, permittedEnd)) permittedEnd else permittedEnd - 1
        val permitted = fullText.substring(0, safeEnd)
        val lowered = permitted.lowercase()
        val hitTerm = terms.firstOrNull { lowered.contains(it) } ?: continue
        val idx = lowered.indexOf(hitTerm)
        // Extract the sentence/line containing the match within the permitted slice.
        val sentenceStart = permitted.lastIndexOf('.', idx).let { if (it < 0) 0 else it + 1 }.let { s ->
            var i = s
            while (i < idx && permitted[i].isWhitespace()) i++
            i
        }
        val sentenceEnd = permitted.indexOf('.', idx).let { if (it < 0) permitted.length else it + 1 }
        if (sentenceEnd > sentenceStart && wordperch.reader.validOffsets(fullText, sentenceStart, sentenceEnd)) {
            matches.add(AssistantCitation(editionId, href, sentenceStart, sentenceEnd, fullText.substring(sentenceStart, sentenceEnd)))
        }
    }
    return matches.take(5)
}

internal fun issueAudioTicket(
    db: Connection, principal: String, deviceId: String, turnId: String, mediaSha256: String, now: Long,
): AudioTicketView {
    requireOwnedDisplay(db, principal, deviceId)
    val id = UUID.randomUUID().toString()
    val expires = now + 60
    db.prepareStatement("""
        INSERT INTO audio_ticket(id, principal_id, device_id, turn_id, media_sha256, expires_at, consumed, created_at)
        VALUES(?,?,?,?,?,?,0,?)
    """).use {
        it.setString(1, id)
        it.setString(2, principal)
        it.setString(3, deviceId)
        it.setString(4, turnId)
        it.setString(5, mediaSha256)
        it.setLong(6, expires)
        it.setLong(7, now)
        it.executeUpdate()
    }
    return AudioTicketView(id, deviceId, turnId, mediaSha256, expires)
}

internal fun claimAudioTicket(db: Connection, principal: String, deviceId: String, ticketId: String, now: Long): AudioTicketView {
    val row = db.prepareStatement("""
        SELECT principal_id, device_id, turn_id, media_sha256, expires_at, consumed
        FROM audio_ticket WHERE id=?
    """).use {
        it.setString(1, ticketId)
        it.executeQuery().use { rs ->
            if (!rs.next()) throw ReaderFailure("audio_ticket_invalid")
            listOf(rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getLong(5), rs.getInt(6))
        }
    }
    if (row[0] != principal || row[1] != deviceId) throw ReaderFailure("audio_ticket_denied")
    val expires = row[4] as Long
    val consumed = row[5] as Int
    if (expires <= now || consumed != 0) throw ReaderFailure("audio_ticket_invalid")
    db.prepareStatement("UPDATE audio_ticket SET consumed=1 WHERE id=? AND consumed=0").use {
        it.setString(1, ticketId)
        if (it.executeUpdate() != 1) throw ReaderFailure("audio_ticket_invalid")
    }
    return AudioTicketView(ticketId, deviceId, row[2] as String, row[3] as String, expires)
}

private fun requireOwnedDisplay(db: Connection, principal: String, displayId: String) {
    val owned = db.prepareStatement(
        "SELECT 1 FROM display_device WHERE id=? AND principal_id=?"
    ).use {
        it.setString(1, displayId)
        it.setString(2, principal)
        it.executeQuery().use { rs -> rs.next() }
    }
    if (!owned) throw ReaderFailure("display_not_found")
}

private fun persistTurn(
    db: Connection, turnId: String, principal: String, request: AssistantTurnRequest,
    assistantName: String, intent: String, pendingJson: String?, pendingExpires: Long?,
    response: AssistantTurnResponse, now: Long,
) {
    db.prepareStatement("""
        INSERT INTO assistant_turn(
            id, principal_id, edition_id, href, utf16_offset, screen_revision, target_display_id,
            assistant_name, query_text, intent, pending_options_json, pending_expires_at,
            temporary_chapter_href, response_json, operation_id, created_at
        ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
    """).use {
        it.setString(1, turnId)
        it.setString(2, principal)
        if (request.editionId == null) it.setNull(3, java.sql.Types.VARCHAR) else it.setString(3, request.editionId)
        it.setString(4, request.href)
        it.setInt(5, request.offset)
        it.setInt(6, request.screenRevision)
        if (request.targetDisplayId == null) it.setNull(7, java.sql.Types.VARCHAR) else it.setString(7, request.targetDisplayId)
        it.setString(8, assistantName)
        it.setString(9, request.query)
        it.setString(10, intent)
        if (pendingJson == null) it.setNull(11, java.sql.Types.VARCHAR) else it.setString(11, pendingJson)
        if (pendingExpires == null) it.setNull(12, java.sql.Types.BIGINT) else it.setLong(12, pendingExpires)
        if (request.temporaryChapterHref == null) it.setNull(13, java.sql.Types.VARCHAR) else it.setString(13, request.temporaryChapterHref)
        it.setString(14, Json.encodeToString(response))
        if (request.operationId == null) it.setNull(15, java.sql.Types.VARCHAR) else it.setString(15, request.operationId)
        it.setLong(16, now)
        it.executeUpdate()
    }
}
