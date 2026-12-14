package wordperch.server.vault

import com.google.crypto.tink.Aead
import kotlinx.serialization.Serializable
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import java.nio.ByteBuffer
import java.security.SecureRandom
import java.sql.Connection
import java.time.Clock
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * A place a reader can keep one secret: a library account or an AI provider's key or sign-in. The server decides which
 * slots exist; a reader keeps at most one secret in each. See `docs/v2.0/platform/credential-vault.md`.
 */
internal class VaultSlot private constructor(
    val kind: String, val provider: String, val method: String, val title: String,
    /** Whether a reader may paste this secret through Settings. Otherwise only the provider's own sign-in writes it. */
    val readerLinked: Boolean = true,
) {
    override fun equals(other: Any?) = other is VaultSlot && other.kind == kind && other.provider == provider
    override fun hashCode() = kind.hashCode() * 31 + provider.hashCode()
    override fun toString() = "VaultSlot($kind/$provider)"

    companion object {
        /** The reader's Kavita account: its Auth Key, which the library provider uses for every call on their behalf. */
        val KAVITA = VaultSlot("library", "kavita", "api_key", "Kavita account")
        /** A reader's own OpenRouter API key, for tool-free Intelligence tasks run on the server (#172). */
        val OPENROUTER = VaultSlot("intelligence", "openrouter", "api_key", "OpenRouter API key")
        /** A reader's own OpenAI API key, for tool-free Intelligence tasks run on the server (#170). */
        val OPENAI = VaultSlot("intelligence", "openai", "api_key", "OpenAI API key")
        /**
         * The tokens Codex's own device sign-in left for one reader (#170). Only that sign-in and Codex's own refresh write
         * it; a pasted or imported CLI sign-in is never accepted.
         */
        val CODEX = VaultSlot("intelligence", "codex", "oauth", "Codex sign-in", readerLinked = false)

        /** The fixed slots, in the order Settings lists them. */
        val entries = listOf(KAVITA, OPENROUTER, OPENAI, CODEX)

        /** What starts the provider of another library's slot: its connection, `member-<key>`. */
        private const val MEMBER = "member-"

        /**
         * A reader's own account on another library that has accounts (#186), by that library's connection. Settings →
         * Your libraries links it after asking the library, so it isn't one a reader pastes in the general list.
         */
        fun library(connection: String): VaultSlot {
            require(connection.startsWith(MEMBER) && connection.length in MEMBER.length + 1..MEMBER.length + 16)
            return VaultSlot("library", connection, "api_key", "Library account", readerLinked = false)
        }

        fun of(kind: String, provider: String): VaultSlot? = entries.firstOrNull { it.kind == kind && it.provider == provider }
            ?: if (kind == "library" && provider.startsWith(MEMBER)) runCatching { library(provider) }.getOrNull() else null
    }
}

/** What anyone but the host sees of a credential: that it exists and its state, never its value. */
@Serializable internal data class CredentialStatus(
    val handle: String,
    val kind: String,
    val provider: String,
    val method: String,
    val title: String,
    val label: String? = null,
    /** "linked", "needs_relink" (the provider refused it) or "expired". */
    val state: String,
    val expiresAt: Long? = null,
    val createdAt: Long,
    val updatedAt: Long,
    val lastUsedAt: Long? = null,
)

/** A slot a reader may link, for the Settings list. */
@Serializable internal data class CredentialSlot(val kind: String, val provider: String, val method: String, val title: String)

/**
 * A secret on its way to the provider that needs it. Its text is only reachable through [reveal], so it can't end up
 * in a log line, an error or a response by being printed.
 */
internal class VaultSecret(private val value: String) {
    fun reveal(): String = value
    override fun toString() = "VaultSecret(redacted)"
}

/**
 * The per-reader credential vault. Each reader gets a random 256-bit data key, wrapped by the installation key with
 * the reader's ID as associated data. Each secret is sealed with AES-256-GCM under that data key, with its handle,
 * reader and slot as associated data, so a row copied to another reader or slot doesn't open. Only ciphertext is
 * stored: a database backup holds no secret and opens only with the installation key. Deleting a reader's profile
 * deletes their data key, after which their old ciphertext can't be opened even from a backup taken later.
 *
 * Secrets go only to code in the server process through [use]; no route returns them, and plugins get a handle,
 * never the vault.
 */
