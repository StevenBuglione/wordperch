package wordperch.server.auth

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import wordperch.library.ProviderId
import wordperch.library.ProviderIdSerializer
import wordperch.server.install.Store
import java.sql.Connection

/** What a provider group lets its members do (#138). A reader in several groups gets everything any of them allows. */
@Serializable
internal data class GroupPermission(
    val group: String,
    val libraries: List<ProviderId>? = null,
    val download: Boolean = true,
    val upload: Boolean = true,
    val metadata: Boolean = true,
    val intelligence: Boolean = true,
)

/** The owner's view of sign-in: the provider, password sign-in and the group permissions. Never the client secret. */
@Serializable
internal data class IdentitySetup(
    /** "environment" when the server's environment sets the provider, "admin" when the owner did here, or null. */
    val source: String? = null,
    val issuer: String? = null,
    val clientId: String? = null,
    val name: String? = null,
    /** Whether a client secret is kept. Its value never leaves the server. */
    val hasSecret: Boolean = false,
    val roleClaim: String = "groups",
    val adminGroups: List<String> = emptyList(),
    val readerGroups: List<String> = emptyList(),
    /** What to register at the provider. */
    val redirectUri: String,
    val logoutUri: String,
    /** Whether readers may still sign in with their Kavita password or key. */
    val passwordSignIn: Boolean = true,
    /** The server's environment keeps password sign-in on (WORDPERCH_PASSWORD_SIGN_IN=on), whatever is chosen here. */
    val passwordSignInForced: Boolean = false,
    val groups: List<GroupPermission> = emptyList(),
)

/** The owner's provider. A null [clientSecret] keeps the one already kept; an empty one removes it. */
@Serializable
internal data class IdentitySetupChange(
    val issuer: String,
    val clientId: String,
    val clientSecret: String? = null,
    val name: String,
    val roleClaim: String = "groups",
    val adminGroups: List<String> = emptyList(),
    val readerGroups: List<String> = emptyList(),
)

@Serializable internal data class PasswordSignInChange(val on: Boolean)

/**
 * The owner's identity provider, wherever it is set: the server's environment wins, so an installation configured
 * that way keeps working; otherwise the owner's choice in Admin, with its client secret sealed by the installation key.
 * Saving a new choice rebuilds the provider at once, so no restart is needed.
 */
