package wordperch.server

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

private val claimFormat = Regex("[A-Za-z0-9_-]{43}")
private val kavitaKeyFormat = Regex("[A-Za-z0-9._~-]{8,128}")
private val uuidFormat = Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")
private const val cookieName = "wordperch-owner"
private const val readerCookie = "wordperch-reader"
private const val displayCookie = "wordperch-display"
private val pairingLimit = RateLimitName("display-pairing")
private val displayCodeFormat = Regex("[23456789BCDFGHJKMNPQRSTVWXYZ]{8}")
private val readerSignInLimit = RateLimitName("reader-sign-in")

internal data class WebConfig(val origins: Set<String>, val base: String, val web: Path) {
    init {
        require(origins.isNotEmpty())
        require(base.isEmpty() || base.matches(Regex("(/[A-Za-z0-9_-]+)+"))) { "Invalid WORDPERCH_BASE_PATH." }
        for (origin in origins) {
            val uri = URI(origin)
            require(uri.host != null && uri.userInfo == null && uri.rawPath.isEmpty() &&
                uri.rawFragment == null && uri.rawQuery == null &&
                (uri.scheme == "https" || uri.scheme == "http" && uri.host in setOf("localhost", "127.0.0.1", "[::1]"))) {
                "Configure an HTTPS origin without a path, or a loopback HTTP origin."
            }
        }
    }
}

fun main(args: Array<String>) {
    try {
        run(args)
    } catch (error: Exception) {
        System.err.println("WordPerch could not start or run the command: ${error.message}")
        exitProcess(1)
    }
}

private fun run(args: Array<String>) {
    if (args.size == 3 && args[0] == "legacy" && args[1] == "inventory") {
        println(Json.encodeToString(inspectLegacySnapshot(Path(args[2]))))
        return
    }
    if (args.size == 3 && args[0] == "legacy" && args[1] == "dry-run") {
        println(Json.encodeToString(reviewLegacySnapshot(Path(args[2]))))
        return
    }
    if (args.size == 3 && args[0] == "backup" && args[1] == "verify") {
        println(Json.encodeToString(verifyDatabaseBackup(Path(args[2]))))
        return
    }
    if (args.size == 4 && args[0] == "backup" && args[1] == "restore") {
        println(Json.encodeToString(restoreDatabaseBackup(Path(args[2]), Path(args[3]))))
        return
    }
    val env = System.getenv()
    val state = Path(env["WORDPERCH_STATE_DIR"] ?: "data/state").toAbsolutePath().normalize()
    val assets = Path(env["WORDPERCH_ASSETS_DIR"] ?: "data/assets").toAbsolutePath().normalize()
    val store = Store(state, assets)
    if (args.size == 3 && args[0] == "backup" && args[1] == "create") {
        println(Json.encodeToString(backupDatabase(store, Path(args[2]))))
        return
    }
    if (args.size == 3 && args[0] == "backup" && args[1] == "create-with-originals") {
        println(Json.encodeToString(backupDatabase(store, Path(args[2]), assets)))
        return
    }
    if (args.size == 4 && args[0] == "legacy" && args[1] == "apply-bookmark") {
        println(Json.encodeToString(applyLegacyBookmark(store, Path(args[2]), Path(args[3]))))
        return
    }
    if (args.size == 4 && args[0] == "legacy" && args[1] == "apply-note") {
        println(Json.encodeToString(applyLegacyNote(store, Path(args[2]), Path(args[3]))))
        return
    }
    if (args.size == 4 && args[0] == "legacy" && args[1] == "apply-assets") {
        println(Json.encodeToString(applyLegacyAssets(store, assets, Path(args[2]), Path(args[3]))))
        return
    }
    if (args.size == 4 && args[0] == "legacy" && args[1] == "apply-outbox") {
        println(Json.encodeToString(applyLegacyClientOutbox(store, Path(args[2]), Path(args[3]))))
        return
    }
    if (args.size == 3 && args[0] == "legacy" && args[1] == "reconcile") {
        println(Json.encodeToString(reconcileLegacySnapshot(store, Path(args[2]))))
        return
    }
    if (args.isNotEmpty()) {
        when (args.toList()) {
            listOf("admin", "claim") -> println(store.issue(recovery = false))
            listOf("admin", "recover") -> println(store.issue(recovery = true))
            listOf("admin", "init-key") -> initializeKey(Path(requireNotNull(env["WORDPERCH_KEY_FILE"])))
            else -> error("Usage: wordperch [admin claim|admin recover|admin init-key|legacy inventory <snapshot.zip>|legacy dry-run <snapshot.zip>|legacy apply-bookmark <snapshot.zip> <review.json>|legacy apply-note <snapshot.zip> <review.json>|legacy apply-assets <snapshot.zip> <review.json>|legacy reconcile <snapshot.zip>|backup create <directory>|backup create-with-originals <directory>|backup verify <directory>|backup restore <snapshot> <new-state-directory>]")
        }
        return
    }

    val externalOrigin = env["WORDPERCH_PUBLIC_ORIGIN"].orEmpty().trim().removeSuffix("/")
    val localPort = (env["WORDPERCH_LOCAL_PORT"] ?: "8785").toInt()
    val origins = setOf("http://127.0.0.1:$localPort", "http://localhost:$localPort") + listOfNotNull(externalOrigin.ifEmpty { null })
    val config = WebConfig(origins, env["WORDPERCH_BASE_PATH"].orEmpty(), Path(env["WORDPERCH_WEB_DIR"] ?: "dist").toAbsolutePath())
    require(Files.isRegularFile(config.web.resolve("server.html"))) { "Build the web setup page and set WORDPERCH_WEB_DIR." }
    val setup = LibrarySetup(
        store, env["WORDPERCH_KEY_FILE"]?.let(::Path), assets,
        env["WORDPERCH_ALLOW_PRIVATE_HTTP"] == "true", env["WORDPERCH_ALLOW_READER_ADMISSION"] == "true",
        (env["WORDPERCH_CATALOG_PAGE_SIZE"]?.toIntOrNull() ?: 30).coerceIn(1, 100),
        env["WORDPERCH_KAVITA_URL"]?.takeIf(String::isNotBlank),
        env["WORDPERCH_KAVITA_CA_FILE"]?.takeIf(String::isNotBlank)?.let(::Path),
    )
    try {
        setup.load()
    } catch (_: Exception) {
        System.err.println("WordPerch library is unavailable. Check the configured Kavita URL and owner-only key.")
    }
    val port = (env["WORDPERCH_PORT"] ?: "8785").toInt()
    val localProvider = env["WORDPERCH_LOCAL_OLLAMA_MODEL"]?.takeIf(String::isNotBlank)?.let {
        LocalReadingProvider(
            URI(env["WORDPERCH_LOCAL_OLLAMA_ORIGIN"] ?: "http://127.0.0.1:11434"), it,
            requireNotNull(env["WORDPERCH_LOCAL_OLLAMA_DIGEST"]) { "Set the installed Ollama model digest." },
        )
    }
    val codexProvider = env["WORDPERCH_CODEX_CLI_BIN"]?.takeIf(String::isNotBlank)?.let { bin ->
        CodexCliProvider(
            Path(bin).toAbsolutePath().normalize(),
            requireNotNull(env["WORDPERCH_CODEX_MODEL"]?.takeIf(String::isNotBlank)) { "Set WORDPERCH_CODEX_MODEL when enabling the official Codex CLI adapter." },
        )
    }
    val registry = ProviderRegistry(listOfNotNull(localProvider, codexProvider))
    embeddedServer(Netty, host = env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1", port = port) {
        wordperch(store, config, setup, localProvider, registry)
    }.start(wait = true)
}

