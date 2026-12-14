package wordperch.server.admin

import wordperch.server.keys.ownerKey

import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.put
import io.ktor.server.routing.post
import io.ktor.server.routing.delete
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.server.ServerContext
import wordperch.server.http.*
import wordperch.server.library.activeSource
import wordperch.server.library.LibraryChange
import wordperch.server.library.LibraryOrder
import wordperch.server.library.NewLibrary
import wordperch.server.library.ReaderFailure
import wordperch.server.library.Catalog
import wordperch.server.library.WorkMatches
import java.lang.management.ManagementFactory
import java.nio.file.Files
import java.time.Instant

@Serializable internal data class Showcase(val covers: List<String>, val name: String = DEFAULT_SERVER_NAME)

@Serializable internal data class ServerHealth(
    val cpuPercent: Int?, val memoryPercent: Int?, val diskPercent: Int?, val diskUsedBytes: Long?, val diskTotalBytes: Long?,
)

@Serializable internal data class AdminOverview(
    val version: String,
    val uptimeSeconds: Long,
    val kavitaOrigin: String?,
    /** The catalogue size the last time a reader opened the whole library, or null before that. */
    val books: Int?,
    val readers: Int,
    val devices: Int,
    val plugins: Int,
    val pluginsWaiting: Int,
    val signInCovers: Int,
    val health: ServerHealth,
)

@Serializable internal data class AdminDevice(val id: String, val name: String, val expiresAt: Long)
@Serializable internal data class AdminReader(
    val id: String, val name: String, val active: Boolean, val signedIn: Boolean, val devices: List<AdminDevice>,
    /** The reader linked an identity-provider account and can sign in with it. */
    val oidcLinked: Boolean = false,
    /** The secrets the reader keeps in the credential vault: which ones and their state, never a value or handle. */
    val credentials: List<AdminCredential> = emptyList(),
)
@Serializable internal data class AdminCredential(val kind: String, val provider: String, val state: String, val updatedAt: Long)
@Serializable internal data class AdminReaders(val readers: List<AdminReader>)

internal val serverVersion: String =
    ServerSettings::class.java.`package`?.implementationVersion ?: "dev"

