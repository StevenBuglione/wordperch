package wordperch.server.display

import wordperch.server.install.*
import wordperch.server.library.*

import java.security.SecureRandom
import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable

@Serializable internal data class DisplayRequest(val name: String, val apiMajor: Int? = null)
@Serializable internal data class DisplayCode(val id: String, val code: String, val proof: String, val expiresAt: Long)
@Serializable internal data class DisplayApproval(val code: String)
@Serializable internal data class DisplayCandidate(val id: String, val name: String, val expiresAt: Long)
@Serializable internal data class DisplayExchange(val proof: String)
@Serializable internal data class DisplayDevice(
    val id: String,
    val name: String,
    val expiresAt: Long,
    /** What the owner lets the TV's reader do, so the TV shows only that. Only on the TV's own view of itself. */
    val permissions: wordperch.server.auth.ReaderPermissions? = null,
)
internal data class DisplayCredential(val device: DisplayDevice, val token: String)

private val pairingRandom = SecureRandom()
private const val alphabet = "23456789BCDFGHJKMNPQRSTVWXYZ"
private const val pairingSeconds = 600
/** How long a TV may repeat its exchange after its answer was lost, and get the same device back (#196). */
private const val replaySeconds = 120L
internal const val DISPLAY_SESSION_SECONDS = 30 * 24 * 3600

internal fun newDisplay(db: Connection, name: String, now: Long): DisplayCode {
    pruneDisplays(db, now)
    val pending = db.createStatement().use { statement ->
        statement.executeQuery("SELECT count(*) FROM display_pairing").use { it.next(); it.getInt(1) }
    }
    if (pending >= 200) throw ReaderFailure("display_pairing_limit")
    val id = UUID.randomUUID().toString()
    val proof = secretToken()
    repeat(5) {
        val code = buildString { repeat(8) { append(alphabet[pairingRandom.nextInt(alphabet.length)]) } }
        val inserted = db.prepareStatement("INSERT OR IGNORE INTO display_pairing VALUES(?,?,?,?,?,NULL)").use {
            it.setString(1, id)
            it.setBytes(2, verifier(code))
            it.setBytes(3, verifier(proof))
            it.setString(4, name)
            it.setLong(5, now + pairingSeconds)
            it.executeUpdate()
        }
        if (inserted == 1) return DisplayCode(id, code, proof, now + pairingSeconds)
    }
    throw ReaderFailure("display_pairing_limit")
}

internal fun inspectDisplay(db: Connection, code: String, now: Long): DisplayCandidate =
    db.prepareStatement("SELECT id,name,expires_at FROM display_pairing WHERE code_digest=? AND expires_at>? AND principal_id IS NULL").use {
        it.setBytes(1, verifier(code))
        it.setLong(2, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("display_pairing_invalid")
            DisplayCandidate(rows.getString(1), rows.getString(2), rows.getLong(3))
        }
    }

internal fun approveDisplay(db: Connection, user: String, id: String, code: String, now: Long) {
    if (inspectDisplay(db, code, now).id != id) throw ReaderFailure("display_pairing_invalid")
    db.prepareStatement("UPDATE display_pairing SET principal_id=? WHERE id=?").use {
        it.setString(1, user)
        it.setString(2, id)
        it.executeUpdate()
    }
}

