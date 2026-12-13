package wordperch.server

import wordperch.server.intelligence.*

import wordperch.server.push.PushOptions
import wordperch.server.push.PushSender
import wordperch.server.library.accountRoutes
import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.plugins.*
import wordperch.plugin.host.PluginHost
import wordperch.server.admin.adminRoutes
import wordperch.server.reading.*
import wordperch.server.study.*

import io.ktor.http.CacheControl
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
import io.ktor.server.http.content.CompressedFileType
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


/** The shared Compose application from apps/web-kmp is served at /reader/. */
internal data class WebConfig(val origins: Set<String>, val base: String, val web: Path, val voiceTrial: Boolean = false) {
    init {
        require(origins.isNotEmpty())
        if (voiceTrial) require(base.isEmpty() && origins.all { URI(it).host in setOf("localhost", "127.0.0.1") })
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

    /** Reject a legacy web root before the server starts accepting reader sessions. */
    fun requireWasmClient() {
        fun present(name: String) = Files.isRegularFile(web.resolve(name)) && Files.size(web.resolve(name)) > 0L
        val page = if (present("index.html")) Files.readString(web.resolve("index.html")) else ""
        require(listOf("wordperch.js", "sw.js").all { it in page && present(it) } &&
            Files.newDirectoryStream(web, "*.wasm").use { modules ->
                val files = modules.toList()
                files.isNotEmpty() && files.all { module ->
                    Files.isRegularFile(module) && Files.newInputStream(module).use {
                        it.readNBytes(8).contentEquals(byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0))
                    }
                }
            }) {
            "Build :apps:web-kmp:verifyWebDistribution and set WORDPERCH_WEB_DIR to apps/web-kmp/build/dist/wasmJs/productionExecutable."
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
    // The iPhone and iPad relay: its own small service with the owner's Apple push key, run beside WordPerch.
    if (args.toList() == listOf("relay")) {
        wordperch.server.push.runRelay(env)
        return
    }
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
            else -> error("Usage: wordperch [relay|admin claim|admin recover|admin init-key|legacy inventory <snapshot.zip>|legacy dry-run <snapshot.zip>|legacy apply-bookmark <snapshot.zip> <review.json>|legacy apply-note <snapshot.zip> <review.json>|legacy apply-assets <snapshot.zip> <review.json>|legacy reconcile <snapshot.zip>|backup create <directory>|backup create-with-originals <directory>|backup verify <directory>|backup restore <snapshot> <new-state-directory>]")
        }
        return
    }