internal fun Application.wordperch(
    store: Store, config: WebConfig, setup: LibrarySetup? = null, provider: LocalReadingProvider? = null,
    registry: ProviderRegistry = ProviderRegistry(listOfNotNull(provider)),
) {
    if (provider != null && setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            val work = try {
                if (setup.active == null) null else store.transaction { claimStudyJob(it, studyJobTime()) }
            } catch (_: SQLException) {
                null
            }
            if (work != null) {
                val (result, reason) = try {
                    val source = setup.active ?: throw ReaderFailure("reader_unavailable")
                    source.runStudyWork(work, provider) to null
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (failure: ReaderFailure) {
                    null to failure.reason
                } catch (_: KavitaFailure) {
                    null to "library_unavailable"
                } catch (_: SQLException) {
                    null to "storage_unavailable"
                }
                try {
                    store.transaction { completeStudyJob(it, work, result, reason, studyJobTime()) }
                } catch (_: SQLException) {
                    // Expiry fences this attempt if the database remains unavailable.
                }
            }
            delay(1500)
        }
    }
    if (registry.providers.isNotEmpty() && setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                if (setup.active != null) {
                    store.transaction { dispatchDueMetadataSchedules(it, Instant.now().epochSecond) }
                    val job = store.transaction { claimMetadataJob(it, Instant.now().epochSecond) }
                    if (job != null) {
                        setup.active?.runMetadataJobWork(job, registry)
                    }
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                // Storage or upstream outage leaves pending work durable for retry.
            }
            delay(1500)
        }
    }
    install(ContentNegotiation) { json() }
    install(RateLimit) {
        register(pairingLimit) {
            rateLimiter(limit = 180, refillPeriod = 60.seconds)
        }
        register(readerSignInLimit) {
            // The initial install is single-instance and sits behind private ingress.
            // Share a bounded installation bucket and ignore caller-controlled proxy headers.
            rateLimiter(limit = 15, refillPeriod = 60.seconds)
        }
    }
    install(StatusPages) {
        status(HttpStatusCode.TooManyRequests) { call, status ->
            call.error(status, "request_rate_limited")
        }
        exception<KavitaFailure> { call, error ->
            val status = when (error.reason) {
                "upstream_key_rejected" -> HttpStatusCode.Unauthorized
                "upstream_access_denied" -> HttpStatusCode.Forbidden
                else -> HttpStatusCode.ServiceUnavailable
            }
            call.error(status, error.reason)
        }
        exception<ReaderFailure> { call, error ->
            val status = when (error.reason) {
                "reader_admission_closed", "invitation_invalid_or_expired", "owner_required",
                "checkpoint_reader_changed", "kavita_admin_required", "study_prompt_consent_required", "provider_grant_required",
                "study_schedule_grant_required", "remote_provider_consent_required", "curator_grant_required",
                "spoiler_consent_required", "audio_ticket_denied" -> HttpStatusCode.Forbidden
                "invitation_limit", "display_pairing_pending", "operation_reused",
                "enrichment_conflict", "schedule_changed", "metadata_job_not_retryable", "metadata_job_fenced",
                "screen_revision_changed", "clarification_expired" -> HttpStatusCode.Conflict
                "display_pairing_limit", "local_provider_busy" -> HttpStatusCode.TooManyRequests
                "book_not_found", "display_pairing_invalid", "display_not_found", "checkpoint_recovery_missing", "checkpoint_recovery_invalid", "study_job_not_found",
                "shared_session_missing", "study_note_not_found", "study_note_revision_not_found", "provider_reader_not_found", "provider_not_found",
                "enrichment_not_found", "metadata_batch_not_found", "metadata_job_not_found", "metadata_schedule_not_found",
                "assistant_turn_not_found", "audio_ticket_invalid" -> HttpStatusCode.NotFound
                "download_denied" -> HttpStatusCode.Forbidden
                "edition_selection_required", "edition_requires_prepare", "kavita_origin_already_bound",
                "upstream_identity_changed", "source_changed", "source_review_expired",
                "source_review_target_changed", "source_not_configured", "reading_writer_busy", "reading_writer_expired",
                "reading_revision_changed", "reading_batch_conflict", "reading_batch_too_early", "checkpoint_recovery_conflict", "study_prompt_needs_reading", "study_note_needs_result", "display_command_conflict", "display_command_expired",
                "shared_writer_conflict", "shared_writer_busy", "shared_checkpoint_conflict", "study_note_changed" -> HttpStatusCode.Conflict
                "installation_key_required", "invalid_kavita_ca", "reader_unavailable", "local_provider_unavailable", "transcription_unavailable" -> HttpStatusCode.ServiceUnavailable
                "invalid_kavita_origin", "invalid_display_request", "invalid_checkpoint_recovery", "ungrounded_study_prompt", "ungrounded_enrichment", "invalid_shared_command", "invalid_study_note_change",
                "invalid_enrichment_edit", "invalid_enrichment_export", "invalid_enrichment_import", "unsupported_metadata_bundle",
                "invalid_metadata_batch", "invalid_metadata_schedule", "invalid_assistant_turn", "invalid_clarification_choice",
                "invalid_dictation_audio", "empty_dictation_transcript" -> HttpStatusCode.UnprocessableEntity
                "invalid_catalog_cursor", "invalid_anchor", "invalid_epub", "unsupported_epub", "unsupported_epub_encryption",
                "epub_text_limit", "epub_size_limit", "incomplete_epub", "invalid_reading_batch", "invalid_study_schedule" -> HttpStatusCode.UnprocessableEntity
                "display_client_incompatible" -> HttpStatusCode.UpgradeRequired
                else -> HttpStatusCode.Unauthorized
            }
            call.error(status, error.reason)
        }
        exception<SQLException> { call, _ ->
            call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
    }
    routing {
        get("/health/live") { call.respond(Health("ok")) }
        get("/health/ready") {
            if (withContext(Dispatchers.IO) { store.healthy() }) call.respond(Health("ok"))
            else call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
        for (legacy in listOf("/wordperch/reader", "/flowread/reader")) {
            if (legacy != "${config.base}/reader") {
                get(legacy) { call.respondRedirect("${config.base}/reader/") }
                get("$legacy/") { call.respondRedirect("${config.base}/reader/") }
            }
        }
        route(config.base.ifEmpty { "/" }) {
            if (config.base.isNotEmpty()) get("/") { call.respondRedirect("${config.base}/reader/") }
            get {
                call.respondRedirect("${config.base}/reader/")
            }
            post("/api/v2/setup/claim") {
                val origin = call.request.headers[HttpHeaders.Origin]
                if (origin !in config.origins || origin == null) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                if (!call.request.contentType().match(ContentType.Application.Json)) {
                    call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                    return@post
                }
                val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
                if (body.size > 2048) {
                    call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                    return@post
                }
                val request = try {
                    Json.decodeFromString<ClaimRequest>(body.decodeToString(throwOnInvalidSequence = true))
                } catch (_: IllegalArgumentException) {
                    call.error(HttpStatusCode.BadRequest, "invalid_claim_request")
                    return@post
                }
                val name = request.name.trim()
                if (!claimFormat.matches(request.code) || name.length !in 1..80 || name.any { it.isISOControl() }) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_claim_request")
                    return@post
                }
                when (val result = withContext(Dispatchers.IO) { store.claim(request.code, name) }) {
                    is Claim.Success -> {
                        call.response.cookies.append(Cookie(
                            name = cookieName, value = result.session, httpOnly = true, secure = origin.startsWith("https:"),
                            maxAge = Store.SESSION_SECONDS, path = config.base.ifEmpty { "/" },
                            extensions = mapOf("SameSite" to "Strict"),
                        ))
                        call.privateResponse()
                        call.respond(HttpStatusCode.Created, SetupStatus("owner_ready"))
                    }
                    Claim.Invalid -> call.error(HttpStatusCode.Unauthorized, "claim_invalid_or_expired")
                    Claim.Unavailable -> call.error(HttpStatusCode.Conflict, "owner_exists")
                    Claim.RateLimited -> call.error(HttpStatusCode.TooManyRequests, "issue_new_claim_code")
                }
            }
            get("/api/v2/setup/status") {
                val state = withContext(Dispatchers.IO) { if (store.claimed()) "owner_exists" else "claim_required" }
                call.privateResponse()
                call.respond(SetupStatus(state))
            }
            post("/api/v2/admin/library") {
                val origin = call.request.headers[HttpHeaders.Origin]
                if (origin == null || origin !in config.origins) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                val owner = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) }
                if (owner == null) {
                    call.error(HttpStatusCode.Forbidden, "owner_required")
                    return@post
                }
                if (setup == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@post
                }
                if (!call.request.contentType().match(ContentType.Application.Json)) {
                    call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                    return@post
                }
                val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
                if (body.size > 2048) {
                    call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                    return@post
                }
                val request = try {
                    Json.decodeFromString<LibraryConfiguration>(body.decodeToString(throwOnInvalidSequence = true))
                } catch (_: IllegalArgumentException) {
                    call.error(HttpStatusCode.BadRequest, "invalid_library_configuration")
                    return@post
                }
                if (request.origin.length > 768 || !request.authKey.trim().matches(kavitaKeyFormat)) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_library_configuration")
                    return@post
                }
                call.privateResponse()
                call.respond(setup.configure(request.origin, request.authKey.trim()))
            }
            post("/api/v2/admin/library/replacement/preview") {
                val owner = call.sourceOwner(store, config) ?: return@post
                val library = setup ?: throw ReaderFailure("source_not_configured")
                val request = call.sourceRequest<LibraryConfiguration>() ?: return@post
                if (request.origin.length > 768 || !request.authKey.trim().matches(kavitaKeyFormat)) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_library_configuration")
                    return@post
                }
                call.privateResponse()
                call.respond(library.reviewReplacement(owner, request.origin, request.authKey.trim()))
            }
            post("/api/v2/admin/library/replacement/activate") {
                val owner = call.sourceOwner(store, config) ?: return@post
                val library = setup ?: throw ReaderFailure("source_not_configured")
                val request = call.sourceRequest<SourceReplacementInput>() ?: return@post
                if (!uuidFormat.matches(request.reviewId) || !request.authKey.trim().matches(kavitaKeyFormat)) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_source_review")
                    return@post
                }
                call.privateResponse()
                call.respond(library.replace(owner, request.reviewId, request.authKey.trim()))
            }
            post("/api/v2/admin/reader-invitations") {
                if (call.request.headers[HttpHeaders.Origin] !in config.origins) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                val library = setup?.active
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@post
                }
                if (!call.request.contentType().match(ContentType.Application.Json)) {
                    call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                    return@post
                }
                val body = call.request.receiveChannel().readBuffer(1025L).readByteArray()
                if (body.size > 1024) {
                    call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                    return@post
                }
                val name = try {
                    Json.decodeFromString<InviteReaderRequest>(body.decodeToString(throwOnInvalidSequence = true)).upstreamName.trim()
                } catch (_: IllegalArgumentException) {
                    ""
                }
                if (name.length !in 1..80 || name.any { it.isISOControl() }) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_reader_name")
                    return@post
                }
                val invitation = library.invite(call.request.cookies[cookieName], name)
                call.privateResponse()
                call.respond(HttpStatusCode.Created, invitation)
            }
            get("/api/v2/capabilities") {
                call.privateResponse()
                val displayMajor = call.request.queryParameters["displayMajor"]
                if (displayMajor != null && displayMajor != "2") throw ReaderFailure("display_client_incompatible")
                call.respond(Features(2, setup?.active != null, 2))
            }
            rateLimit(pairingLimit) {
                route("/api/v2/pairings") {
                    post {
                        if (!call.trustedMutation(config)) return@post
                        if (setup?.active == null) throw ReaderFailure("reader_unavailable")
                        val input = call.sourceRequest<DisplayRequest>("invalid_display_request") ?: return@post
                        if (input.apiMajor != null && input.apiMajor != 2) throw ReaderFailure("display_client_incompatible")
                        val name = input.name.trim().takeIf { it.length in 1..64 && it.none(Char::isISOControl) }
                            ?: throw ReaderFailure("invalid_display_request")
                        val code = withContext(Dispatchers.IO) {
                            store.transaction { db -> newDisplay(db, name, Instant.now().epochSecond) }
                        }
                        call.privateResponse()
                        call.respond(HttpStatusCode.Created, code)
                    }
                    post("/review") {
                        if (!call.trustedMutation(config)) return@post
                        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                        val code = call.displayCode() ?: return@post
                        val display = library.manageDisplays(call.request.cookies[readerCookie]) { db, _, now ->
                            inspectDisplay(db, code, now)
                        }
                        call.privateResponse()
                        call.respond(display)
                    }
                    post("/{id}/approve") {
                        if (!call.trustedMutation(config)) return@post
                        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                        val code = call.displayCode() ?: return@post
                        val id = call.displayId()
                        library.manageDisplays(call.request.cookies[readerCookie]) { db, user, now ->
                            approveDisplay(db, user, id, code, now)
                        }
                        call.privateResponse()
                        call.respond(HttpStatusCode.NoContent)
                    }
                    post("/{id}/exchange") {
                        if (!call.trustedMutation(config)) return@post
                        val proof = call.sourceRequest<DisplayExchange>("invalid_display_request")?.proof ?: return@post
                        if (!claimFormat.matches(proof)) throw ReaderFailure("invalid_display_request")
                        val id = call.displayId()
                        val credential = withContext(Dispatchers.IO) {
                            store.transaction { db -> redeemDisplay(db, id, proof, Instant.now().epochSecond) }
                        }
                        call.privateResponse()
                        val secure = call.request.headers[HttpHeaders.Origin]?.startsWith("https:") == true
                        call.response.cookies.append(Cookie(displayCookie, credential.token, httpOnly = true, secure = secure,
                            maxAge = DISPLAY_SESSION_SECONDS, path = config.base.ifEmpty { "/" },
                            extensions = mapOf("SameSite" to "Strict")))
                        call.respond(credential.device)
                    }
                }
            }
            get("/api/v2/display") {
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val display = withContext(Dispatchers.IO) {
                    store.dataSource.connection.use { db -> displaySelf(db, token, Instant.now().epochSecond) }
                }
                call.privateResponse()
                call.respond(display)
            }
            get("/api/v2/display/reading") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val reading = library.readDisplay(token)
                call.privateResponse()
                if (reading == null) call.respond(HttpStatusCode.NoContent) else call.respond(reading)
            }
            get("/api/v2/display/home") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val query = call.request.queryParameters["query"].orEmpty()
                call.privateResponse()
                call.respond(library.displayHome(token, query))
            }
            get("/api/v2/display/covers/{id}") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
                val cover = library.displayCover(token, id)
                call.privateResponse()
                call.respondBytes(cover.bytes, ContentType.parse(cover.type))
            }
            get("/api/v2/display/books/{id}/detail") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
                call.privateResponse()
                call.respond(library.displayBookDetail(token, id))
            }
            post("/api/v2/display/books/{id}/open") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
                call.privateResponse()
                call.respond(library.openDisplayBook(token, id))
            }
            get("/api/v2/display/editions/{edition}/section") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val edition = call.parameters["edition"] ?: throw ReaderFailure("book_not_found")
                val href = call.request.queryParameters["href"]?.takeIf { it.isNotBlank() }
                    ?: throw ReaderFailure("invalid_display_request")
                call.privateResponse()
                call.respond(library.displaySection(token, edition, href))
            }
            put("/api/v2/display/editions/{edition}/progress") {
                if (!call.trustedMutation(config)) return@put
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                    ?: throw ReaderFailure("sign_in_required")
                val edition = call.parameters["edition"] ?: throw ReaderFailure("book_not_found")
                val input = call.sourceRequest<DisplayProgressSave>("invalid_display_request") ?: return@put
                library.saveDisplayProgress(token, edition, input)
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            route("/api/v2/display/session") { sharedPlaybackRoutes(config, false) { setup?.active } }
            delete("/api/v2/display") {
                if (!call.trustedMutation(config)) return@delete
                val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
                if (token != null) withContext(Dispatchers.IO) {
                    store.transaction { db -> signOutDisplay(db, token) }
                }
                val secure = call.request.headers[HttpHeaders.Origin]?.startsWith("https:") == true
                call.response.cookies.append(Cookie(displayCookie, "", httpOnly = true, secure = secure,
                    maxAge = 0, path = config.base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            get("/api/v2/devices") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val devices = library.manageDisplays(call.request.cookies[readerCookie], ::displays)
                call.privateResponse()
                call.respond(devices)
            }
            delete("/api/v2/devices/{id}") {
                if (!call.trustedMutation(config)) return@delete
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val id = call.displayId()
                library.manageDisplays(call.request.cookies[readerCookie]) { db, user, _ -> revokeDisplay(db, user, id) }
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            get("/api/v2/reader/local-provider") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                call.privateResponse()
                call.respond(library.localProviderStatus(call.request.cookies[readerCookie], provider))
            }
            get("/api/v2/providers") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                call.privateResponse()
                call.respond(library.providerDescriptors(call.request.cookies[readerCookie], registry))
            }
            get("/api/v2/notes/search") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val query = call.request.queryParameters["q"].orEmpty().trim()
                if (query.length > 200) throw ReaderFailure("invalid_assistant_turn")
                call.privateResponse()
                call.respond(library.searchNotesForReader(call.request.cookies[readerCookie], query))
            }
            post("/api/v2/assistant/turns") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<AssistantTurnRequest>("invalid_assistant_turn", 16_384) ?: return@post
                call.privateResponse()
                call.respond(library.runAssistantTurnForReader(call.request.cookies[readerCookie], input))
            }
            route("/api/v2/displays/{id}/presentation") {
                post {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val id = call.displayId()
                    val input = call.sourceRequest<PresentOnDisplayRequest>("invalid_display_request", 16_384) ?: return@post
                    call.privateResponse()
                    call.respond(library.presentOnDisplayForReader(call.request.cookies[readerCookie], input.copy(displayId = id)))
                }
                post("/save-draft") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val id = call.displayId()
                    val input = call.sourceRequest<SaveDisplayDraftRequest>("invalid_display_request") ?: return@post
                    if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_display_request")
                    call.privateResponse()
                    call.respond(library.saveDisplayDraftForReader(call.request.cookies[readerCookie], id, input))
                }
                post("/undo") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val id = call.displayId()
                    val input = call.sourceRequest<UndoDisplayNoteRequest>("invalid_display_request") ?: return@post
                    if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_display_request")
                    call.privateResponse()
                    call.respond(library.undoDisplayNoteForReader(call.request.cookies[readerCookie], id, input))
                }
                delete {
                    if (!call.trustedMutation(config)) return@delete
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    library.dismissDisplayForReader(call.request.cookies[readerCookie], call.displayId())
                    call.privateResponse()
                    call.respond(HttpStatusCode.NoContent)
                }
            }
            route("/api/v2/admin/local-provider/grants") {
                get {
                    val owner = call.request.cookies[cookieName]
                    if (withContext(Dispatchers.IO) { store.ownerForSession(owner) } == null) throw ReaderFailure("owner_required")
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    call.privateResponse()
                    call.respond(provider?.let { library.manageProviderGrants(owner, it) }.orEmpty())
                }
                put("/{id}") {
                    val owner = call.sourceOwner(store, config) ?: return@put
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val local = provider ?: throw ReaderFailure("local_provider_unavailable")
                    val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
                    val input = call.sourceRequest<LocalProviderGrantUpdate>("invalid_reading_batch") ?: return@put
                    call.privateResponse()
                    call.respond(library.manageProviderGrants(owner, local, id to input).single())
                }
            }
            post("/api/v2/editions/{edition}/study-prompt") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<StudyPromptRequest>("invalid_reading_batch") ?: return@post
                if (!input.consent) throw ReaderFailure("study_prompt_consent_required")
                if (input.href.length !in 1..1024) throw ReaderFailure("invalid_anchor")
                val local = provider ?: throw ReaderFailure("local_provider_unavailable")
                val result = library.createStudyPrompt(call.request.cookies[readerCookie],
                    requireNotNull(call.parameters["edition"]), input.href, local)
                call.privateResponse()
                call.respond(result)
            }
            route("/api/v2/editions/{edition}/study-notes") {
                get {
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val notes = library.listStudyNotes(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]))
                    call.privateResponse()
                    call.respond(notes)
                }
                post {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val input = call.sourceRequest<StudyNoteInput>("invalid_reading_batch") ?: return@post
                    if (!uuidFormat.matches(input.jobId)) throw ReaderFailure("invalid_reading_batch")
                    val note = library.saveStudyNote(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input.jobId)
                    call.privateResponse()
                    call.respond(note)
                }
                route("/{note}") {
                    get("/history") {
                        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                        val history = library.studyNoteHistory(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId())
                        call.privateResponse()
                        call.respond(history)
                    }
                    post("/revisions") {
                        if (!call.trustedMutation(config)) return@post
                        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                        val input = call.sourceRequest<StudyNoteChange>("invalid_study_note_change", 12_000) ?: return@post
                        if (!uuidFormat.matches(input.operationId) || input.revision < 1 || (input.reflection == null) == (input.restoreRevision == null) ||
                            (input.reflection != null && (input.reflection.length > 1800 || '\u0000' in input.reflection)))
                            throw ReaderFailure("invalid_study_note_change")
                        val note = library.changeStudyNote(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId(), input)
                        call.privateResponse()
                        call.respond(note)
                    }
                    get("/markdown") {
                        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                        val note = library.readStudyNote(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), call.studyNoteId())
                        call.privateResponse()
                        call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=wordperch-${note.id}.md")
                        call.respondBytes(studyNoteMarkdown(note).encodeToByteArray(), ContentType.parse("text/markdown; charset=utf-8"))
                    }
                }
            }
            route("/api/v2/editions/{edition}/study-jobs") {
                get {
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
                        ?: throw ReaderFailure("invalid_anchor")
                    val result = library.latestStudyJob(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), href)
                    call.privateResponse()
                    if (result == null) call.respond(HttpStatusCode.NoContent) else call.respond(result)
                }
                post {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val local = provider ?: throw ReaderFailure("local_provider_unavailable")
                    val input = call.sourceRequest<QueueStudyPrompt>("invalid_reading_batch") ?: return@post
                    if (!input.consent) throw ReaderFailure("study_prompt_consent_required")
                    if (input.href.length !in 1..1024 || !uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_anchor")
                    val result = library.enqueueStudy(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input, local)
                    call.privateResponse()
                    call.respond(HttpStatusCode.Accepted, result)
                }
                get("/{id}") {
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("study_job_not_found")
                    val result = library.studyJobState(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), id, false)
                    call.privateResponse()
                    call.respond(result)
                }
                delete("/{id}") {
                    if (!call.trustedMutation(config)) return@delete
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("study_job_not_found")
                    val result = library.studyJobState(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), id, true)
                    call.privateResponse()
                    call.respond(result)
                }
            }
            get("/api/v2/reader/capabilities") {
                val library = setup?.active
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val result = library.readerCapabilities(call.request.cookies[readerCookie])
                call.privateResponse()
                call.respond(result)
            }
            rateLimit(readerSignInLimit) {
                post("/api/v2/auth/kavita") {
                    val library = setup?.active
                    val origin = call.request.headers[HttpHeaders.Origin]
                    if (origin == null || origin !in config.origins) {
                        call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                        return@post
                    }
                    if (library == null || !withContext(Dispatchers.IO) { store.claimed() }) {
                        call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                        return@post
                    }
                    if (!call.request.contentType().match(ContentType.Application.Json)) {
                        call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                        return@post
                    }
                    val body = call.request.receiveChannel().readBuffer(513L).readByteArray()
                    if (body.size > 512) {
                        call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                        return@post
                    }
                    val request = try {
                        Json.decodeFromString<SignInRequest>(body.decodeToString(throwOnInvalidSequence = true))
                    } catch (_: IllegalArgumentException) {
                        null
                    }
                    val key = request?.key?.trim().orEmpty()
                    if (!key.matches(kavitaKeyFormat)) {
                        call.error(HttpStatusCode.UnprocessableEntity, "invalid_key_format")
                        return@post
                    }
                    val invitation = request?.invitation?.trim()?.takeIf(String::isNotEmpty)
                    if (invitation != null && !claimFormat.matches(invitation)) {
                        call.error(HttpStatusCode.UnprocessableEntity, "invalid_invitation_format")
                        return@post
                    }
                    val token = library.signIn(key, invitation)
                    call.response.cookies.append(Cookie(readerCookie, token, httpOnly = true, secure = origin.startsWith("https:"),
                        maxAge = Store.SESSION_SECONDS, path = config.base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
                    call.privateResponse()
                    call.respond(library.profile(token))
                }
            }
            post("/api/v2/auth/logout") {
                val library = setup?.active
                val origin = call.request.headers[HttpHeaders.Origin]
                if (origin == null || origin !in config.origins) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                library?.signOut(call.request.cookies[readerCookie])
                call.response.cookies.append(Cookie(readerCookie, "", httpOnly = true, secure = origin.startsWith("https:"),
                    maxAge = 0, expires = io.ktor.util.date.GMTDate(0), path = config.base.ifEmpty { "/" },
                    extensions = mapOf("SameSite" to "Strict")))
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            get("/api/v2/books") {
                val library = setup?.active
                val query = call.request.queryParameters["query"].orEmpty().trim()
                val cursor = call.request.queryParameters["cursor"]
                if (query.length > 100 || (cursor?.length ?: 0) > 200) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_catalog_query")
                    return@get
                }
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                call.privateResponse()
                call.respond(library.shelf(call.request.cookies[readerCookie], query, cursor))
            }
            get("/api/v2/books/{id}") {
                val library = setup?.active
                val source = library
                if (source == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val id = call.parameters["id"] ?: error("Book route missing its ID.")
                call.privateResponse()
                call.respond(source.detail(call.request.cookies[readerCookie], id))
            }
            post("/api/v2/books/{id}/prepare") {
                val library = setup?.active
                val origin = call.request.headers[HttpHeaders.Origin]
                val source = library
                if (origin == null || origin !in config.origins) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                if (source == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@post
                }
                val id = call.parameters["id"] ?: error("Prepare route missing its ID.")
                call.privateResponse()
                call.respond(source.prepare(call.request.cookies[readerCookie], id))
            }
            get("/api/v2/books/{id}/cover") {
                val library = setup?.active
                val source = library
                if (source == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val id = call.parameters["id"] ?: error("Cover route missing its ID.")
                val cover = source.cover(call.request.cookies[readerCookie], id)
                call.privateResponse()
                call.respondBytes(cover.bytes, ContentType.parse(cover.type))
            }
            get("/api/v2/editions/{edition}/publication") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val edition = requireNotNull(call.parameters["edition"])
                val data = library.editionMetadata(call.request.cookies[readerCookie], edition)
                call.privateResponse()
                if (data == null) call.respond(HttpStatusCode.NoContent) else call.respond(data)
            }
            get("/api/v2/editions/{edition}/publication/export") {
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val edition = requireNotNull(call.parameters["edition"])
                val data = library.exportPublicationMetadata(call.request.cookies[readerCookie], edition)
                call.privateResponse()
                if (data == null) call.respond(HttpStatusCode.NoContent)
                else {
                    call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=wordperch-publication.json")
                    call.respond(data)
                }
            }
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
            route("/api/v2/metadata") {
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
            get("/api/v2/editions/{edition}/manifest") {
                val library = setup?.active
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val edition = requireNotNull(call.parameters["edition"])
                call.privateResponse()
                call.respond(library.manifest(call.request.cookies[readerCookie], edition))
            }
            get("/api/v2/editions/{edition}/blocks/{id}") {
                val library = setup?.active
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val edition = requireNotNull(call.parameters["edition"])
                val id = requireNotNull(call.parameters["id"])
                call.privateResponse()
                call.respond(library.block(call.request.cookies[readerCookie], edition, id))
            }
            route("/api/v2/editions/{edition}/content") {
                install(PartialContent) { maxRangeCount = 1 }
                get {
                    val library = setup?.active
                    if (library == null) {
                        call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                        return@get
                    }
                    val edition = requireNotNull(call.parameters["edition"])
                    val original = library.original(call.request.cookies[readerCookie], edition)
                    call.privateResponse()
                    call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=book.epub")
                    call.response.header(HttpHeaders.ETag, "\"${original.sha256}\"")
                    call.respond(LocalPathContent(original.path, ContentType.parse("application/epub+zip")))
                }
            }
            post("/api/v2/editions/{edition}/display") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<DisplayReadingInput>("invalid_display_request") ?: return@post
                if (!uuidFormat.matches(input.deviceId) || input.href.length !in 1..1024)
                    throw ReaderFailure("invalid_display_request")
                val update = library.sendDisplayReading(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input)
                call.privateResponse()
                call.respond(update)
            }
            route("/api/v2/editions/{edition}/shared-reading") {
                sharedPlaybackRoutes(config, true) { setup?.active }
                post {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val input = call.sourceRequest<SharedStart>("invalid_shared_command") ?: return@post
                    if (!uuidFormat.matches(input.deviceId) || input.href.length !in 1..1024 || input.wpm !in 60..2400)
                        throw ReaderFailure("invalid_shared_command")
                    val state = library.startSharedPlayback(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), input)
                    call.privateResponse()
                    call.respond(state)
                }
                delete {
                    if (!call.trustedMutation(config)) return@delete
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    library.stopSharedPlayback(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]))
                    call.privateResponse()
                    call.respond(HttpStatusCode.NoContent)
                }
            }
            put("/api/v2/editions/{edition}/display") {
                if (!call.trustedMutation(config)) return@put
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val command = call.sourceRequest<DisplayCommand>("invalid_display_request") ?: return@put
                if (!uuidFormat.matches(command.deviceId) || !uuidFormat.matches(command.epoch) ||
                    !uuidFormat.matches(command.operationId) || command.href.length !in 1..1024 || command.revision < 1)
                    throw ReaderFailure("invalid_display_request")
                val update = library.updateDisplayReading(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), command)
                call.privateResponse()
                call.respond(update)
            }
            route("/api/v2/editions/{edition}/checkpoint-recovery") {
                post("/export") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    call.privateResponse()
                    call.respond(library.exportRecovery(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"])))
                }
                post("/preview") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val code = call.checkpointRecoveryCode() ?: return@post
                    call.privateResponse()
                    call.respond(library.previewRecovery(call.request.cookies[readerCookie],
                        requireNotNull(call.parameters["edition"]), code))
                }
                post("/restore") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val code = call.checkpointRecoveryCode() ?: return@post
                    call.privateResponse()
                    call.respond(library.restoreRecovery(call.request.cookies[readerCookie],
                        requireNotNull(call.parameters["edition"]), code))
                }
            }
            route("/api/v2/editions/{edition}/read-ranges") {
                get {
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
                        ?: throw ReaderFailure("invalid_anchor")
                    call.privateResponse()
                    call.respond(library.getReadingEvidence(call.request.cookies[readerCookie],
                        requireNotNull(call.parameters["edition"]), href))
                }
                post {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val batch = call.sourceRequest<ReadingBatch>("invalid_reading_batch") ?: return@post
                    if (!uuidFormat.matches(batch.epoch) || !uuidFormat.matches(batch.operationId) || batch.sequence <= 0)
                        throw ReaderFailure("invalid_reading_batch")
                    call.privateResponse()
                    call.respond(library.acknowledgeReading(call.request.cookies[readerCookie],
                        requireNotNull(call.parameters["edition"]), batch))
                }
                post("/writer") {
                    if (!call.trustedMutation(config)) return@post
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val input = call.sourceRequest<ReadingWriterInput>("invalid_reading_batch") ?: return@post
                    if (input.href.length !in 1..1024 || input.baseRevision < 0) throw ReaderFailure("invalid_reading_batch")
                    call.privateResponse()
                    call.respond(library.startReading(call.request.cookies[readerCookie],
                        requireNotNull(call.parameters["edition"]), input))
                }
                delete("/writer/{epoch}") {
                    if (!call.trustedMutation(config)) return@delete
                    val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                    val epoch = requireNotNull(call.parameters["epoch"])
                    if (!uuidFormat.matches(epoch)) throw ReaderFailure("invalid_reading_batch")
                    call.privateResponse()
                    library.stopReading(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), epoch)
                    call.respond(HttpStatusCode.NoContent)
                }
            }
            get("/api/v2/editions/{edition}/progress") {
                val library = setup?.active
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@get
                }
                val edition = requireNotNull(call.parameters["edition"])
                val checkpoint = library.readCheckpoint(call.request.cookies[readerCookie], edition)
                call.privateResponse()
                if (checkpoint == null) call.respond(HttpStatusCode.NoContent)
                else {
                    call.response.header(HttpHeaders.ETag, etag(checkpoint.revision))
                    call.respond(checkpoint)
                }
            }
            put("/api/v2/editions/{edition}/progress") {
                val library = setup?.active
                val origin = call.request.headers[HttpHeaders.Origin]
                if (origin == null || origin !in config.origins) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@put
                }
                if (library == null) {
                    call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                    return@put
                }
                val operation = call.request.headers["Idempotency-Key"]
                val principal = call.request.headers["WordPerch-Reader"]
                val match = call.request.headers[HttpHeaders.IfMatch]
                val none = call.request.headers[HttpHeaders.IfNoneMatch]
                val expected = when {
                    match == null && none == "*" -> 0
                    match != null && none == null && match.matches(Regex("\"[1-9][0-9]{0,9}\"")) ->
                        match.drop(1).dropLast(1).toIntOrNull()
                    else -> null
                }
                if (expected == null || operation == null || !operation.matches(Regex("[A-Za-z0-9_-]{16,100}")) ||
                    principal == null || !principal.matches(Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}"))) {
                    call.error(HttpStatusCode.PreconditionRequired, "checkpoint_preconditions")
                    return@put
                }
                if (!call.request.contentType().match(ContentType.Application.Json)) {
                    call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                    return@put
                }
                val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
                if (body.size > 2048) {
                    call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                    return@put
                }
                val request = try {
                    Json.decodeFromString<CheckpointRequest>(body.decodeToString(throwOnInvalidSequence = true))
                } catch (_: IllegalArgumentException) {
                    call.error(HttpStatusCode.BadRequest, "invalid_checkpoint")
                    return@put
                }
                val edition = requireNotNull(call.parameters["edition"])
                val result = library.writeCheckpoint(call.request.cookies[readerCookie], edition, principal, operation, expected, request)
                call.privateResponse()
                when (result) {
                    is CheckpointWrite.Saved -> {
                        call.response.header(HttpHeaders.ETag, etag(result.checkpoint.revision))
                        call.respond(result.checkpoint)
                    }
                    is CheckpointWrite.Stale -> {
                        result.current?.let { call.response.header(HttpHeaders.ETag, etag(it.revision)) }
                        call.respond(HttpStatusCode.PreconditionFailed, StaleCheckpoint("checkpoint_changed", result.current))
                    }
                    CheckpointWrite.Conflict -> call.error(HttpStatusCode.Conflict, "operation_reused")
                }
            }
            get("/api/v2/me") {
                val library = setup?.active
                val reader = call.request.cookies[readerCookie]
                if (reader != null && library != null) {
                    call.privateResponse()
                    call.respond(library.profile(reader))
                    return@get
                }
                val name = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) }
                if (name == null) call.error(HttpStatusCode.Unauthorized, "sign_in_required")
                else {
                    call.privateResponse()
                    call.respond(Owner(name, "instance_administrator"))
                }
            }
            get("/reader") {
                call.respondRedirect("${config.base}/reader/")
            }
            staticFiles("/reader/", config.web.toFile(), index = "server.html")
        }
    }
}