internal class CredentialVault(
    private val store: Store,
    private val installationKey: () -> Aead?,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val random = SecureRandom()

    fun slots(): List<CredentialSlot> = VaultSlot.entries.filter { it.readerLinked }.map { CredentialSlot(it.kind, it.provider, it.method, it.title) }

    /** The state of [principal]'s secret in [slot] (`linked`, `needs_relink` or `expired`), or null when there is none. */
    fun state(principal: String, slot: VaultSlot): String? =
        statuses(principal).firstOrNull { it.kind == slot.kind && it.provider == slot.provider }?.state

    /** Removes [principal]'s secret in [slot], if any. Returns whether one was there. */
    fun removeSlot(principal: String, slot: VaultSlot, actor: String = "reader"): Boolean {
        val handle = statuses(principal).firstOrNull { it.kind == slot.kind && it.provider == slot.provider }?.handle ?: return false
        return runCatching { remove(principal, handle, actor) }.isSuccess
    }

    fun statuses(principal: String): List<CredentialStatus> = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT handle,kind,provider,method,label,state,expires_at,created_at,updated_at,last_used_at
            FROM reader_credential WHERE principal_id=? ORDER BY kind,provider
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { rows ->
                val now = clock.instant().epochSecond
                buildList {
                    while (rows.next()) {
                        val slot = VaultSlot.of(rows.getString(2), rows.getString(3))
                        val expires = rows.getLong(7).takeIf { rows.getObject(7) != null }
                        val state = if (expires != null && expires <= now) "expired" else rows.getString(6)
                        add(CredentialStatus(rows.getString(1), rows.getString(2), rows.getString(3), rows.getString(4),
                            slot?.title ?: rows.getString(3), rows.getString(5), state, expires, rows.getLong(8), rows.getLong(9),
                            rows.getLong(10).takeIf { rows.getObject(10) != null }))
                    }
                }
            }
        }
    }

    /**
     * Links [secret] in [slot] for [principal], or replaces the one there. The handle stays the same on replacement, so
     * whatever refers to it keeps working. Throws `invalid_credential` without repeating the secret.
     */
    fun link(principal: String, slot: VaultSlot, secret: String, label: String? = null, expiresAt: Long? = null,
             actor: String = "reader"): CredentialStatus {
        store.transaction { db -> link(db, principal, slot, secret, label, expiresAt, actor) }
        return statuses(principal).single { it.kind == slot.kind && it.provider == slot.provider }
    }

    /** [link] inside the caller's transaction. Returns the handle. */
    fun link(db: Connection, principal: String, slot: VaultSlot, secret: String, label: String? = null, expiresAt: Long? = null,
             actor: String = "reader"): String {
        val value = if (slot.method == "api_key") secret.trim() else secret
        if (value.length !in 1..MAX_SECRET || value.any(Char::isISOControl)) throw ReaderFailure("invalid_credential")
        val name = label?.trim()?.takeIf(String::isNotEmpty)
        if (name != null && (name.length > 60 || name.any(Char::isISOControl))) throw ReaderFailure("invalid_credential")
        val aead = installationKey() ?: throw ReaderFailure("reader_unavailable")
        val now = clock.instant().epochSecond
        val existing = handleOf(db, principal, slot)
        val handle = existing ?: UUID.randomUUID().toString()
        val sealed = seal(dataKey(db, aead, principal, now), value.encodeToByteArray(), context(principal, handle, slot))
        if (existing == null) db.prepareStatement("""
            INSERT INTO reader_credential(handle,principal_id,kind,provider,method,label,ciphertext,state,expires_at,created_at,updated_at)
            VALUES(?,?,?,?,?,?,?,'linked',?,?,?)
        """).use {
            it.setString(1, handle)
            it.setString(2, principal)
            it.setString(3, slot.kind)
            it.setString(4, slot.provider)
            it.setString(5, slot.method)
            it.setString(6, name)
            it.setBytes(7, sealed)
            it.setObject(8, expiresAt)
            it.setLong(9, now)
            it.setLong(10, now)
            it.executeUpdate()
        } else db.prepareStatement("""
            UPDATE reader_credential SET ciphertext=?,label=?,state='linked',expires_at=?,updated_at=? WHERE handle=?
        """).use {
            it.setBytes(1, sealed)
            it.setString(2, name)
            it.setObject(3, expiresAt)
            it.setLong(4, now)
            it.setString(5, handle)
            it.executeUpdate()
        }
        audit(db, principal, handle, slot, if (existing == null) "linked" else "replaced", actor, now)
        return handle
    }

    /** The handle in [slot] for [principal], whatever its state, or null. */
    fun handleOf(db: Connection, principal: String, slot: VaultSlot): String? =
        db.prepareStatement("SELECT handle FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?").use {
            it.setString(1, principal)
            it.setString(2, slot.kind)
            it.setString(3, slot.provider)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    /** The slot a reader's [handle] is in, or null when it isn't theirs. */
    fun slotOf(principal: String, handle: String): VaultSlot? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT kind,provider FROM reader_credential WHERE principal_id=? AND handle=?").use {
            it.setString(1, principal)
            it.setString(2, handle)
            it.executeQuery().use { rows -> if (rows.next()) VaultSlot.of(rows.getString(1), rows.getString(2)) else null }
        }
    }

    /** Removes one of the reader's own credentials. A handle that isn't theirs is not found. */
    fun remove(principal: String, handle: String, actor: String = "reader") = store.transaction { db -> remove(db, principal, handle, actor) }

    fun remove(db: Connection, principal: String, handle: String, actor: String = "reader") {
        val slot = db.prepareStatement("DELETE FROM reader_credential WHERE principal_id=? AND handle=? RETURNING kind,provider").use {
            it.setString(1, principal)
            it.setString(2, handle)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) to rows.getString(2) else null }
        } ?: throw ReaderFailure("credential_not_found")
        audit(db, principal, handle, slot.first, slot.second, "removed", actor, clock.instant().epochSecond)
    }

    /** Marks a credential the provider refused, so Settings asks the reader to link it again. */
    fun needsRelink(principal: String, slot: VaultSlot) = store.transaction { db -> needsRelink(db, principal, slot) }

    fun needsRelink(db: Connection, principal: String, slot: VaultSlot) {
        val handle = db.prepareStatement("""
            UPDATE reader_credential SET state='needs_relink',updated_at=? WHERE principal_id=? AND kind=? AND provider=? AND state='linked'
            RETURNING handle
        """).use {
            it.setLong(1, clock.instant().epochSecond)
            it.setString(2, principal)
            it.setString(3, slot.kind)
            it.setString(4, slot.provider)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }
        if (handle != null) audit(db, principal, handle, slot, "needs_relink", "server", clock.instant().epochSecond)
    }

    /**
     * Opens the reader's secret in [slot] for [block], the only way a secret leaves the vault. Throws
     * `credential_required` when there is none, it has expired or the provider refused it. The time of last use is
     * kept to the nearest few minutes, so reading a secret on every request doesn't write on every request.
     */
    fun <T> use(principal: String, slot: VaultSlot, block: (VaultSecret) -> T): T {
        val now = clock.instant().epochSecond
        val (opened, stale) = store.dataSource.connection.use { db -> read(db, principal, slot, now) }
            ?: throw ReaderFailure("credential_required")
        if (stale) store.transaction { db ->
            db.prepareStatement("UPDATE reader_credential SET last_used_at=? WHERE principal_id=? AND kind=? AND provider=?").use {
                it.setLong(1, now)
                it.setString(2, principal)
                it.setString(3, slot.kind)
                it.setString(4, slot.provider)
                it.executeUpdate()
            }
        }
        return block(opened)
    }

    /**
     * Compare-and-swap (#170, #175): replaces [principal]'s secret in [slot] with [secret] only while it is still
     * exactly [expected] and usable, in one transaction. Returns whether it did. A sign-in, a removal or a refusal
     * recorded since [expected] was read wins, so a run that started from an older secret can never overwrite it.
     */
    fun replaceIf(principal: String, slot: VaultSlot, expected: String, secret: String, actor: String = "server"): Boolean =
        store.transaction { db ->
            if (peek(db, principal, slot)?.reveal() != expected) false
            else { link(db, principal, slot, secret, actor = actor); true }
        }

    /** [peek] on a connection of its own. */
    fun peek(principal: String, slot: VaultSlot): VaultSecret? = store.dataSource.connection.use { peek(it, principal, slot) }

    /** Who has a usable secret in [slot], for work that keeps every reader's sign-in fresh (#101). */
    fun principals(slot: VaultSlot): List<String> = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT principal_id FROM reader_credential WHERE kind=? AND provider=? AND state='linked' AND (expires_at IS NULL OR expires_at>?)
            ORDER BY principal_id
        """).use {
            it.setString(1, slot.kind)
            it.setString(2, slot.provider)
            it.setLong(3, clock.instant().epochSecond)
            it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
        }
    }

    /** The usable secret in [slot], read on the caller's connection without marking it used; null when there is none. */
    fun peek(db: Connection, principal: String, slot: VaultSlot, refused: Boolean = false): VaultSecret? =
        read(db, principal, slot, clock.instant().epochSecond, refused)?.first

    /** With [refused], also a secret the provider refused or that has expired, to compare with one offered again. */
    private fun read(db: Connection, principal: String, slot: VaultSlot, now: Long, refused: Boolean = false): Pair<VaultSecret, Boolean>? {
        val aead = installationKey() ?: throw ReaderFailure("reader_unavailable")
        val row = db.prepareStatement("""
            SELECT handle,ciphertext,last_used_at FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?
                AND (? OR (state='linked' AND (expires_at IS NULL OR expires_at>?)))
        """).use {
            it.setString(1, principal)
            it.setString(2, slot.kind)
            it.setString(3, slot.provider)
            it.setBoolean(4, refused)
            it.setLong(5, now)
            it.executeQuery().use { rows ->
                if (rows.next()) Triple(rows.getString(1), rows.getBytes(2), rows.getLong(3).takeIf { rows.getObject(3) != null }) else null
            }
        } ?: return null
        val key = existingKey(db, aead, principal) ?: return null
        val plain = open(key, row.second, context(principal, row.first, slot)) ?: return null
        return VaultSecret(plain.decodeToString()) to (row.third == null || now - row.third!! >= USE_RESOLUTION)
    }

    private fun dataKey(db: Connection, aead: Aead, principal: String, now: Long): ByteArray =
        existingKey(db, aead, principal) ?: ByteArray(32).also { key ->
            random.nextBytes(key)
            db.prepareStatement("INSERT INTO reader_vault_key VALUES(?,?,?)").use {
                it.setString(1, principal)
                it.setBytes(2, aead.encrypt(key, keyContext(principal)))
                it.setLong(3, now)
                it.executeUpdate()
            }
        }

    private fun existingKey(db: Connection, aead: Aead, principal: String): ByteArray? =
        db.prepareStatement("SELECT wrapped_key FROM reader_vault_key WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { rows -> if (rows.next()) rows.getBytes(1) else null }
        }?.let { wrapped ->
            try { aead.decrypt(wrapped, keyContext(principal)) } catch (_: java.security.GeneralSecurityException) { null }
        }

    private fun seal(key: ByteArray, plain: ByteArray, context: ByteArray): ByteArray {
        val nonce = ByteArray(NONCE).also(random::nextBytes)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(context)
        val sealed = cipher.doFinal(plain)
        return ByteBuffer.allocate(1 + NONCE + sealed.size).put(VERSION).put(nonce).put(sealed).array()
    }

    private fun open(key: ByteArray, sealed: ByteArray, context: ByteArray): ByteArray? = try {
        require(sealed.size > 1 + NONCE && sealed[0] == VERSION)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, sealed, 1, NONCE))
        cipher.updateAAD(context)
        cipher.doFinal(sealed, 1 + NONCE, sealed.size - 1 - NONCE)
    } catch (_: Exception) { null }

    private fun context(principal: String, handle: String, slot: VaultSlot) =
        "wordperch.vault/v1/$principal/$handle/${slot.kind}/${slot.provider}".encodeToByteArray()

    private fun keyContext(principal: String) = "wordperch.vault-key/v1/$principal".encodeToByteArray()

    private fun audit(db: Connection, principal: String, handle: String, slot: VaultSlot, action: String, actor: String, now: Long) =
        audit(db, principal, handle, slot.kind, slot.provider, action, actor, now)

    private fun audit(db: Connection, principal: String, handle: String, kind: String, provider: String, action: String, actor: String, now: Long) {
        db.prepareStatement("INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at) VALUES(?,?,?,?,?,?,?)").use {
            it.setString(1, principal)
            it.setString(2, handle)
            it.setString(3, kind)
            it.setString(4, provider)
            it.setString(5, action)
            it.setString(6, actor)
            it.setLong(7, now)
            it.executeUpdate()
        }
    }

    companion object {
        const val MAX_SECRET = 8192
        /** How finely the time of last use is kept, in seconds. */
        const val USE_RESOLUTION = 300L

        /** For the owner's reader list: which secrets each reader keeps and their state. It never reads ciphertext. */
        fun summaries(db: Connection, now: Long): Map<String, List<wordperch.server.admin.AdminCredential>> =
            db.prepareStatement("SELECT principal_id,kind,provider,state,expires_at,updated_at FROM reader_credential ORDER BY kind,provider").use {
                it.executeQuery().use { rows ->
                    buildList {
                        while (rows.next()) {
                            val expired = rows.getObject(5) != null && rows.getLong(5) <= now
                            add(rows.getString(1) to wordperch.server.admin.AdminCredential(rows.getString(2), rows.getString(3),
                                if (expired) "expired" else rows.getString(4), rows.getLong(6)))
                        }
                    }
                }
            }.groupBy({ it.first }, { it.second })

        private const val NONCE = 12
        private const val VERSION: Byte = 1
    }
}
