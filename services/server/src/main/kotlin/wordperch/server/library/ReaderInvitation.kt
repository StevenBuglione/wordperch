package wordperch.server.library

import wordperch.server.install.*

import kotlinx.serialization.Serializable
import java.sql.Connection

private const val INVITATION_LIFETIME_SECONDS = 60L * 60

@Serializable internal data class ReaderInvitation(val code: String, val expiresAt: Long)

internal fun issueReaderInvitation(db: Connection, connection: String, name: String, now: Long): ReaderInvitation {
    db.prepareStatement("DELETE FROM reader_invitation WHERE expires_at<=?").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    val outstanding = db.prepareStatement("""
        SELECT count(*) FROM reader_invitation WHERE connection_id=? AND upstream_name<>?
    """).use {
        it.setString(1, connection)
        it.setString(2, name)
        it.executeQuery().use { rows ->
            check(rows.next())
            rows.getInt(1)
        }
    }
    if (outstanding >= 20) throw ReaderFailure("invitation_limit")
    val code = secretToken()
    val expiresAt = now + INVITATION_LIFETIME_SECONDS
    db.prepareStatement("""
        INSERT INTO reader_invitation VALUES(?,?,?,?)
        ON CONFLICT(connection_id,upstream_name) DO UPDATE SET
            token_verifier=excluded.token_verifier, expires_at=excluded.expires_at
    """).use {
        it.setBytes(1, verifier(code))
        it.setString(2, connection)
        it.setString(3, name)
        it.setLong(4, expiresAt)
        it.executeUpdate()
    }
    return ReaderInvitation(code, expiresAt)
}

internal fun consumeReaderInvitation(db: Connection, code: String, connection: String, name: String, now: Long): Boolean =
    db.prepareStatement("""
        DELETE FROM reader_invitation WHERE token_verifier=? AND connection_id=? AND upstream_name=? AND expires_at>?
    """).use {
        it.setBytes(1, verifier(code))
        it.setString(2, connection)
        it.setString(3, name)
        it.setLong(4, now)
        it.executeUpdate() == 1
    }