private fun ApplicationCall.privateResponse() {
    response.header(HttpHeaders.CacheControl, "no-store")
    response.header("X-Content-Type-Options", "nosniff")
}

private suspend fun ApplicationCall.error(status: HttpStatusCode, code: String) {
    privateResponse()
    respond(status, Failure(code))
}

private suspend fun ApplicationCall.sourceOwner(store: Store, config: WebConfig): String? {
    if (request.headers[HttpHeaders.Origin] !in config.origins) {
        error(HttpStatusCode.Forbidden, "untrusted_origin")
        return null
    }
    val token = request.cookies[cookieName]
    if (token == null || withContext(Dispatchers.IO) { store.ownerForSession(token) } == null) {
        error(HttpStatusCode.Forbidden, "owner_required")
        return null
    }
    return token
}

private suspend fun ApplicationCall.checkpointRecoveryCode(): String? {
    val code = sourceRequest<CheckpointRecoveryInput>("invalid_checkpoint_recovery")?.code ?: return null
    return code.takeIf(claimFormat::matches) ?: throw ReaderFailure("invalid_checkpoint_recovery")
}

private fun ApplicationCall.displayId(): String = parameters["id"]?.takeIf(uuidFormat::matches)
    ?: throw ReaderFailure("invalid_display_request")

