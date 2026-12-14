package wordperch.server.auth

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import wordperch.server.install.Store
import wordperch.server.install.verifier
import java.sql.Connection
import java.time.Clock
import java.util.UUID

/** Seals a provider's refresh token at rest with the installation key. */
internal interface TokenSeal {
    fun seal(token: String, context: String): ByteArray
    fun open(sealed: ByteArray, context: String): String
}

/**
 * The sessions each identity-provider sign-in issued: the reader session, an owner session for an administrator, and
 * TVs paired from that reader session. The provider ends them in three ways, so losing access there ends access here
 * within a known time:
 *
 * - a back-channel logout ends the sign-ins it names at once;
 * - every [OidcSettings.checkSeconds], each sign-in's refresh token is used, and a refused grant, an account that no
 *   longer has a role, or a different account ends it (an administrator who is now only a reader loses the owner session);
 * - a sign-in the provider hasn't confirmed within [OidcSettings.confirmedSeconds] ends on its own, which bounds every
 *   provider that issues no refresh token or can't be reached.
 */
internal class ProviderSessions(
    private val store: Store,
    private val oidc: OpenIdConnect,
    private val seal: () -> TokenSeal?,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val settings get() = oidc.settings
    /** One round at a time: a rotated refresh token spent twice would read as the provider refusing it. */
    private val rounds = Mutex()

    /** Records a sign-in that just issued [readerToken] and/or [ownerToken], and caps them to the confirmed window. */
    fun record(identity: OidcIdentity, role: String, principal: String?, readerToken: String?, ownerToken: String?): String {
        val id = UUID.randomUUID().toString()
        // Sealed outside the transaction: the key lives with the library, which may be busy.
        val sealed = identity.refreshToken?.let { token -> seal()?.seal(token, context(id)) }
        store.transaction { db ->
            val now = clock.instant().epochSecond
            val reader = readerToken?.let(::verifier)
            val owner = ownerToken?.let(::verifier)
            db.prepareStatement("""
                INSERT INTO oidc_sign_in(id,issuer,subject,sid,principal_id,role,reader_session,reader_expires_at,owner_session,owner_expires_at,
                    refresh_ciphertext,signed_in_at,checked_at)
                VALUES(?,?,?,?,?,?,?,(SELECT expiry FROM reader_session WHERE verifier=?),?,(SELECT expiry FROM admin_session WHERE verifier=?),?,?,?)
            """).use {
                it.setString(1, id)
                it.setString(2, identity.issuer)
                it.setString(3, identity.subject)
                it.setString(4, identity.sid)
                it.setString(5, principal)
                it.setString(6, role)
                it.setBytes(7, reader)
                it.setBytes(8, reader)
                it.setBytes(9, owner)
                it.setBytes(10, owner)
                it.setBytes(11, sealed)
                it.setLong(12, now)
                it.setLong(13, now)
                it.executeUpdate()
            }
            applyWindow(db)
        }
        return id
    }

    /** Ends every sign-in a verified back-channel logout token names. Returns how many ended. */
    suspend fun logout(token: String): Int {
        val logout = oidc.verifyLogout(token)
        return store.transaction { db ->
            val now = clock.instant().epochSecond
            db.prepareStatement("DELETE FROM oidc_logout_token WHERE expires_at<=?").use { it.setLong(1, now); it.executeUpdate() }
            val fresh = db.prepareStatement("INSERT INTO oidc_logout_token VALUES(?,?,?) ON CONFLICT DO NOTHING").use {
                it.setString(1, logout.issuer)
                it.setString(2, logout.jti)
                it.setLong(3, logout.expiresAt)
                it.executeUpdate() == 1
            }
            // A replayed token was already acted on; acting again could end a sign-in made since.
            if (!fresh) return@transaction 0
            val ids = db.prepareStatement("""
                SELECT id FROM oidc_sign_in WHERE issuer=? AND (? IS NULL OR subject=?) AND (? IS NULL OR sid=?)
            """).use {
                it.setString(1, logout.issuer)
                it.setString(2, logout.subject)
                it.setString(3, logout.subject)
                it.setString(4, logout.sid)
                it.setString(5, logout.sid)
                it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
            }
            end(db, ids)
            ids.size
        }
    }

    /**
     * One round: forgets sign-ins with nothing left to end, ends those the provider hasn't confirmed in time, asks the
     * provider about those due a check, and caps what remains. Run about once a minute.
     */
    suspend fun round(limit: Int = 50) = rounds.withLock {
        val due = store.transaction { db ->
            val now = clock.instant().epochSecond
            // Ended before forgetting: a lapsed sign-in's sessions expire at the same moment and must go with it.
            val lapsed = ids(db, "SELECT id FROM oidc_sign_in WHERE checked_at+?<=?", settings.confirmedSeconds, now)
            end(db, lapsed)
            forgetSignedOut(db)
            applyWindow(db)
            db.prepareStatement("""
                SELECT id,subject,role,refresh_ciphertext FROM oidc_sign_in
                WHERE refresh_ciphertext IS NOT NULL AND checked_at<=? ORDER BY checked_at LIMIT ?
            """).use {
                it.setLong(1, now - settings.checkSeconds)
                it.setInt(2, limit)
                it.executeQuery().use { rows ->
                    buildList { while (rows.next()) add(Due(rows.getString(1), rows.getString(2), rows.getString(3), rows.getBytes(4))) }
                }
            }
        }
        for (sign in due) check(sign)
    }

    private data class Due(val id: String, val subject: String, val role: String, val sealed: ByteArray)

    private suspend fun check(sign: Due) {
        val refreshToken = try { seal()?.open(sign.sealed, context(sign.id)) } catch (_: Exception) { null }
        if (refreshToken == null) {
            // Can't be checked any more: it ends when the confirmed window runs out.
            store.transaction { db -> update(db, "UPDATE oidc_sign_in SET refresh_ciphertext=NULL WHERE id=?", sign.id) }
            return
        }
        val outcome = oidc.refresh(refreshToken, sign.subject)
        val renewed = (outcome as? OidcRefresh.Renewed)?.refreshToken?.let { token -> seal()?.seal(token, context(sign.id)) }
        store.transaction { db ->
            val now = clock.instant().epochSecond
            when (outcome) {
                OidcRefresh.Unavailable -> Unit
                OidcRefresh.Rejected -> end(db, listOf(sign.id))
                is OidcRefresh.Renewed -> {
                    val role = if (outcome.claims == null) sign.role else oidc.role(outcome.claims)
                    if (role == null) {
                        end(db, listOf(sign.id))
                        return@transaction
                    }
                    if (role != "administrator") {
                        // Still a reader, no longer an administrator: only the owner session ends.
                        db.prepareStatement("DELETE FROM admin_session WHERE verifier=(SELECT owner_session FROM oidc_sign_in WHERE id=?)").use {
                            it.setString(1, sign.id)
                            it.executeUpdate()
                        }
                        update(db, "UPDATE oidc_sign_in SET owner_session=NULL,owner_expires_at=NULL WHERE id=?", sign.id)
                    }
                    db.prepareStatement("""
                        UPDATE oidc_sign_in SET checked_at=?,role=?,refresh_ciphertext=COALESCE(?,refresh_ciphertext) WHERE id=?
                    """).use {
                        it.setLong(1, now)
                        it.setString(2, role)
                        it.setBytes(3, renewed)
                        it.setString(4, sign.id)
                        it.executeUpdate()
                    }
                    db.prepareStatement("""
                        UPDATE reader_oidc_identity SET role=? WHERE (issuer,subject)=(SELECT issuer,subject FROM oidc_sign_in WHERE id=?)
                    """).use {
                        it.setString(1, role)
                        it.setString(2, sign.id)
                        it.executeUpdate()
                    }
                    applyWindow(db)
                }
            }
        }
    }

    /**
     * Each credential lasts until its own expiry or the end of the confirmed window, whichever comes first. A TV's own
     * expiry is read once it has paired, so a later check can extend it again up to that point.
     */
    private fun applyWindow(db: Connection) {
        val window = settings.confirmedSeconds
        db.prepareStatement("""
            UPDATE reader_session SET expiry=(SELECT MIN(s.reader_expires_at,s.checked_at+?) FROM oidc_sign_in s WHERE s.reader_session=reader_session.verifier)
            WHERE verifier IN (SELECT reader_session FROM oidc_sign_in WHERE reader_session IS NOT NULL AND reader_expires_at IS NOT NULL)
        """).use { it.setLong(1, window); it.executeUpdate() }
        db.prepareStatement("""
            UPDATE admin_session SET expiry=(SELECT MIN(s.owner_expires_at,s.checked_at+?) FROM oidc_sign_in s WHERE s.owner_session=admin_session.verifier)
            WHERE verifier IN (SELECT owner_session FROM oidc_sign_in WHERE owner_session IS NOT NULL AND owner_expires_at IS NOT NULL)
        """).use { it.setLong(1, window); it.executeUpdate() }
        db.createStatement().use {
            it.executeUpdate("""
                UPDATE oidc_sign_in_display SET expires_at=(SELECT d.expires_at FROM display_device d WHERE d.id=device_id)
                WHERE expires_at IS NULL AND device_id IN (SELECT id FROM display_device)
            """)
        }
        db.prepareStatement("""
            UPDATE display_device SET expires_at=(
                SELECT MIN(x.expires_at,s.checked_at+?) FROM oidc_sign_in_display x JOIN oidc_sign_in s ON s.id=x.sign_in
                WHERE x.device_id=display_device.id)
            WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE expires_at IS NOT NULL)
        """).use { it.setLong(1, window); it.executeUpdate() }
    }

    /** Sign-ins whose sessions and TVs are all gone, because the reader signed out or they expired, need no checking. */
    private fun forgetSignedOut(db: Connection) = db.prepareStatement("""
        DELETE FROM oidc_sign_in WHERE
            NOT EXISTS (SELECT 1 FROM reader_session r WHERE r.verifier=oidc_sign_in.reader_session AND r.expiry>?)
            AND NOT EXISTS (SELECT 1 FROM admin_session a WHERE a.verifier=oidc_sign_in.owner_session AND a.expiry>?)
            AND NOT EXISTS (SELECT 1 FROM oidc_sign_in_display x WHERE x.sign_in=oidc_sign_in.id AND (
                EXISTS (SELECT 1 FROM display_device d WHERE d.id=x.device_id AND d.expires_at>?)
                OR EXISTS (SELECT 1 FROM display_pairing p WHERE p.id=x.device_id AND p.expires_at>?)))
    """).use {
        val now = clock.instant().epochSecond
        for (index in 1..4) it.setLong(index, now)
        it.executeUpdate()
    }

    private fun context(id: String) = "wordperch.oidc-refresh/$id"

    private fun ids(db: Connection, sql: String, vararg values: Long): List<String> = db.prepareStatement(sql).use {
        values.forEachIndexed { index, value -> it.setLong(index + 1, value) }
        it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
    }

    private fun update(db: Connection, sql: String, id: String) = db.prepareStatement(sql).use {
        it.setString(1, id)
        it.executeUpdate()
    }

    companion object {
        /** Ends sign-ins and everything they issued: the reader and owner sessions and TVs paired from them. */
        internal fun end(db: Connection, ids: List<String>) {
            for (id in ids) {
                for (sql in listOf(
                    "DELETE FROM reader_session WHERE verifier=(SELECT reader_session FROM oidc_sign_in WHERE id=?)",
                    "DELETE FROM admin_session WHERE verifier=(SELECT owner_session FROM oidc_sign_in WHERE id=?)",
                    "DELETE FROM display_device WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE sign_in=?)",
                    "DELETE FROM display_pairing WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE sign_in=?)",
                    "DELETE FROM oidc_sign_in WHERE id=?",
                )) db.prepareStatement(sql).use {
                    it.setString(1, id)
                    it.executeUpdate()
                }
            }
        }

        /** A TV approved from a provider sign-in's reader session ends with that sign-in. */
        internal fun recordDisplay(db: Connection, readerToken: String?, pairing: String) {
            if (readerToken == null) return
            db.prepareStatement("""
                INSERT INTO oidc_sign_in_display(device_id,sign_in)
                SELECT ?,id FROM oidc_sign_in WHERE reader_session=?
                ON CONFLICT(device_id) DO UPDATE SET sign_in=excluded.sign_in,expires_at=NULL
            """).use {
                it.setString(1, pairing)
                it.setBytes(2, verifier(readerToken))
                it.executeUpdate()
            }
        }
    }
}
