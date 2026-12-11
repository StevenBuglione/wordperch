package wordperch.server.metadata

import wordperch.server.http.*
import wordperch.server.library.*

import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.call
import io.ktor.server.application.install
import io.ktor.server.engine.embeddedServer
import io.ktor.server.http.content.staticFiles
import io.ktor.server.http.content.LocalPathContent
import io.ktor.server.plugins.partialcontent.PartialContent
import io.ktor.server.netty.Netty
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.plugins.ratelimit.RateLimit
import io.ktor.server.plugins.ratelimit.RateLimitName
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.request.contentType
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.response.respondRedirect
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import io.ktor.server.routing.route
import io.ktor.server.routing.Route
import io.ktor.server.routing.routing
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.sql.SQLException
import java.time.Instant
import kotlin.io.path.Path
import kotlin.system.exitProcess
import kotlin.time.Duration.Companion.seconds
import wordperch.server.ServerContext

@Suppress("UNUSED_VARIABLE")
internal fun Route.metadataRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    route("/api/v2/admin/curator-grants") {
        get {
            val owner = call.request.cookies[cookieName]
            if (withContext(Dispatchers.IO) { store.ownerForSession(owner) } == null) throw ReaderFailure("owner_required")
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.manageCuratorGrants(owner))
        }
        put("/{id}") {
            val owner = call.sourceOwner(store, config) ?: return@put
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
            val input = call.sourceRequest<CuratorGrantUpdate>("invalid_enrichment_edit") ?: return@put
            call.privateResponse()
            call.respond(library.manageCuratorGrants(owner, id to input).single())
        }
    }
    route("/api/v2/editions/{edition}/enrichments") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val edition = requireNotNull(call.parameters["edition"])
            call.privateResponse()
            call.respond(library.readEditionEnrichments(call.request.cookies[readerCookie], edition))
        }
        patch("/{field...}") {
            if (!call.trustedMutation(config)) return@patch
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val edition = requireNotNull(call.parameters["edition"])
            val fieldKey = call.parameters.getAll("field")?.joinToString("/").orEmpty()
            val input = call.sourceRequest<EnrichmentEditRequest>("invalid_enrichment_edit", 16_384) ?: return@patch
            if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_enrichment_edit")
            call.privateResponse()
            call.respond(library.editEditionEnrichment(call.request.cookies[readerCookie], edition, fieldKey, input))
        }
    }
    route("/api/v2/admin/metadata/jobs") {
        get {
            val owner = call.request.cookies[cookieName]
            if (withContext(Dispatchers.IO) { store.ownerForSession(owner) } == null) throw ReaderFailure("owner_required")
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) { store.dataSource.connection.use { db -> adminMetadataJobs(db) } })
        }
        for (action in listOf("cancel", "retry")) post("/{id}/$action") {
            call.sourceOwner(store, config) ?: return@post
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_job_not_found")
            val now = Instant.now().epochSecond
            call.privateResponse()
            call.respond(withContext(Dispatchers.IO) {
                store.transaction { db ->
                    val principal = metadataJobOwner(db, id)
                    if (action == "cancel") cancelMetadataJob(db, principal, id, now) else retryMetadataJob(db, principal, id, now)
                }
            })
        }
    }
    route("/api/v2/metadata") {
        get("/batches") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.listMetadataBatchesForReader(call.request.cookies[readerCookie]))
        }
        post("/batches") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<CreateMetadataBatchRequest>("invalid_metadata_batch", 32_768) ?: return@post
            if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_metadata_batch")
            val batch = library.createMetadataBatchForReader(call.request.cookies[readerCookie], input, registry)
            call.privateResponse()
            call.respond(HttpStatusCode.Accepted, batch)
        }
        get("/batches/{id}") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_batch_not_found")
            call.privateResponse()
            call.respond(library.readMetadataBatchForReader(call.request.cookies[readerCookie], id))
        }
        get("/jobs/{id}") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_job_not_found")
            call.privateResponse()
            call.respond(library.readMetadataJobForReader(call.request.cookies[readerCookie], id))
        }
        post("/jobs/{id}/cancel") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_job_not_found")
            call.privateResponse()
            call.respond(library.cancelMetadataJobForReader(call.request.cookies[readerCookie], id))
        }
        post("/jobs/{id}/retry") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_job_not_found")
            call.privateResponse()
            call.respond(library.retryMetadataJobForReader(call.request.cookies[readerCookie], id))
        }
        route("/schedules") {
            get {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                call.privateResponse()
                call.respond(library.listMetadataSchedulesForReader(call.request.cookies[readerCookie]))
            }
            post {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<CreateMetadataScheduleRequest>("invalid_metadata_schedule", 32_768) ?: return@post
                call.privateResponse()
                call.respond(HttpStatusCode.Created, library.createMetadataScheduleForReader(call.request.cookies[readerCookie], input, registry))
            }
            get("/{id}") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_schedule_not_found")
                call.privateResponse()
                call.respond(library.readMetadataScheduleForReader(call.request.cookies[readerCookie], id))
            }
            patch("/{id}") {
                if (!call.trustedMutation(config)) return@patch
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_schedule_not_found")
                val input = call.sourceRequest<UpdateMetadataScheduleRequest>("invalid_metadata_schedule") ?: return@patch
                call.privateResponse()
                call.respond(library.updateMetadataScheduleForReader(call.request.cookies[readerCookie], id, input))
            }
            delete("/{id}") {
                if (!call.trustedMutation(config)) return@delete
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("metadata_schedule_not_found")
                call.privateResponse()
                call.respond(library.deleteMetadataScheduleForReader(call.request.cookies[readerCookie], id))
            }
        }
        post("/exports") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<MetadataExportRequest>("invalid_enrichment_export") ?: return@post
            val zipBytes = library.exportEditionEnrichments(call.request.cookies[readerCookie], input)
            call.privateResponse()
            call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=wordperch-metadata.wordperch.zip")
            call.respondBytes(zipBytes, ContentType.parse("application/zip"))
        }
        post("/imports") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val audience = call.request.queryParameters["audience"] ?: "private"
            val dryRun = call.request.queryParameters["dryRun"] != "false"
            val operationId = call.request.headers["Idempotency-Key"]?.takeIf(uuidFormat::matches)
            val payload = call.request.receiveChannel().readBuffer(4 * 1024 * 1024L + 1).readByteArray()
            if (payload.isEmpty() || payload.size > 4 * 1024 * 1024) throw ReaderFailure("invalid_enrichment_import")
            call.privateResponse()
            call.respond(library.importEditionEnrichments(call.request.cookies[readerCookie], payload, audience, dryRun, operationId))
        }
    }
}