private fun ApplicationCall.studyNoteId(): String = parameters["note"]?.takeIf(uuidFormat::matches)
    ?: throw ReaderFailure("study_note_not_found")

private suspend fun ApplicationCall.displayCode(): String? {
    val code = sourceRequest<DisplayApproval>("invalid_display_request")?.code ?: return null
    return code.takeIf(displayCodeFormat::matches) ?: throw ReaderFailure("invalid_display_request")
}

private suspend fun ApplicationCall.trustedMutation(config: WebConfig): Boolean {
    if (request.headers[HttpHeaders.Origin] in config.origins) return true
    error(HttpStatusCode.Forbidden, "untrusted_origin")
    return false
}

private fun Route.sharedPlaybackRoutes(config: WebConfig, web: Boolean, active: () -> Library?) {
    val cookie = if (web) readerCookie else displayCookie
    get {
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val session = library.sharedPlayback(call.request.cookies[cookie], call.parameters["edition"])
        call.privateResponse()
        if (session == null) call.respond(HttpStatusCode.NoContent) else call.respond(session)
    }
    get("/text") {
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
            ?: throw ReaderFailure("invalid_shared_command")
        val result = library.sharedPlaybackText(call.request.cookies[cookie], call.parameters["edition"], href)
        call.privateResponse()
        call.respond(result)
    }
    post("/commands") {
        if (!call.trustedMutation(config)) return@post
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val command = call.sourceRequest<SharedCommand>("invalid_shared_command") ?: return@post
        val positioned = command.action in setOf("heartbeat", "pause", "offer", "finish", "speed", "cancel_offer")
        if (!uuidFormat.matches(command.epoch) || !uuidFormat.matches(command.operationId) || command.revision < 1 ||
            (command.action !in setOf("play", "accept", "reclaim", "next") && !positioned) ||
            (command.offset != null && !positioned) ||
            (command.observedEnd != null && (!positioned || command.action == "cancel_offer" || command.observedEnd <= 0)) ||
            ((command.action == "speed") != (command.wpm != null)) || (command.wpm != null && command.wpm !in 60..2400))
            throw ReaderFailure("invalid_shared_command")
        val response = library.sharedPlaybackCommand(call.request.cookies[cookie], call.parameters["edition"], command)
        call.privateResponse()
        call.respond(response)
    }
}

