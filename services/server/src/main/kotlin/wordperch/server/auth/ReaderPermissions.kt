package wordperch.server.auth

import kotlinx.serialization.builtins.ListSerializer
import wordperch.library.ProviderIdSerializer
import wordperch.library.ProviderId
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCallPipeline
import io.ktor.server.application.call
import io.ktor.server.request.httpMethod
import io.ktor.server.request.path
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.http.displayCookie
import wordperch.server.http.error
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import java.sql.Connection

/**
 * What the owner lets one reader do, on top of what their Kavita account allows. Everything is allowed until the
 * owner narrows it, so existing readers keep what they have. [libraries] lists Kavita library IDs; null means all.
 */
@Serializable
internal data class ReaderPermissions(
    val libraries: List<ProviderId>? = null,
    val download: Boolean = true,
    val upload: Boolean = true,
    val metadata: Boolean = true,
    val intelligence: Boolean = true,
    /** Requests sent to a model in any 24 hours, or null for no limit. */
    val dailyRequests: Int? = null,
    /** Requests sent to a model in any 30 days, or null for no limit. */
    val monthlyRequests: Int? = null,
) {
    fun allows(permission: Permission): Boolean = when (permission) {
        Permission.DOWNLOAD -> download
        Permission.UPLOAD -> upload
        Permission.METADATA -> metadata
        Permission.INTELLIGENCE -> intelligence
    }

    /** Limits are positive, at most [MAX_REQUESTS], and a daily limit is no larger than a monthly one. */
    fun limitsValid(): Boolean {
        val daily = dailyRequests; val monthly = monthlyRequests
        return (daily == null || daily in 1..MAX_REQUESTS) && (monthly == null || monthly in 1..MAX_REQUESTS) &&
            (daily == null || monthly == null || daily <= monthly)
    }

    /** The libraries the reader may see, out of those their Kavita account lists. */
    fun <V> narrow(granted: Map<String, V>): Map<String, V> = libraries?.toSet()?.let { allowed -> granted.filterKeys { it in allowed } } ?: granted

    companion object {
        val ALL = ReaderPermissions()
        const val MAX_REQUESTS = 100_000
    }
}

internal enum class Permission(val code: String) { DOWNLOAD("download"), UPLOAD("upload"), METADATA("metadata"), INTELLIGENCE("intelligence") }

internal object ReaderPermissionStore {
    private val json = Json { ignoreUnknownKeys = true }

    fun read(db: Connection, principal: String): ReaderPermissions =
        db.prepareStatement("SELECT libraries,download,upload,metadata,intelligence,daily_requests,monthly_requests FROM reader_permission WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { rows ->
                if (!rows.next()) ReaderPermissions.ALL
                else ReaderPermissions(
                    rows.getString(1)?.let { list -> json.decodeFromString(ListSerializer(ProviderIdSerializer), list) },
                    rows.getInt(2) == 1, rows.getInt(3) == 1, rows.getInt(4) == 1, rows.getInt(5) == 1,
                    rows.getInt(6).takeUnless { rows.wasNull() }, rows.getInt(7).takeUnless { rows.wasNull() },
                )
            }
        }

    /** "owner" when the owner set this reader's permissions by hand, "groups" when the provider's groups did, or null. */
    fun setBy(db: Connection, principal: String): String? =
        db.prepareStatement("SELECT set_by FROM reader_permission WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    fun write(db: Connection, principal: String, permissions: ReaderPermissions, now: Long, setBy: String = "owner") {
        val libraries = permissions.libraries?.distinct()?.sorted()
        require(libraries == null || (libraries.size <= 1000 && libraries.all { it.isNotEmpty() && it.length <= wordperch.server.library.LibraryIds.MAX && it.none(Char::isISOControl) })) { "invalid_permissions" }
        require(permissions.limitsValid()) { "invalid_permissions" }
        db.prepareStatement("""
            INSERT INTO reader_permission(principal_id,libraries,download,upload,metadata,intelligence,updated_at,daily_requests,monthly_requests,set_by)
            VALUES(?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(principal_id) DO UPDATE SET libraries=excluded.libraries,download=excluded.download,upload=excluded.upload,
                metadata=excluded.metadata,intelligence=excluded.intelligence,updated_at=excluded.updated_at,
                daily_requests=excluded.daily_requests,monthly_requests=excluded.monthly_requests,set_by=excluded.set_by
        """).use {
            it.setString(1, principal)
            it.setString(2, libraries?.let { list -> Json.encodeToString(ListSerializer(ProviderIdSerializer), list) })
            it.setInt(3, if (permissions.download) 1 else 0)
            it.setInt(4, if (permissions.upload) 1 else 0)
            it.setInt(5, if (permissions.metadata) 1 else 0)
            it.setInt(6, if (permissions.intelligence) 1 else 0)
            it.setLong(7, now)
            it.setObject(8, permissions.dailyRequests)
            it.setObject(9, permissions.monthlyRequests)
            it.setString(10, setBy)
            it.executeUpdate()
        }
    }

    /** The reader a reader session or paired display acts for, or null when the request carries neither. */
    fun principalFor(db: Connection, reader: String?, display: String?, now: Long): String? {
        fun lookup(sql: String, token: String?): String? {
            if (token == null || !tokenShape.matches(token)) return null
            return db.prepareStatement(sql).use {
                it.setBytes(1, verifier(token))
                it.setLong(2, now)
                it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
            }
        }
        return lookup("SELECT reader_id FROM reader_session WHERE verifier=? AND expiry>?", reader)
            ?: lookup("SELECT principal_id FROM display_device WHERE verifier=? AND expires_at>?", display)
    }

    private val tokenShape = Regex("[A-Za-z0-9_-]{43}")
}

