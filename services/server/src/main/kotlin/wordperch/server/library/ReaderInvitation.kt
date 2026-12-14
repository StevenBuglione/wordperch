package wordperch.server.library

import wordperch.server.install.*

import kotlinx.serialization.Serializable
import java.sql.Connection

private const val INVITATION_LIFETIME_SECONDS = 60L * 60
/** How long an expired invitation is kept, so its reader hears that it expired rather than that it's wrong (#196). */
private const val EXPIRED_INVITATION_KEPT_SECONDS = 7L * 24 * 60 * 60

@Serializable internal data class ReaderInvitation(val code: String, val expiresAt: Long)

internal fun issueReaderInvitation(db: Connection, connection: String, name: String, now: Long): ReaderInvitation {
    db.prepareStatement("DELETE FROM reader_invitation WHERE expires_at<=?").use {
        it.setLong(1, now - EXPIRED_INVITATION_KEPT_SECONDS)
        it.executeUpdate()
    }
    val outstanding = db.prepareStatement("""
        SELECT count(*) FROM reader_invitation WHERE connection_id=? AND upstream_name<>? AND expires_at>?
    """).use {
        it.setString(1, connection)
        it.setString(2, name)
        it.setLong(3, now)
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

/**
 * Why [code] didn't admit a reader, in words they can act on (#196): it expired, it was made for another Kavita
 * account, or it isn't one this server has (a typo, one already used, or one long expired).
 */
internal fun refusedInvitation(db: Connection, code: String, connection: String, now: Long): String =
    db.prepareStatement("SELECT expires_at FROM reader_invitation WHERE token_verifier=? AND connection_id=?").use {
        it.setBytes(1, verifier(code))
        it.setString(2, connection)
        it.executeQuery().use { rows ->
            when {
                !rows.next() -> "invitation_invalid_or_expired"
                rows.getLong(1) <= now -> "invitation_expired"
                else -> "invitation_for_another_account"
            }
        }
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