private suspend inline fun <reified T> ApplicationCall.sourceRequest(errorCode: String = "invalid_library_configuration", maximum: Long = 2048): T? {
    if (!request.contentType().match(ContentType.Application.Json)) {
        error(HttpStatusCode.UnsupportedMediaType, "expected_json")
        return null
    }
    val body = request.receiveChannel().readBuffer(maximum + 1).readByteArray()
    if (body.size > maximum) {
        error(HttpStatusCode.PayloadTooLarge, "request_too_large")
        return null
    }
    return try {
        Json.decodeFromString<T>(body.decodeToString(throwOnInvalidSequence = true))
    } catch (_: IllegalArgumentException) {
        error(HttpStatusCode.BadRequest, errorCode)
        null
    }
}

@Serializable private data class ClaimRequest(val code: String, val name: String)
@Serializable private data class Health(val status: String)
@Serializable private data class SetupStatus(val state: String)
@Serializable private data class Owner(val name: String, val role: String)
@Serializable private data class Failure(val code: String)

@Serializable private data class SignInRequest(val key: String, val invitation: String? = null)
@Serializable private data class InviteReaderRequest(val upstreamName: String)
@Serializable private data class Features(val apiMajor: Int, val libraryConfigured: Boolean, val displayMajor: Int)

private fun etag(revision: Int): String = "\"$revision\""
@Serializable private data class StaleCheckpoint(val code: String, val current: Checkpoint?)