internal class IdentityProvider(
    private val store: Store,
    private val environment: OpenIdConnect? = null,
    private val environmentSessions: ProviderSessions? = null,
    private val seal: () -> TokenSeal? = { null },
    /** The origin and base path the provider sends browsers back to. */
    private val callbackBase: String = "",
    private val allowHttp: Boolean = false,
    /** WORDPERCH_PASSWORD_SIGN_IN=on: the owner's way back in if the provider fails while password sign-in is off. */
    val passwordForced: Boolean = false,
    private val sessionsFor: (OpenIdConnect) -> ProviderSessions = { ProviderSessions(store, it, seal) },
) {
    private class Built(val oidc: OpenIdConnect, val sessions: ProviderSessions)
    @Volatile private var built: Built? = null
    @Volatile private var loaded = false

    val oidc: OpenIdConnect? get() = environment ?: admin()?.oidc
    val sessions: ProviderSessions? get() = if (environment != null) environmentSessions else admin()?.sessions
    val source: String? get() = when {
        environment != null -> "environment"
        admin() != null -> "admin"
        else -> null
    }
    val redirectUri get() = "$callbackBase/api/v2/auth/oidc/callback"
    val logoutUri get() = "$callbackBase/api/v2/auth/oidc/backchannel-logout"

    /** Whether readers may sign in with their Kavita password or key: always while no provider is set. */
    fun passwordSignIn(): Boolean = passwordForced || oidc == null || IdentityStore.text(store, PASSWORD) != "false"

    private fun admin(): Built? {
        if (loaded) return built
        synchronized(this) {
            if (loaded) return built
            val settings = IdentityStore.text(store, ISSUER)?.let { issuer -> adminSettings(issuer) }
            // A kept secret can't be opened until the library and its key are loaded; try again on the next request.
            if (settings === WAITING) return null
            built = (settings as OidcSettings?)?.let { OpenIdConnect(it).let { oidc -> Built(oidc, sessionsFor(oidc)) } }
            loaded = true
            return built
        }
    }

    private fun adminSettings(issuer: String): Any? {
        val sealed = IdentityStore.secret(store, CLIENT_SECRET)
        val secret = if (sealed == null) null else (seal() ?: return WAITING).let { s ->
            runCatching { s.open(sealed, SECRET_CONTEXT) }.getOrNull() ?: return null
        }
        return runCatching {
            settingsOf(issuer, IdentityStore.text(store, CLIENT_ID).orEmpty(), secret, IdentityStore.text(store, NAME) ?: "single sign-on",
                IdentityStore.text(store, ROLE_CLAIM) ?: "groups", IdentityStore.list(store, ADMIN_GROUPS), IdentityStore.list(store, READER_GROUPS))
        }.getOrNull()
    }

    private fun settingsOf(issuer: String, clientId: String, secret: String?, name: String, roleClaim: String,
                           admins: List<String>, readers: List<String>) = OidcSettings(
        issuer = issuer.trim(),
        clientId = clientId.trim(), clientSecret = secret, name = name.trim(), redirectUri = redirectUri,
        scopes = listOf("openid", "profile", "email"), roleClaim = roleClaim.trim(), readerRoles = readers.toSet(), adminRoles = admins.toSet(),
        allowHttp = allowHttp,
    )

    /**
     * Checks [change] by asking the provider for its discovery document, then keeps it. Returns null when kept, or
     * the reason it wasn't: `oidc_managed_by_environment`, `oidc_misconfigured`, `oidc_secret_unavailable` or what
     * discovery said.
     */
    suspend fun save(change: IdentitySetupChange, now: Long): String? {
        if (environment != null) return "oidc_managed_by_environment"
        val groups = listOf(change.adminGroups, change.readerGroups)
        if (groups.any { list -> list.size > 50 || list.any { !groupName(it) } }) return "oidc_misconfigured"
        val keep = change.clientSecret == null
        val secret = when {
            keep -> IdentityStore.secret(store, CLIENT_SECRET)?.let { sealed ->
                val s = seal() ?: return "oidc_secret_unavailable"
                runCatching { s.open(sealed, SECRET_CONTEXT) }.getOrNull() ?: return "oidc_secret_unavailable"
            }
            change.clientSecret.isEmpty() -> null
            change.clientSecret.length > 512 || change.clientSecret.any(Char::isISOControl) -> return "oidc_misconfigured"
            else -> change.clientSecret.trim()
        }
        val settings = try {
            settingsOf(change.issuer, change.clientId, secret, change.name, change.roleClaim, change.adminGroups, change.readerGroups)
        } catch (_: IllegalArgumentException) {
            return "oidc_misconfigured"
        } catch (failure: OidcFailure) {
            return failure.reason
        }
        // The provider must answer for this issuer before anyone relies on it.
        try { OpenIdConnect(settings).discovery() } catch (failure: OidcFailure) { return failure.reason }
        val sealed = if (keep || secret == null) null else (seal() ?: return "oidc_secret_unavailable").seal(secret, SECRET_CONTEXT)
        store.transaction { db ->
            IdentityStore.put(db, ISSUER, settings.issuer)
            IdentityStore.put(db, CLIENT_ID, settings.clientId)
            IdentityStore.put(db, NAME, settings.name)
            IdentityStore.put(db, ROLE_CLAIM, settings.roleClaim)
            IdentityStore.put(db, ADMIN_GROUPS, Json.encodeToString(ListSerializer(String.serializer()), change.adminGroups.map(String::trim)))
            IdentityStore.put(db, READER_GROUPS, Json.encodeToString(ListSerializer(String.serializer()), change.readerGroups.map(String::trim)))
            when {
                sealed != null -> IdentityStore.putSecret(db, CLIENT_SECRET, sealed, now)
                !keep -> IdentityStore.removeSecret(db, CLIENT_SECRET)
            }
        }
        reload()
        return null
    }

    /** Removes the owner's provider. Refused while password sign-in is off, so nobody is left without a way in. */
    fun remove(): String? {
        if (environment != null) return "oidc_managed_by_environment"
        if (!passwordForced && IdentityStore.text(store, PASSWORD) == "false") return "password_sign_in_required"
        store.transaction { db ->
            for (name in listOf(ISSUER, CLIENT_ID, NAME, ROLE_CLAIM, ADMIN_GROUPS, READER_GROUPS)) IdentityStore.delete(db, name)
            IdentityStore.removeSecret(db, CLIENT_SECRET)
        }
        reload()
        return null
    }

    /** Turns password sign-in on or off. Off needs a working provider; returns the reason when refused. */
    fun passwordSignIn(on: Boolean): String? {
        if (!on && oidc == null) return "oidc_required"
        store.transaction { db -> IdentityStore.put(db, PASSWORD, on.toString()) }
        return null
    }

    fun reload() = synchronized(this) { loaded = false; built = null }

    fun body(): IdentitySetup {
        val settings = oidc?.settings
        val stored = IdentityStore.text(store, ISSUER)
        return IdentitySetup(
            source = source ?: stored?.let { "admin" },
            issuer = settings?.issuer ?: stored,
            clientId = settings?.clientId ?: IdentityStore.text(store, CLIENT_ID),
            name = settings?.name ?: IdentityStore.text(store, NAME),
            hasSecret = settings?.clientSecret != null || (environment == null && IdentityStore.secret(store, CLIENT_SECRET) != null),
            roleClaim = settings?.roleClaim ?: IdentityStore.text(store, ROLE_CLAIM) ?: "groups",
            adminGroups = settings?.adminRoles?.sorted() ?: IdentityStore.list(store, ADMIN_GROUPS),
            readerGroups = settings?.readerRoles?.sorted() ?: IdentityStore.list(store, READER_GROUPS),
            redirectUri = settings?.redirectUri ?: redirectUri,
            logoutUri = settings?.redirectUri?.replace("/callback", "/backchannel-logout") ?: logoutUri,
            passwordSignIn = passwordSignIn(),
            passwordSignInForced = passwordForced,
            groups = store.dataSource.connection.use(GroupPermissions::all),
        )
    }

    companion object {
        private const val ISSUER = "oidc.issuer"
        private const val CLIENT_ID = "oidc.client_id"
        private const val NAME = "oidc.name"
        private const val ROLE_CLAIM = "oidc.role_claim"
        private const val ADMIN_GROUPS = "oidc.admin_groups"
        private const val READER_GROUPS = "oidc.reader_groups"
        private const val PASSWORD = "password_sign_in"
        private const val CLIENT_SECRET = "oidc.client_secret"
        private const val SECRET_CONTEXT = "wordperch.server-secret/v1/oidc.client_secret"
        private val WAITING = Any()

        fun groupName(name: String) = name.trim().let { it.isNotEmpty() && it.length <= 128 && it.none(Char::isISOControl) }
    }
}