/** What the owner's admin pages show, plus the anonymous sign-in wall. */
internal fun Route.adminRoutes(ctx: ServerContext) {
    val store = ctx.store

    // The sign-in wall: covers only, addressed by position. Nothing here names a book or a reader.
    get("/api/v2/showcase") {
        val library = ctx.setup?.active
        val slots = if (library == null || !withContext(Dispatchers.IO) { ServerSettings.signInCovers(store) }) emptyList()
        else library.showcase.slots()
        call.response.header("Cache-Control", "no-store")
        call.respond(Showcase(slots.map { "showcase/$it" }, withContext(Dispatchers.IO) { ServerSettings.name(store) }))
    }
    get("/api/v2/showcase/{slot}") {
        val library = ctx.setup?.active
        val slot = call.parameters["slot"]?.toIntOrNull()
        val cover = if (library == null || slot == null || !withContext(Dispatchers.IO) { ServerSettings.signInCovers(store) }) null
        else withContext(Dispatchers.IO) { library.showcase.cover(slot) }
        if (cover == null) {
            call.error(HttpStatusCode.NotFound, "book_not_found")
            return@get
        }
        call.response.header("Cache-Control", "public, max-age=3600")
        call.response.header("X-Content-Type-Options", "nosniff")
        call.respondBytes(cover.bytes, ContentType.parse(cover.type))
    }

    get("/api/v2/admin/overview") {
        call.owner(ctx) ?: return@get
        val overview = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val source = activeSource(db)
                fun count(sql: String, vararg args: Any): Int = db.prepareStatement(sql).use { q ->
                    args.forEachIndexed { i, a -> q.setObject(i + 1, a) }
                    q.executeQuery().use { if (it.next()) it.getInt(1) else 0 }
                }
                val now = Instant.now().epochSecond
                val readers = if (source == null) 0 else count("SELECT count(*) FROM library_reader WHERE connection_id=? AND active=1", source.id)
                val devices = count("SELECT count(*) FROM display_device WHERE expires_at>?", now)
                val plugins = ctx.plugins?.list().orEmpty()
                AdminOverview(
                    version = serverVersion,
                    uptimeSeconds = ManagementFactory.getRuntimeMXBean().uptime / 1000,
                    kavitaOrigin = source?.origin,
                    books = ServerSettings.catalogTotal(store),
                    readers = readers,
                    devices = devices,
                    plugins = plugins.size,
                    pluginsWaiting = plugins.count { it.status.name.contains("APPROV", ignoreCase = true) },
                    signInCovers = ctx.setup?.active?.showcase?.slots()?.size ?: 0,
                    health = health(ctx),
                )
            }
        }
        call.privateResponse()
        call.respond(overview)
    }

    get("/api/v2/admin/readers") {
        call.owner(ctx) ?: return@get
        val readers = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val source = activeSource(db) ?: return@use emptyList()
                val now = Instant.now().epochSecond
                val devices = db.prepareStatement("SELECT id,principal_id,name,expires_at FROM display_device WHERE expires_at>? ORDER BY name").use { q ->
                    q.setLong(1, now)
                    q.executeQuery().use { rows ->
                        buildList { while (rows.next()) add(rows.getString(2) to AdminDevice(rows.getString(1), rows.getString(3), rows.getLong(4))) }
                    }
                }.groupBy({ it.first }, { it.second })
                val credentials = wordperch.server.vault.CredentialVault.summaries(db, now)
                db.prepareStatement("""
                    SELECT r.id,r.name,r.active,
                      EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.expiry>?),
                      EXISTS(SELECT 1 FROM reader_oidc_identity o WHERE o.principal_id=r.id)
                    FROM library_reader r WHERE r.connection_id=? ORDER BY r.active DESC, lower(r.name)
                """).use { q ->
                    q.setLong(1, now)
                    q.setString(2, source.id)
                    q.executeQuery().use { rows ->
                        buildList {
                            while (rows.next()) {
                                val id = rows.getString(1)
                                add(AdminReader(id, rows.getString(2), rows.getInt(3) == 1, rows.getInt(4) == 1, devices[id].orEmpty(), rows.getInt(5) == 1,
                                    credentials[id].orEmpty()))
                            }
                        }
                    }
                }
            }
        }
        call.privateResponse()
        call.respond(AdminReaders(readers))
    }

    // The owner's libraries (#186): the first one, then the others in the owner's order.
    get("/api/v2/admin/libraries") {
        call.owner(ctx) ?: return@get
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        call.privateResponse()
        call.respond(setup.libraries())
    }
    post("/api/v2/admin/libraries") {
        call.sourceOwner(store, ctx.config) ?: return@post
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        val body = call.sourceRequest<NewLibrary>("invalid_library", 8192) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, setup.addLibrary(body))
    }
    put("/api/v2/admin/libraries/order") {
        call.sourceOwner(store, ctx.config) ?: return@put
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        val body = call.sourceRequest<LibraryOrder>("invalid_library", 65536) ?: return@put
        call.privateResponse()
        call.respond(setup.orderLibraries(body))
    }
    put("/api/v2/admin/libraries/{id}") {
        call.sourceOwner(store, ctx.config) ?: return@put
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        val id = call.parameters["id"].orEmpty()
        val body = call.sourceRequest<LibraryChange>("invalid_library") ?: return@put
        call.privateResponse()
        call.respond(setup.enableLibrary(id, body))
    }
    delete("/api/v2/admin/libraries/{id}") {
        call.sourceOwner(store, ctx.config) ?: return@delete
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        call.privateResponse()
        call.respond(setup.removeLibrary(call.parameters["id"].orEmpty()))
    }

    // The same book in several libraries (#187): automatic links, likely pairs and the owner's decisions.
    get("/api/v2/admin/works/matches") {
        call.owner(ctx) ?: return@get
        val setup = ctx.setup ?: throw ReaderFailure("source_not_configured")
        val names = setup.libraries().libraries.associate { it.id to it.name }
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { store.dataSource.connection.use { WorkMatches.matches(it, names) } })
    }
    post("/api/v2/admin/works/{work}/copies/{copy}/split") {
        call.sourceOwner(store, ctx.config) ?: return@post
        val work = call.parameters["work"].orEmpty()
        val copy = call.parameters["copy"].orEmpty()
        val now = java.time.Instant.now().epochSecond
        val split = withContext(Dispatchers.IO) { store.transaction { WorkMatches.split(it, work, copy, now) } }
        Catalog.version.incrementAndGet()
        call.privateResponse()
        call.respond(WorkSplit(split))
    }
    post("/api/v2/admin/works/decisions") {
        call.sourceOwner(store, ctx.config) ?: return@post
        val body = call.sourceRequest<WorkPair>("invalid_decision") ?: return@post
        if (body.a == body.b || listOf(body.a, body.b).any { it.length !in 1..128 }) throw ReaderFailure("invalid_decision")
        val now = java.time.Instant.now().epochSecond
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                val known = db.prepareStatement("SELECT count(*) FROM library_series WHERE id IN (?, ?)").use {
                    it.setString(1, body.a); it.setString(2, body.b); it.executeQuery().use { r -> r.next(); r.getInt(1) }
                }
                if (known != 2) throw ReaderFailure("book_not_found")
                WorkMatches.decide(db, body.a, body.b, "different", now)
            }
        }
        call.respond(HttpStatusCode.NoContent)
    }
    delete("/api/v2/admin/works/decisions/{a}/{b}") {
        call.sourceOwner(store, ctx.config) ?: return@delete
        val a = call.parameters["a"].orEmpty()
        val b = call.parameters["b"].orEmpty()
        withContext(Dispatchers.IO) { store.transaction { WorkMatches.reverse(it, a, b) } }
        call.respond(HttpStatusCode.NoContent)
    }

    // The environment's OpenRouter route, when it lists one: it then decides, and Admin only shows it (#207).
    fun listed() = (ctx.setup?.envAccounts ?: ctx.setup?.takeIf { it.ownerAccounts == null }?.accounts)
        ?.routes?.firstOrNull { it.id == "openrouter" }
    fun settings(): ServerSettingsBody {
        val saved = ServerSettings.read(store).copy(claudeOffered = ctx.aiSignIns.offers("claude"), codexOffered = ctx.aiSignIns.offers("codex"))
        val fixed = listed() ?: return saved
        return saved.copy(readerOpenCode = saved.readerOpenCode.copy(on = true, freeModel = fixed.model, fixed = true))
    }
    get("/api/v2/admin/settings") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { settings() })
    }
    put("/api/v2/admin/settings") {
        call.sourceOwner(store, ctx.config) ?: return@put
        val body = call.sourceRequest<ServerSettingsChange>("invalid_settings") ?: return@put
        if (body.readerOpenCode != null && listed() != null) return@put call.error(HttpStatusCode.Conflict, "reader_keys_fixed")
        // Turning on ChatGPT through Codex records the reader the owner is signed in as here: the operator (#170).
        val reader = if (body.codexOperator == true) runCatching {
            ctx.setup?.active?.readerId(call.request.cookies[readerCookie])
        }.getOrNull() ?: return@put call.error(HttpStatusCode.Conflict, "codex_operator_reader_required") else null
        // The voice is only ever the operator's: it needs the operator's plan on, now or in this same change.
        if (body.codexVoice == true && body.codexOperator != true &&
            (body.codexOperator == false || withContext(Dispatchers.IO) { ServerSettings.codexOperator(store) } == null))
            return@put call.error(HttpStatusCode.Conflict, "codex_voice_operator_required")
        if (!withContext(Dispatchers.IO) { ServerSettings.write(store, body, reader) }) return@put call.error(HttpStatusCode.BadRequest, "invalid_settings")
        // Readers' OpenCode turns on or off for the next request, with no restart.
        if (body.readerOpenCode != null) ctx.setup?.refreshAccounts()
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { settings() })
    }
}