    val externalOrigin = env["WORDPERCH_PUBLIC_ORIGIN"].orEmpty().trim().removeSuffix("/")
    val localPort = (env["WORDPERCH_LOCAL_PORT"] ?: "8785").toInt()
    val origins = setOf("http://127.0.0.1:$localPort", "http://localhost:$localPort") + listOfNotNull(externalOrigin.ifEmpty { null })
    val config = WebConfig(
        origins, env["WORDPERCH_BASE_PATH"].orEmpty(), Path(env["WORDPERCH_WEB_DIR"] ?: "web").toAbsolutePath(),
        voiceTrial = env["WORDPERCH_VOICE_TRIAL"] == "1" && externalOrigin.isBlank() &&
            env["WORDPERCH_BIND_ADDRESS"] == "127.0.0.1" && env["WORDPERCH_BASE_PATH"].isNullOrEmpty() &&
            localPort == (env["WORDPERCH_PORT"] ?: "8785").toInt(),
    )
    config.requireWasmClient()
    val setup = LibrarySetup(
        store, env["WORDPERCH_KEY_FILE"]?.let(::Path), assets,
        env["WORDPERCH_ALLOW_PRIVATE_HTTP"] == "true", env["WORDPERCH_ALLOW_READER_ADMISSION"] == "true",
        (env["WORDPERCH_CATALOG_PAGE_SIZE"]?.toIntOrNull() ?: 30).coerceIn(1, 100),
        env["WORDPERCH_KAVITA_URL"]?.takeIf(String::isNotBlank),
        env["WORDPERCH_KAVITA_CA_FILE"]?.takeIf(String::isNotBlank)?.let(::Path),
        comparisons = env["WORDPERCH_MODEL_COMPARISON"] == "true",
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
    // A server process must never borrow the host's CLI login for other readers.
    if (!env["WORDPERCH_CODEX_CLI_BIN"].isNullOrBlank())
        System.err.println("Shared Codex CLI access is disabled. Remove WORDPERCH_CODEX_CLI_BIN.")
    val extraPins = env["WORDPERCH_LOCAL_OLLAMA_PINS"]?.takeIf(String::isNotBlank)?.let {
        Json.decodeFromString<Map<String, String>>(it)
    }.orEmpty()
    require(extraPins.isEmpty() || (localProvider != null && extraPins.size <= 7 && localProvider.model !in extraPins)) {
        "Additional local models need a primary model and up to seven distinct model pins."
    }
    val localModels = listOfNotNull(localProvider) + extraPins.map { (name, pin) ->
        LocalReadingProvider(URI(env["WORDPERCH_LOCAL_OLLAMA_ORIGIN"] ?: "http://127.0.0.1:11434"), name, pin, primary = false)
    }
    val plugins = PluginHost(
        Path(env["WORDPERCH_PLUGINS_DIR"] ?: state.resolve("plugins").toString()).toAbsolutePath().normalize(),
        SqlitePluginStateStore(store),
        log = { System.err.println(it) },
    )
    plugins.reconcile()
    plugins.watch()
    val pluginProviders = PluginProviderSource(plugins)
    val registry = ProviderRegistry(localModels, pluginProviders::providers)
    // Push: devices are told about Inbox news while WordPerch is closed. The relay, for iPhone and iPad, is the owner's
    // own opt-in service holding their Apple push key; without it those devices check in the background instead.
    val push = PushOptions(
        relay = env["WORDPERCH_PUSH_RELAY"]?.takeIf(String::isNotBlank)?.let { URI(it.trim().removeSuffix("/") + "/") }
            ?.also { require(it.scheme == "https" || it.host in setOf("127.0.0.1", "localhost")) { "WORDPERCH_PUSH_RELAY must be https." } },
        allowPrivate = env["WORDPERCH_PUSH_ALLOW_PRIVATE"] == "true",
        relaySecret = env["WORDPERCH_PUSH_RELAY_SECRET"]?.takeIf(String::isNotBlank),
        subject = env["WORDPERCH_PUSH_CONTACT"]?.takeIf(String::isNotBlank)
            ?: externalOrigin.takeIf { it.startsWith("https://") } ?: "mailto:wordperch@localhost",
    )
    require(push.relay == null || push.relaySecret != null) { "Set WORDPERCH_PUSH_RELAY_SECRET, the secret the relay was started with." }
    try {
        embeddedServer(Netty, host = env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1", port = port) {
            wordperch(store, config, setup, localProvider, registry, plugins, push,
                demo = if (env["WORDPERCH_CONNECTOR_DEMO"] == "1") RuntimeBroker(
                    noteTrials = env["WORDPERCH_NOTES_TRIAL"] == "1" && externalOrigin.isBlank() &&
                        (env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1") == "127.0.0.1" &&
                        config.base.isEmpty() && localPort == port,
                    highlightPractice = env["WORDPERCH_HIGHLIGHT_PRACTICE"] == "1" && externalOrigin.isBlank() &&
                        (env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1") == "127.0.0.1" &&
                        config.base.isEmpty() && localPort == port,
                    planTrials = env["WORDPERCH_PLAN_TRIAL"] == "1" && externalOrigin.isBlank() &&
                        (env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1") == "127.0.0.1" &&
                        config.base.isEmpty() && localPort == port
                ) else null)
        }.start(wait = true)
    } finally {
        setup.active?.close()
    }
}

internal fun Application.wordperch(
    store: Store, config: WebConfig, setup: LibrarySetup? = null, provider: LocalReadingProvider? = null,
    registry: ProviderRegistry = ProviderRegistry(listOfNotNull(provider)),
    plugins: PluginHost? = null,
    push: PushOptions = PushOptions(null, false, "mailto:wordperch@localhost"),
    demo: RuntimeBroker? = null,
) {
    val pushSender = PushSender(push.subject, push.relay, push.allowPrivate, push.relaySecret)
    // Sweep abandoned work even when its adapter was removed during a restart.
    if (setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                store.transaction { db ->
                    val now = Instant.now().epochSecond
                    expireStudyJobs(db, now)
                    expireMetadataJobs(db, now)
                    Intelligence.expireReceipts(db, now)
                }
            } catch (_: SQLException) {
                // The next sweep can recover a temporarily unavailable store.
            }
            delay(60_000)
        }
    }
    // Inbox news goes to devices that asked, once a minute; a failed round is tried again on the next.
    if (setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                setup.active?.pushRound(pushSender)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: Exception) {
                System.err.println("Push delivery round failed: ${e.javaClass.simpleName}")
            }
            delay(60_000)
        }
    }
    if (provider != null && setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            val work = try {
                if (setup.active == null) null else store.transaction { claimStudyJob(it, studyJobTime()) }
            } catch (_: SQLException) {
                null
            }
            if (work != null) {
                val reason = try {
                    val source = setup.active ?: throw ReaderFailure("reader_unavailable")
                    source.runStudyWork(work, provider)
                    null
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (failure: ReaderFailure) {
                    failure.reason
                } catch (_: KavitaFailure) {
                    "library_unavailable"
                } catch (_: SQLException) {
                    "storage_unavailable"
                }
                if (reason != null) try {
                    store.transaction { completeStudyJob(it, work, null, reason, studyJobTime()) }
                } catch (_: SQLException) {
                    // Expiry fences this attempt if the database remains unavailable.
                }
            }
            delay(1500)
        }
    }
    // Providers can arrive later from plugins, so the metadata worker always runs and checks each pass.
    if (setup != null) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                if (setup.active != null && registry.providers.isNotEmpty()) {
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
    val ctx = ServerContext(store, config, setup, provider, registry, plugins, push, pushSender, demo)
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
                "upstream_key_rejected", "upstream_credentials_rejected" -> HttpStatusCode.Unauthorized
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
                "invitation_limit", "display_pairing_pending", "operation_reused", "card_review_changed",
                "intelligence_conflict", "enrichment_conflict", "schedule_changed", "metadata_job_not_retryable", "metadata_job_fenced",
                "screen_revision_changed", "clarification_expired" -> HttpStatusCode.Conflict
                "display_pairing_limit", "local_provider_busy", "too_many_bookmarks", "too_many_push_devices" -> HttpStatusCode.TooManyRequests
                "book_not_found", "list_not_found", "image_not_found", "display_pairing_invalid", "display_not_found", "checkpoint_recovery_missing", "checkpoint_recovery_invalid", "study_job_not_found",
                "shared_session_missing", "study_note_not_found", "study_note_revision_not_found", "provider_reader_not_found", "provider_not_found",
                "enrichment_not_found", "metadata_batch_not_found", "metadata_job_not_found", "metadata_schedule_not_found",
                "assistant_turn_not_found", "audio_ticket_invalid", "series_not_found", "author_not_found", "note_not_found", "note_revision_not_found", "suggestion_not_found", "bookmark_not_found", "feedback_not_found", "push_device_not_found" -> HttpStatusCode.NotFound
                "download_denied" -> HttpStatusCode.Forbidden
                "edition_selection_required", "edition_requires_prepare", "kavita_origin_already_bound",
                "upstream_identity_changed", "source_changed", "source_review_expired",
                "source_review_target_changed", "source_not_configured", "reading_writer_busy", "reading_writer_expired",
                "reading_revision_changed", "reading_batch_conflict", "reading_batch_too_early", "checkpoint_recovery_conflict", "study_prompt_needs_reading", "study_note_needs_result", "display_command_conflict", "display_command_expired",
                "shared_writer_conflict", "shared_writer_busy", "shared_checkpoint_conflict", "study_note_changed", "display_not_reading", "display_not_on", "note_changed" -> HttpStatusCode.Conflict
                "installation_key_required", "invalid_kavita_ca", "reader_unavailable", "catalog_not_ready", "provider_unavailable", "local_provider_unavailable", "transcription_unavailable", "push_relay_off" -> HttpStatusCode.ServiceUnavailable
                "invalid_kavita_origin", "invalid_display_request", "invalid_checkpoint_recovery", "ungrounded_study_prompt", "ungrounded_enrichment", "invalid_shared_command", "invalid_study_note_change",
                "invalid_enrichment_edit", "invalid_enrichment_export", "invalid_enrichment_import", "unsupported_metadata_bundle",
                "invalid_metadata_batch", "invalid_metadata_schedule", "invalid_assistant_turn", "invalid_clarification_choice",
                "invalid_card_grade", "invalid_dictation_audio", "empty_dictation_transcript" -> HttpStatusCode.UnprocessableEntity
                "invalid_catalog_cursor", "invalid_export", "invalid_note", "invalid_bookmark", "invalid_word", "invalid_xray", "invalid_markup", "invalid_list", "invalid_preferences", "invalid_feedback", "invalid_push_device", "invalid_push_endpoint", "invalid_question", "invalid_anchor", "invalid_epub", "unsupported_epub", "unsupported_epub_encryption",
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
            setupRoutes(ctx)
            sessionRoutes(ctx)
            displayRoutes(ctx)
            assistantRoutes(ctx)
            connectorRoutes(ctx)
            studyRoutes(ctx)
            catalogRoutes(ctx)
            metadataRoutes(ctx)
            readingRoutes(ctx)
            pluginRoutes(ctx)
            adminRoutes(ctx)
            accountRoutes(ctx)
            get("/reader") {
                call.respondRedirect("${config.base}/reader/")
            }
            // The web app is the Compose build, the same UI as the phone, tablet and TV apps. It ships a .gz beside
            // each large file, and WebAssembly must be served as application/wasm.
            for (old in listOf("/app", "/app/")) get(old) { call.respondRedirect("${config.base}/reader/") }
            run {
                staticFiles("/reader/", config.web.toFile(), index = "index.html") {
                    preCompressed(CompressedFileType.GZIP)
                    contentType { file ->
                        when (file.extension) {
                            "wasm" -> ContentType("application", "wasm")
                            "webmanifest" -> ContentType("application", "manifest+json")
                            else -> null
                        }
                    }
                    // The wasm files carry a content hash in their names, so a browser keeps them for good; the page and
                    // its loader, which name those files, are checked every visit; fonts and pictures keep for a day.
                    cacheControl { file ->
                        when {
                            hashedAsset.matches(file.name) -> listOf(CacheControl.MaxAge(31_536_000, visibility = CacheControl.Visibility.Public), immutable)
                            file.name == "index.html" || file.extension == "js" -> listOf(CacheControl.NoCache(null))
                            else -> listOf(CacheControl.MaxAge(86_400, visibility = CacheControl.Visibility.Public))
                        }
                    }
                }
            }
        }
    }
}


/** A build output named by its content hash, such as `6c56c39d16176f79727d.wasm`. */
private val hashedAsset = Regex("^[0-9a-f]{16,}\\.[a-z0-9.]+$")

/** Cache-Control's immutable directive, which Ktor has no type for. */
private val immutable = object : CacheControl(null) { override fun toString() = "immutable" }

/** Everything a feature's routes may depend on, built once at startup. */
internal class ServerContext(
    val store: Store,
    val config: WebConfig,
    val setup: LibrarySetup?,
    val provider: LocalReadingProvider?,
    val registry: ProviderRegistry,
    val plugins: PluginHost? = null,
    val push: PushOptions = PushOptions(null, false, "mailto:wordperch@localhost"),
    val pushSender: PushSender = PushSender(push.subject, push.relay, push.allowPrivate, push.relaySecret),
    val demo: RuntimeBroker? = null,
)