/** The owner's sign-in settings and kept secrets, in `server_setting` and `server_secret`. */
internal object IdentityStore {
    private val json = Json { ignoreUnknownKeys = true }

    fun text(store: Store, name: String): String? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT value FROM server_setting WHERE name=?").use {
            it.setString(1, name)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }
    }

    fun list(store: Store, name: String): List<String> =
        text(store, name)?.let { runCatching { json.decodeFromString(ListSerializer(String.serializer()), it) }.getOrNull() }.orEmpty()

    fun put(db: Connection, name: String, value: String) =
        db.prepareStatement("INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value").use {
            it.setString(1, name)
            it.setString(2, value)
            it.executeUpdate()
        }

    fun delete(db: Connection, name: String) =
        db.prepareStatement("DELETE FROM server_setting WHERE name=?").use { it.setString(1, name); it.executeUpdate() }

    fun secret(store: Store, name: String): ByteArray? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT ciphertext FROM server_secret WHERE name=?").use {
            it.setString(1, name)
            it.executeQuery().use { rows -> if (rows.next()) rows.getBytes(1) else null }
        }
    }

    fun putSecret(db: Connection, name: String, sealed: ByteArray, now: Long) =
        db.prepareStatement("INSERT INTO server_secret(name,ciphertext,updated_at) VALUES(?,?,?) ON CONFLICT(name) DO UPDATE SET ciphertext=excluded.ciphertext,updated_at=excluded.updated_at").use {
            it.setString(1, name)
            it.setBytes(2, sealed)
            it.setLong(3, now)
            it.executeUpdate()
        }

    fun removeSecret(db: Connection, name: String) =
        db.prepareStatement("DELETE FROM server_secret WHERE name=?").use { it.setString(1, name); it.executeUpdate() }
}

/**
 * Permissions by provider group (#138). At each sign-in a reader's groups set their permissions, unless the owner set
 * that reader's by hand: the owner's choice always wins. A reader in no mapped group keeps the default, everything
 * their Kavita account allows; limit who may sign in at all with the reader groups.
 */