internal suspend fun ApplicationCall.owner(ctx: ServerContext): String? {
    // The owner's API key with the admin scope acts as the owner (#149); the key check already ran.
    if (ownerKey() != null) return withContext(Dispatchers.IO) { ctx.store.ownerName() }
    val owner = withContext(Dispatchers.IO) { ctx.store.ownerForSession(request.cookies[cookieName]) }
    if (owner == null) error(HttpStatusCode.Forbidden, "owner_required")
    return owner
}

private fun health(ctx: ServerContext): ServerHealth {
    val os = ManagementFactory.getOperatingSystemMXBean() as? com.sun.management.OperatingSystemMXBean
    val cpu = os?.cpuLoad?.takeIf { it >= 0 }?.let { (it * 100).toInt() }
    val memory = os?.let { if (it.totalMemorySize > 0) ((it.totalMemorySize - it.freeMemorySize) * 100 / it.totalMemorySize).toInt() else null }
    val disk = try { Files.getFileStore(ctx.store.statePath) } catch (_: Exception) { null }
    val total = disk?.totalSpace
    val used = disk?.let { it.totalSpace - it.usableSpace }
    return ServerHealth(cpu, memory, if (total != null && total > 0 && used != null) (used * 100 / total).toInt() else null, used, total)
}

/** The work a split copy became (#187). */
@Serializable
internal data class WorkSplit(val work: String)

/** Two works the owner says are different books (#187). */
@Serializable
internal data class WorkPair(val a: String, val b: String)