internal fun redeemDisplay(db: Connection, id: String, proof: String, now: Long): DisplayCredential {
    val (principal, name) = db.prepareStatement("""
        SELECT p.principal_id,p.name,r.active,a.connection_id
        FROM display_pairing p LEFT JOIN library_reader r ON r.id=p.principal_id
        LEFT JOIN library_active_source a ON a.connection_id=r.connection_id
        WHERE p.id=? AND p.proof_digest=? AND p.expires_at>?
    """).use {
        it.setString(1, id)
        it.setBytes(2, verifier(proof))
        it.setLong(3, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("display_pairing_invalid")
            val owner = rows.getString(1) ?: throw ReaderFailure("display_pairing_pending")
            if (!rows.getBoolean(3) || rows.getString(4) == null) throw ReaderFailure("display_pairing_invalid")
            owner to rows.getString(2)
        }
    }
    val token = secretToken()
    val device = DisplayDevice(id, name, now + DISPLAY_SESSION_SECONDS)
    // A TV that lost the answer asks again with the same proof: it gets a new token for the same device, never a
    // second one (#196). The approved pairing stays only briefly for that, and can't be approved again.
    db.prepareStatement("""
        INSERT INTO display_device VALUES(?,?,?,?,?)
        ON CONFLICT(id) DO UPDATE SET verifier=excluded.verifier, expires_at=excluded.expires_at
    """).use {
        it.setString(1, device.id)
        it.setString(2, principal)
        it.setString(3, device.name)
        it.setBytes(4, verifier(token))
        it.setLong(5, device.expiresAt)
        it.executeUpdate()
    }
    db.prepareStatement("UPDATE display_pairing SET expires_at=min(expires_at,?) WHERE id=?").use {
        it.setLong(1, now + replaySeconds)
        it.setString(2, id)
        it.executeUpdate()
    }
    return DisplayCredential(device, token)
}

/** The TV drops its code: a new code, another server or Back (#196). A phone holding the old code is told it's gone. */
internal fun cancelDisplay(db: Connection, id: String, proof: String) {
    db.prepareStatement("DELETE FROM display_pairing WHERE id=? AND proof_digest=? AND principal_id IS NULL").use {
        it.setString(1, id)
        it.setBytes(2, verifier(proof))
        it.executeUpdate()
    }
}

internal fun displays(db: Connection, user: String, now: Long): List<DisplayDevice> =
    db.prepareStatement("SELECT id,name,expires_at FROM display_device WHERE principal_id=? AND expires_at>? ORDER BY expires_at DESC,id").use {
        it.setString(1, user)
        it.setLong(2, now)
        it.executeQuery().use { rows ->
            buildList { while (rows.next()) add(DisplayDevice(rows.getString(1), rows.getString(2), rows.getLong(3))) }
        }
    }

internal fun revokeDisplay(db: Connection, user: String, id: String) {
    db.prepareStatement("DELETE FROM display_device WHERE principal_id=? AND id=?").use {
        it.setString(1, user)
        it.setString(2, id)
        if (it.executeUpdate() != 1) throw ReaderFailure("display_not_found")
    }
    // A removed TV can't come back through its pairing's short replay window.
    db.prepareStatement("DELETE FROM display_pairing WHERE id=?").use {
        it.setString(1, id)
        it.executeUpdate()
    }
}

internal fun displaySelf(db: Connection, token: String, now: Long): DisplayDevice =
    db.prepareStatement("""
        SELECT d.id,d.name,d.expires_at FROM display_device d JOIN library_reader r ON r.id=d.principal_id
        JOIN library_active_source a ON a.connection_id=r.connection_id
        WHERE d.verifier=? AND d.expires_at>? AND r.active=1
    """).use {
        it.setBytes(1, verifier(token))
        it.setLong(2, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("sign_in_required")
            DisplayDevice(rows.getString(1), rows.getString(2), rows.getLong(3))
        }
    }

internal fun signOutDisplay(db: Connection, token: String) {
    db.prepareStatement("DELETE FROM display_pairing WHERE id IN (SELECT id FROM display_device WHERE verifier=?)").use {
        it.setBytes(1, verifier(token))
        it.executeUpdate()
    }
    db.prepareStatement("DELETE FROM display_device WHERE verifier=?").use {
        it.setBytes(1, verifier(token))
        it.executeUpdate()
    }
}

private fun pruneDisplays(db: Connection, now: Long) {
    db.prepareStatement("DELETE FROM display_pairing WHERE expires_at<=?").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    db.prepareStatement("DELETE FROM display_device WHERE expires_at<=?").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
}