internal object GroupPermissions {
    private val json = Json { ignoreUnknownKeys = true }
    const val MAX = 50

    fun all(db: Connection): List<GroupPermission> =
        db.prepareStatement("SELECT group_name,libraries,download,upload,metadata,intelligence FROM oidc_group_permission ORDER BY group_name").use {
            it.executeQuery().use { rows ->
                buildList {
                    while (rows.next()) add(GroupPermission(rows.getString(1),
                        rows.getString(2)?.let { list -> json.decodeFromString(ListSerializer(ProviderIdSerializer), list) },
                        rows.getInt(3) == 1, rows.getInt(4) == 1, rows.getInt(5) == 1, rows.getInt(6) == 1))
                }
            }
        }

    fun valid(groups: List<GroupPermission>): Boolean = groups.size <= MAX && groups.map { it.group.trim() }.distinct().size == groups.size &&
        groups.all { g -> IdentityProvider.groupName(g.group) && (g.libraries == null || g.libraries.size <= 1000 &&
            g.libraries.all { it.isNotEmpty() && it.length <= wordperch.server.library.LibraryIds.MAX && it.none(Char::isISOControl) }) }

    fun replace(db: Connection, groups: List<GroupPermission>, now: Long) {
        db.createStatement().use { it.executeUpdate("DELETE FROM oidc_group_permission") }
        for (g in groups) db.prepareStatement("INSERT INTO oidc_group_permission VALUES(?,?,?,?,?,?,?)").use {
            it.setString(1, g.group.trim())
            it.setString(2, g.libraries?.distinct()?.sorted()?.let { list -> Json.encodeToString(ListSerializer(ProviderIdSerializer), list) })
            it.setInt(3, if (g.download) 1 else 0)
            it.setInt(4, if (g.upload) 1 else 0)
            it.setInt(5, if (g.metadata) 1 else 0)
            it.setInt(6, if (g.intelligence) 1 else 0)
            it.setLong(7, now)
            it.executeUpdate()
        }
    }

    /** What [groups] allow together, or null when no mapping names any of them. */
    fun merged(mappings: List<GroupPermission>, groups: Set<String>): ReaderPermissions? {
        val matched = mappings.filter { it.group in groups }.ifEmpty { return null }
        return ReaderPermissions(
            libraries = if (matched.any { it.libraries == null }) null else matched.flatMap { it.libraries.orEmpty() }.distinct().sorted(),
            download = matched.any { it.download },
            upload = matched.any { it.upload },
            metadata = matched.any { it.metadata },
            intelligence = matched.any { it.intelligence },
        )
    }

    /**
     * Sets [principal]'s permissions from their [groups], keeping the owner's request limits. Leaves a reader the
     * owner set by hand as they are, and does nothing while no group is mapped.
     */
    fun apply(db: Connection, principal: String, groups: Set<String>, now: Long) {
        val mappings = all(db).ifEmpty { return }
        if (ReaderPermissionStore.setBy(db, principal) == "owner") return
        val current = ReaderPermissionStore.read(db, principal)
        val granted = merged(mappings, groups) ?: ReaderPermissions.ALL
        ReaderPermissionStore.write(db, principal, granted.copy(dailyRequests = current.dailyRequests, monthlyRequests = current.monthlyRequests),
            now, setBy = "groups")
    }
}

/** The email the owner expects each reader to sign in with (#138). */
internal object SignInEmails {
    fun of(db: Connection, principal: String): String? =
        db.prepareStatement("SELECT email FROM reader_sign_in_email WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    fun reader(db: Connection, email: String): String? =
        db.prepareStatement("SELECT principal_id FROM reader_sign_in_email WHERE email=?").use {
            it.setString(1, email)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    /** Sets or clears [principal]'s email. Returns false when another reader has it. */
    fun set(db: Connection, principal: String, email: String?, now: Long): Boolean {
        if (email == null) {
            db.prepareStatement("DELETE FROM reader_sign_in_email WHERE principal_id=?").use { it.setString(1, principal); it.executeUpdate() }
            return true
        }
        reader(db, email)?.let { if (it != principal) return false }
        db.prepareStatement("INSERT INTO reader_sign_in_email VALUES(?,?,?) ON CONFLICT(principal_id) DO UPDATE SET email=excluded.email,set_at=excluded.set_at").use {
            it.setString(1, principal)
            it.setString(2, email)
            it.setLong(3, now)
            it.executeUpdate()
        }
        return true
    }
}