/**
 * The permission an API request needs beyond being signed in, by method and path below the base path. Library and
 * download limits are applied where the reader's Kavita grants are read; these are the routes for uploads,
 * metadata changes and Intelligence.
 */
internal fun requiredPermission(method: HttpMethod, path: String): Permission? {
    val reads = method == HttpMethod.Get || method == HttpMethod.Head
    return when {
        method == HttpMethod.Post && (path == "/api/v2/me/import" || path == "/api/v2/metadata/imports") -> Permission.UPLOAD
        !reads && path == "/api/v2/metadata/exports" -> null
        !reads && (enrichments.matches(path) || path == "/api/v2/metadata" || path.startsWith("/api/v2/metadata/")) -> Permission.METADATA
        path.startsWith("/api/v2/intelligence/") || path == "/api/v2/assistant/turns" -> Permission.INTELLIGENCE
        path == "/api/v2/me/intelligence/devices" || path.startsWith("/api/v2/me/intelligence/devices/") -> Permission.INTELLIGENCE
        !reads && (path == "/api/v2/me/intelligence" || bookIntelligence.matches(path)) -> Permission.INTELLIGENCE
        bookAi.matches(path) || studyAi.matches(path) -> Permission.INTELLIGENCE
        // Making an agent token, or letting one make changes (#109); revoking one is always allowed.
        (method == HttpMethod.Post || method == HttpMethod.Patch) && (path == "/api/v2/me/agents" || path.startsWith("/api/v2/me/agents/")) ->
            Permission.INTELLIGENCE
        publicationExport.matches(path) -> Permission.DOWNLOAD
        else -> null
    }
}

private val enrichments = Regex("/api/v2/editions/[^/]+/enrichments(/.*)?")
private val bookIntelligence = Regex("/api/v2/me/books/[^/]+/intelligence")
private val bookAi = Regex("/api/v2/(display/)?books/[^/]+/(ask|study|read-to-place|xray/person|intelligence/bookmark(/.*)?)")
private val studyAi = Regex("/api/v2/editions/[^/]+/(study-prompt|study-notes|study-jobs)(/.*)?")
private val publicationExport = Regex("/api/v2/editions/[^/]+/publication/export")

/** Refuses, before any route runs, a request whose reader the owner has not allowed to do what it asks. */
internal fun Application.enforceReaderPermissions(store: Store, base: String) {
    intercept(ApplicationCallPipeline.Plugins) {
        val full = call.request.path()
        val path = if (base.isNotEmpty() && full.startsWith("$base/")) full.removePrefix(base) else full
        if (!path.startsWith("/api/v2/")) return@intercept
        val needed = requiredPermission(call.request.httpMethod, path) ?: return@intercept
        val denied = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val key = call.attributes.getOrNull(wordperch.server.keys.ApiKeyAttribute)
                val principal = (if (key != null) key.principal else ReaderPermissionStore.principalFor(db, call.request.cookies[readerCookie],
                    call.request.cookies[displayCookie], java.time.Instant.now().epochSecond)) ?: return@use false
                !ReaderPermissionStore.read(db, principal).allows(needed)
            }
        }
        if (denied) {
            call.error(HttpStatusCode.Forbidden, "permission_denied")
            finish()
        }
    }
}
