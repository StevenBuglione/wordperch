package wordperch.server

import wordperch.server.keys.apiKeyRoutes
import wordperch.server.keys.enforceApiKeys
import wordperch.server.release.releaseRoutes
import wordperch.server.jobs.jobRoutes
import wordperch.server.vault.vaultRoutes
import wordperch.server.auth.enforceReaderPermissions
import wordperch.server.intelligence.*

import wordperch.server.push.PushOptions
import wordperch.server.push.PushSender
import wordperch.server.library.accountRoutes
import wordperch.server.opds.opdsRoutes
import wordperch.server.library.agentTokenRoutes
import wordperch.server.mcp.mcpRoutes
import wordperch.server.automation.automationRoutes
import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.plugin.api.library.LibraryFailure
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.plugins.*
import wordperch.plugin.host.PluginHost
import wordperch.server.admin.adminRoutes
import wordperch.server.admin.agentRuntimeRoutes
import wordperch.server.providers.aiConsentRoutes
import wordperch.server.providers.aiSignInRoutes
import wordperch.server.reading.*
import wordperch.server.study.*
import wordperch.server.frontdoor.InternalSecret
import wordperch.server.frontdoor.KotlinRunner
import wordperch.server.frontdoor.KotlinRunners
import wordperch.server.frontdoor.checkFrontDoor
import wordperch.server.frontdoor.internalRoutes

import io.ktor.http.CacheControl
import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.content.EntityTagVersion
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
import io.ktor.server.plugins.conditionalheaders.ConditionalHeaders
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
import java.io.File
import java.io.OutputStream
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.DigestInputStream
import java.security.MessageDigest
import java.sql.SQLException
import java.time.Instant
import kotlin.io.path.Path
import kotlin.system.exitProcess
import kotlin.time.Duration.Companion.seconds


/** The selected, verified client distribution is served at /reader/. */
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
    fun requireReaderClient() {
        fun present(name: String) = Files.isRegularFile(web.resolve(name)) && Files.size(web.resolve(name)) > 0L
        val page = if (present("index.html")) Files.readString(web.resolve("index.html")) else ""
        fun module(path: Path) = Files.isRegularFile(path) && Files.newInputStream(path).use {
            it.readNBytes(8).contentEquals(byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0))
        }
        // Keep the release bundle valid for rollback throughout the migration.
        // Only the reader build carries this marker. The Playground cannot serve live users.
        if ("flutter_bootstrap.js" in page) {
            // The loopback trial and reader must never accept each other's Flutter bundle.
            val reader = "wordperch-flutter-reader" in page
            val lab = "wordperch-flutter-voice-lab" in page
            require(lab == voiceTrial && reader != lab && "wordperch.js" !in page &&
                listOf("flutter_bootstrap.js", "main.dart.js", "canvaskit/canvaskit.js",
                    "assets/AssetManifest.bin.json", "assets/FontManifest.json").all(::present) &&
                module(web.resolve("canvaskit/canvaskit.wasm"))) {
                "Build the WordPerch reader with tools/dev/flutter-reader. The Playground is not a reader bundle."
            }
            return
        }
        require(listOf("wordperch.js", "sw.js").all { it in page && present(it) } &&
            Files.newDirectoryStream(web, "*.wasm").use { modules ->
                val files = modules.toList()
                files.isNotEmpty() && files.all(::module)
            }) {
            "Build with tools/dev/flutter-reader and set WORDPERCH_WEB_DIR to apps/flutter/build/reader, or restore a verified rollback bundle."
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
    // Reads the server's database without migrating it, so any build can export from a database another build made.
    if (args.size == 4 && args[0] == "backup" && args[1] == "export-since") {
        println(Json.encodeToString(exportWritesSince(state, Path(args[2]), Path(args[3])).kinds.mapValues { (_, it) ->
            mapOf("changed" to it.changed.size, "removed" to it.removed.size)
        }))
        return
    }
    // Invalid commands and key initialization must leave the library untouched.
    val store by lazy { Store(state, assets) }
    if (args.size == 3 && args[0] == "backup" && args[1] == "import-writes") {
        println(Json.encodeToString(importWrites(store, Path(args[2]))))
        return
    }
    if (args.size == 3 && args[0] == "backup" && args[1] == "create") {
        println(Json.encodeToString(backupDatabase(store, Path(args[2]))))
        return
    }
    if (args.size == 3 && args[0] == "backup" && args[1] == "create-with-originals") {
        println(Json.encodeToString(backupDatabase(store, Path(args[2]), assets)))
        return
    }
    if (args.isNotEmpty()) {
        when (args.toList()) {
            listOf("admin", "claim") -> println(store.issue(recovery = false))
            listOf("admin", "recover") -> println(store.issue(recovery = true))
            listOf("admin", "init-key") -> initializeKey(Path(requireNotNull(env["WORDPERCH_KEY_FILE"])))
            // The household update's check of the listed AI providers on this host (#208). No account is used.
            listOf("agents", "check") -> println(wordperch.server.providers.AgentCheck.run(env) { System.err.println(it) })
            else -> error("Usage: wordperch [relay|admin claim|admin recover|admin init-key|agents check|backup create <directory>|backup create-with-originals <directory>|backup verify <directory>|backup restore <snapshot> <new-state-directory>|backup export-since <snapshot> <writes.json>|backup import-writes <writes.json>]")
        }
        return
    }

    // Behind the Rust front door (#263): its boot ID, its invalidate secret and the runners it runs instead.
    checkFrontDoor(env)
    val externalOrigin = env["WORDPERCH_PUBLIC_ORIGIN"].orEmpty().trim().removeSuffix("/")
    val localPort = (env["WORDPERCH_LOCAL_PORT"] ?: "8785").toInt()
    val origins = setOf("http://127.0.0.1:$localPort", "http://localhost:$localPort") + listOfNotNull(externalOrigin.ifEmpty { null })
    val config = WebConfig(
        origins, env["WORDPERCH_BASE_PATH"].orEmpty(), Path(env["WORDPERCH_WEB_DIR"] ?: "web").toAbsolutePath(),
        voiceTrial = voiceTrial(env),
    )
    config.requireReaderClient()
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
    val plugins = pluginHost(env, state, store, KotlinRunners.off)
    val pluginProviders = plugins?.let(::PluginProviderSource)
    val registry = ProviderRegistry(localModels, { pluginProviders?.providers().orEmpty() },
        wordperch.server.providers.ModelReviews.load(env["WORDPERCH_MODEL_REVIEWS"]))
    // Push: devices are told about Inbox news while WordPerch is closed. The relay, for iPhone and iPad, is the owner's
    // own opt-in service holding their Apple push key; without it those devices check in the background instead.
    val push = PushOptions(
        relay = env["WORDPERCH_PUSH_RELAY"]?.takeIf(String::isNotBlank)?.let { URI(it.trim().removeSuffix("/") + "/") }
            ?.also { require(it.scheme == "https" || it.host in setOf("127.0.0.1", "localhost")) { "WORDPERCH_PUSH_RELAY must be https." } },
        allowPrivate = env["WORDPERCH_PUSH_ALLOW_PRIVATE"] == "true",
        relaySecret = env["WORDPERCH_PUSH_RELAY_SECRET"]?.takeIf(String::isNotBlank),
        subject = env["WORDPERCH_PUSH_CONTACT"]?.takeIf(String::isNotBlank)
            ?: externalOrigin.takeIf { it.startsWith("https://") } ?: "mailto:wordperch@localhost",
        roundMillis = env["WORDPERCH_PUSH_ROUND_SECONDS"]?.let { seconds ->
            requireNotNull(seconds.trim().toLongOrNull()?.takeIf { it in 1..60 }) { "WORDPERCH_PUSH_ROUND_SECONDS must be 1 to 60." } * 1_000
        } ?: 60_000,
    )
    require(push.relay == null || push.relaySecret != null) { "Set WORDPERCH_PUSH_RELAY_SECRET, the secret the relay was started with." }
    // Readers' automations (#108). Markdown exports go only under the owner's folder, one folder per reader inside it;
    // webhooks reach the home network only when the owner allows it.
    val automationOptions = wordperch.server.automation.AutomationOptions(
        exportRoot = env["WORDPERCH_AUTOMATION_EXPORT_DIR"]?.takeIf(String::isNotBlank)?.let { java.nio.file.Path.of(it.trim()).toAbsolutePath().normalize() },
        allowPrivateWebhooks = env["WORDPERCH_AUTOMATION_ALLOW_PRIVATE"] == "true",
        // Tests only: a stand-in for Readwise's API (#267).
        readwise = env["WORDPERCH_AUTOMATION_READWISE_URL"]?.takeIf(String::isNotBlank)?.let { java.net.URI(it.trim()) } ?: java.net.URI("https://readwise.io/"),
    )
    // Sign-in with the owner's identity provider, beside the Kavita sign-in. Its callback is on the public origin.
    val oidc = wordperch.server.auth.OidcSettings.fromEnvironment(
        env, externalOrigin.ifEmpty { "http://localhost:$localPort" }, config.base, env["WORDPERCH_ALLOW_PRIVATE_HTTP"] == "true",
    )?.let { wordperch.server.auth.OpenIdConnect(it) }
    // Home's editions may use the household's pinned local model, only when the owner turns it on (#99), and only
    // while this process runs models (`intelligence-runs`, #268).
    setup.homeModel = localProvider?.ollama?.takeIf { KotlinRunners.runsIntelligence(KotlinRunners.off) }
        ?.let { o -> wordperch.server.library.HomeModel { s, u, f, p -> o.homeDraft(s, u, f, p) } }
    val agentHost = agentHost(env, state, KotlinRunners.off)
    // Under `intelligence-runs` deletes must reach the front door's study memory: without its address, don't start.
    wordperch.server.frontdoor.RustStudy.current
    val agentEgress = agentHost.egress
    val agentImages = agentHost.images
    val agentRuns = agentHost.runs
    val claude = agentHost.claude()
    // A reader's own AI accounts (#191): off unless the operator lists them, and only providers that qualified. Each
    // runs only the tasks the reader chose it for, with its sign-in in Settings (#101) and its keys in the vault.
    // Without OpenRouter in that list, the owner lets readers connect OpenCode in Admin → AI (#207), with no file to
    // edit. Either way the owner's switches for Claude (#155) and Codex (#170) apply to every list.
    val vault = wordperch.server.vault.CredentialVault(store, { setup.active?.vaultKey })
    fun gated(routes: wordperch.server.providers.AccountRoutes) =
        routes.also { r -> r.signIns.allowed = { wordperch.server.admin.ServerSettings.aiAllowed(store, it) } }
    // The chat's model menu lists OpenRouter's public catalogue (#241); it needs no key and sends nothing about a reader.
    val models = wordperch.server.intelligence.OpenRouterModels.address(env)
    wordperch.server.intelligence.AiModelCatalog.openRouter = wordperch.server.intelligence.OpenRouterModels(
        fetch = { wordperch.server.intelligence.OpenRouterModels.download(models) })
    // Tests only (#268): a stand-in for OpenRouter's API (key checks, receipts), so comparisons run offline.
    val openRouterBase = openRouterBase(env)
    // Readers' OpenRouter keys run only through OpenCode in the agent runtime (#157).
    val openCode = { router: wordperch.server.providers.OpenRouterProvider, forReader: wordperch.server.providers.ReaderRoute ->
        agentHost.openCode(router, forReader) }
    val listed = gated(wordperch.server.providers.AccountRoutes.fromEnvironment(env, vault, openRouterBase, claude = claude,
        codex = { v -> agentHost.codex(v) }, operator = { wordperch.server.admin.ServerSettings.codexOperator(store) },
        readers = wordperch.server.providers.AccountRoutes.Readers(store, openCode),
        speaker = { wordperch.server.admin.ServerSettings.codexVoice(store) },
        // A mistake in one provider's settings leaves only that provider off; readers keep everything else.
        off = { provider, reason -> System.err.println("AI stays off for $provider: $reason") }))
    setup.envAccounts = listed
    if (listed.signIns.offers("openrouter")) setup.accounts = listed
    else {
        setup.ownerAccounts = { gated(listed + wordperch.server.providers.AccountRoutes.fromSettings(store, vault, openRouterBase, openCode = openCode)) }
        setup.refreshAccounts()
    }
    try {
        embeddedServer(Netty, host = env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1", port = port) {
            wordperch(store, config, setup, localProvider, registry, plugins, push,
                oidc = oidc, agentImages = agentImages, agentEgress = agentEgress, agentRuns = agentRuns,
                automationOptions = automationOptions, oidcAllowHttp = env["WORDPERCH_ALLOW_PRIVATE_HTTP"] == "true",
                passwordSignInForced = env["WORDPERCH_PASSWORD_SIGN_IN"] == "on",
                off = KotlinRunners.off, internalSecret = InternalSecret.resolve(env),
                backups = env["WORDPERCH_BACKUP_DIR"]?.let { Path(it).toAbsolutePath().normalize() } ?: state.resolve("backups"))
        }.start(wait = true)
    } finally {
        (agentEgress as? AutoCloseable)?.close()
        setup.active?.close()
    }
}

/**
 * OpenRouter's API for key checks and receipts: its own, or for tests only (#268) `WORDPERCH_OPENROUTER_BASE`, a
 * stand-in on https or on this machine (as `OpenRouterProvider` requires). Null is OpenRouter's own.
 */
internal fun openRouterBase(env: Map<String, String>): java.net.URI? =
    env["WORDPERCH_OPENROUTER_BASE"]?.trim()?.takeIf(String::isNotEmpty)?.let { java.net.URI(it.removeSuffix("/")) }

/**
 * The running JAR plugins from `WORDPERCH_PLUGINS_DIR` (or `<state>/plugins`), reconciled and watched, or null with
 * `plugins` off (#269): the front door's WebAssembly host runs every plugin then, and this process touches no plugin file.
 */
internal fun pluginHost(env: Map<String, String>, state: java.nio.file.Path, store: Store, off: Set<KotlinRunner>): PluginHost? {
    if (!KotlinRunners.runsPlugins(off)) return null
    val plugins = PluginHost(
        Path(env["WORDPERCH_PLUGINS_DIR"] ?: state.resolve("plugins").toString()).toAbsolutePath().normalize(),
        SqlitePluginStateStore(store),
        log = { System.err.println(it) },
    )
    plugins.reconcile()
    plugins.watch()
    return plugins
}

/**
 * The agent runtime every agent program shares: the engine, the readers' volume key, the helper image, each program's
 * egress proxy (#176), image updates (#154) and the run log. With `intelligence-runs` off (#268) none of it is built:
 * no engine is asked anything, no proxy or update starts, and every agent run, sign-in and voice session is refused.
 */
internal fun agentHost(env: Map<String, String>, state: java.nio.file.Path, off: Set<KotlinRunner>): wordperch.server.providers.AgentHost {
    // Readers' Claude runs only in the agent runtime, from its verified image and behind its proxy (#175).
    val agentRuns = wordperch.server.providers.AgentRuns()
    if (!KotlinRunners.runsIntelligence(off)) {
        val images = wordperch.server.providers.AgentImages.none(wordperch.server.providers.AgentImages.schedule(env))
        return wordperch.server.providers.AgentHost(null, images, wordperch.server.providers.AgentEgress.none(), agentRuns)
    }
    // Each agent program's egress proxy, started when first needed and kept healthy (#176).
    val agentEgress = wordperch.server.providers.AgentEgress.system(env)
    // Agent images are checked once a day and updated only while idle, or only on request (#154).
    val agentImages = wordperch.server.providers.AgentImages.system(env, state) { runtime ->
        wordperch.server.providers.AgentImages.builtInPlans(runtime, env,
            wordperch.server.providers.AgentEgress.lazyImage { wordperch.intelligence.sandbox.PrepareImage.bundled(runtime) },
            { program -> agentEgress.url(program) })
    }
    return wordperch.server.providers.AgentHost.system(env, state, agentImages, agentEgress, agentRuns)
}

/** The voice preview runs only on a standalone numeric-loopback reader: no public origin, path prefix or
 * second listener. A household installation never qualifies, so no switch can open it there.
 * See docs/v2.0/intelligence/personal-routes.md. */
internal fun standaloneLoopback(env: Map<String, String>): Boolean =
    env["WORDPERCH_PUBLIC_ORIGIN"].orEmpty().trim().removeSuffix("/").isBlank() &&
        env["WORDPERCH_BASE_PATH"].isNullOrEmpty() &&
        (env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1") == "127.0.0.1" &&
        (env["WORDPERCH_LOCAL_PORT"] ?: "8785").toInt() == (env["WORDPERCH_PORT"] ?: "8785").toInt()

/** The background runners this application started; the front door's switches (WORDPERCH_KOTLIN_OFF) leave some out. */
internal val StartedRunners = io.ktor.util.AttributeKey<MutableSet<KotlinRunner>>("WordPerchStartedRunners")

/** Whether this application starts [runner]: not when [off] names it. A runner it starts is recorded in [StartedRunners]. */
internal fun Application.starts(runner: KotlinRunner, off: Set<KotlinRunner>): Boolean {
    if (runner in off) return false
    attributes.computeIfAbsent(StartedRunners) { java.util.concurrent.ConcurrentHashMap.newKeySet() }.add(runner)
    return true
}

/** Managed Codex voice needs its own switch and an explicit loopback bind. */
internal fun voiceTrial(env: Map<String, String>): Boolean =
    env["WORDPERCH_VOICE_TRIAL"] == "1" && env["WORDPERCH_BIND_ADDRESS"] == "127.0.0.1" && standaloneLoopback(env)

internal fun Application.wordperch(
    store: Store, config: WebConfig, setup: LibrarySetup? = null, provider: LocalReadingProvider? = null,
    registry: ProviderRegistry = ProviderRegistry(listOfNotNull(provider)),
    plugins: PluginHost? = null,
    push: PushOptions = PushOptions(null, false, "mailto:wordperch@localhost"),
    oidc: wordperch.server.auth.OpenIdConnect? = null,
    providerSessions: wordperch.server.auth.ProviderSessions? = oidc?.let { wordperch.server.auth.ProviderSessions(store, it, { setup?.active }) },
    agentRuntime: wordperch.server.admin.AgentRuntimeProbe = wordperch.server.admin.AgentRuntimeProbe.system(),
    agentImages: wordperch.server.providers.AgentImages = wordperch.server.providers.AgentImages.none(),
    agentEgress: wordperch.server.providers.AgentEgress = wordperch.server.providers.AgentEgress.none(),
    agentRuns: wordperch.server.providers.AgentRuns = wordperch.server.providers.AgentRuns(),
    aiSignIns: wordperch.server.providers.AiSignIns = wordperch.server.providers.AiSignIns(),
    codexVoice: wordperch.server.providers.CodexVoice? = null,
    automationOptions: wordperch.server.automation.AutomationOptions = wordperch.server.automation.AutomationOptions(),
    automationClock: java.time.Clock = java.time.Clock.systemUTC(),
    /** Where backups started from Admin → Jobs go; by default a folder beside the database. */
    backups: java.nio.file.Path = store.statePath.resolve("backups"),
    /** Plain HTTP to a provider on a private network (WORDPERCH_ALLOW_PRIVATE_HTTP). */
    oidcAllowHttp: Boolean = false,
    /** WORDPERCH_PASSWORD_SIGN_IN=on keeps password sign-in on, whatever the owner chose. */
    passwordSignInForced: Boolean = false,
    /** WORDPERCH_KOTLIN_OFF: the background runners the Rust front door runs instead of this process (#263). */
    off: Set<KotlinRunner> = KotlinRunners.off,
    /** WORDPERCH_INTERNAL_SECRET: mounts POST /internal/invalidate for the Rust front door (#263). Null leaves it out. */
    internalSecret: String? = null,
) {
    // The job queue (#150): a restart resumes what the last process left running. Behind the front door, it may run
    // the queue instead (S14): then this process still records and controls jobs, and runs none.
    val jobs = wordperch.server.jobs.Jobs(store, elsewhere = KotlinRunners.elsewhere(off))
    jobs.register(wordperch.server.ops.BackupJobKind(store, backups))
    setup?.jobs = jobs
    if (starts(KotlinRunner.JOBS, off)) jobs.start()
    monitor.subscribe(io.ktor.server.application.ApplicationStopping) { jobs.close() }
    // The environment's provider wins; otherwise the owner's from Admin, rebuilt whenever they change it.
    val identity = wordperch.server.auth.IdentityProvider(store, oidc, providerSessions, { setup?.active },
        (config.origins.firstOrNull { it.startsWith("https://") } ?: config.origins.first()) + config.base, oidcAllowHttp, passwordSignInForced)
    val automations = if (setup == null) null else wordperch.server.automation.AutomationService(
        store, automationOptions, { reader, book -> setup.active?.automationBook(reader, book) }, { setup.active?.vaultKey }, plugins, automationClock,
        hooksOnly = KotlinRunner.AUTOMATION_SENDS in off)
    // Readers' automations deliver their events every few seconds; a failure waits for its retry time (#108).
    if (automations != null && starts(KotlinRunner.AUTOMATIONS, off)) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                if (setup?.active != null) automations.round()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: Exception) {
                System.err.println("Automation delivery round failed: ${e.javaClass.simpleName}")
            }
            delay(2_000)
        }
    }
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
    if (setup != null && starts(KotlinRunner.PUSH, off)) launch(Dispatchers.IO) {
        while (isActive) {
            try {
                setup.active?.pushRound(pushSender)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: Exception) {
                System.err.println("Push delivery round failed: ${e.javaClass.simpleName}")
            }
            delay(push.roundMillis)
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
                } catch (_: LibraryFailure) {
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
    // Identity-provider sign-ins end when the provider ends them; see ProviderSessions for the time bounds. Exactly one
    // process may check them, since each check can spend a rotated refresh token (S3).
    if (starts(KotlinRunner.PROVIDER_SESSIONS, off)) launch(Dispatchers.IO) {
        while (isActive) {
            delay(60_000)
            try {
                identity.sessions?.round()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: Exception) {
                System.err.println("Identity-provider session check failed: ${e.javaClass.simpleName}")
            }
        }
    }
    // Claude for readers waits for the owner's own switch (#155); the other providers are on as the operator listed them.
    aiSignIns.allowed = { wordperch.server.admin.ServerSettings.aiAllowed(store, it) }
    val ctx = ServerContext(store, config, setup, provider, registry, plugins, push, pushSender, identity, agentRuntime, agentImages, aiSignIns,
        automations, jobs, agentEgress, agentRuns, codexVoice, runsIntelligence = KotlinRunners.runsIntelligence(off))
    install(ContentNegotiation) { json() }
    // Only the operator's voice uses these (#170): small frames, and a dead connection ends its session.
    install(io.ktor.server.websocket.WebSockets) {
        pingPeriodMillis = 15_000; timeoutMillis = 30_000
        maxFrameSize = 64L * 1024; masking = false
    }
    install(RateLimit) {
        register(pairingLimit) {
            rateLimiter(limit = 180, refillPeriod = 60.seconds)
        }
        register(readerSignInLimit) {
            // The initial install is single-instance and sits behind private ingress.
            // Share a bounded installation bucket and ignore caller-controlled proxy headers.
            rateLimiter(limit = 15, refillPeriod = 60.seconds)
        }
        register(oidcSignInLimit) {
            rateLimiter(limit = 60, refillPeriod = 60.seconds)
        }
        register(wordperch.server.mcp.agentLimit) {
            // An agent may call several tools a turn; failed tokens spend from the same bucket.
            rateLimiter(limit = 300, refillPeriod = 60.seconds)
        }
        register(wordperch.server.opds.readingAppLimit) {
            // Reading apps fetch a feed and then a cover per book; failed sign-ins spend from the same bucket.
            rateLimiter(limit = 600, refillPeriod = 60.seconds)
        }
    }
    install(StatusPages) {
        status(HttpStatusCode.TooManyRequests) { call, status ->
            call.error(status, "request_rate_limited")
        }
        exception<LibraryFailure> { call, error ->
            val status = when (error.reason) {
                "upstream_key_rejected", "upstream_credentials_rejected" -> HttpStatusCode.Unauthorized
                "upstream_access_denied" -> HttpStatusCode.Forbidden
                else -> HttpStatusCode.ServiceUnavailable
            }
            call.error(status, error.reason)
        }
        exception<ReaderFailure> { call, error ->
            call.error(readerFailureStatus(error.reason) ?: HttpStatusCode.Unauthorized, error.reason)
        }
        exception<SQLException> { call, _ ->
            call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
    }
    // After StatusPages, so a refusal is written like any other error; before routing, so no route runs first. A
    // script's key is checked first, so the reader permissions that follow apply to the key's reader (#149).
    enforceApiKeys(ctx)
    enforceReaderPermissions(store, config.base)
    routing {
        get("/health/live") { call.respond(Health("ok")) }
        // The front door's own route, outside the base path and the API; it never passes /internal/ through.
        if (internalSecret != null) internalRoutes(ctx, internalSecret)
        get("/health/ready") {
            if (withContext(Dispatchers.IO) { store.healthy() }) call.respond(Health("ok"))
            else call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
        route(config.base.ifEmpty { "/" }) {
            if (config.base.isNotEmpty()) get("/") { call.respondRedirect("${config.base}/reader/") }
            get {
                call.respondRedirect("${config.base}/reader/")
            }
            setupRoutes(ctx)
            sessionRoutes(ctx)
            wordperch.server.auth.signInRoutes(this, ctx)
            displayRoutes(ctx)
            assistantRoutes(ctx)
            studyOperationRoutes(ctx)
            aiTaskRoutes(ctx)
            studyRoutes(ctx)
            catalogRoutes(ctx)
            metadataRoutes(ctx)
            homeRoutes(ctx)
            readingRoutes(ctx)
            pluginRoutes(ctx)
            vaultRoutes(ctx)
            libraryAccountRoutes(ctx)
            adminRoutes(ctx)
            agentRuntimeRoutes(ctx)
            aiSignInRoutes(ctx)
            voiceRoutes(ctx)
            aiConsentRoutes(ctx)
            accountRoutes(ctx)
            readingAppRoutes(ctx)
            opdsRoutes(ctx)
            agentTokenRoutes(ctx)
            apiKeyRoutes(ctx)
            mcpRoutes(ctx)
            automationRoutes(ctx)
            releaseRoutes()
            jobRoutes(ctx)
            get("/reader") {
                call.respondRedirect("${config.base}/reader/")
            }
            // Serve precompressed browser assets with the MIME type needed for Wasm streaming.
            staticFiles("/reader/", config.web.toFile(), index = "index.html") {
                preCompressed(CompressedFileType.GZIP)
                contentType { file ->
                    when (file.extension) {
                        "wasm" -> ContentType("application", "wasm")
                        "webmanifest" -> ContentType("application", "manifest+json")
                        else -> null
                    }
                }
                // Flutter keeps fixed asset names across builds. Revalidate by
                // content even if the worker is blocked or a rollback restores older files.
                etag { resource -> (resource as? File)?.readerTag() }
                // A fresh loader points to immutable, content-hashed Wasm files.
                cacheControl { file ->
                    when {
                        hashedAsset.matches(file.name) -> listOf(CacheControl.MaxAge(31_536_000, visibility = CacheControl.Visibility.Public), immutable)
                        file.readerName().needsRevalidation() -> listOf(CacheControl.NoCache(null))
                        else -> listOf(CacheControl.MaxAge(86_400, visibility = CacheControl.Visibility.Public))
                    }
                }
            }.install(ConditionalHeaders)
        }
    }
}


// Do not memoize by file name, size and mtime. All three can survive a
// switch of the current release link. Hash each encoded representation
// separately, including the loader and worker that select a release.
private fun File.readerTag(): EntityTagVersion? {
    val asset = readerName()
    if (hashedAsset.matches(asset) || !asset.needsRevalidation()) return null
    val digest = MessageDigest.getInstance("SHA-256")
    DigestInputStream(inputStream(), digest).use { it.transferTo(OutputStream.nullOutputStream()) }
    return EntityTagVersion(digest.digest().toHexString())
}

private fun File.readerName() = name.removeSuffix(".gz")

private val revalidatedExtensions = setOf("js", "wasm", "json", "bin", "mjs")
private fun String.needsRevalidation() = this == "index.html" || substringAfterLast('.') in revalidatedExtensions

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
    /** The owner's identity provider, from the environment or set up in Admin (#138). */
    val identity: wordperch.server.auth.IdentityProvider = wordperch.server.auth.IdentityProvider(store),
    /** The container engine and agent programs, for the owner's status (#178). */
    val agentRuntime: wordperch.server.admin.AgentRuntimeProbe = wordperch.server.admin.AgentRuntimeProbe.system(),
    /** The agent images' update schedule and its results (#154). */
    val agentImages: wordperch.server.providers.AgentImages = wordperch.server.providers.AgentImages.none(),
    /** For tests: AI providers fixed for this server. Otherwise the setup's current routes decide (#207). */
    private val fixedSignIns: wordperch.server.providers.AiSignIns = wordperch.server.providers.AiSignIns(),
    /** Readers' automations (#108); null until a library is set up. */
    val automations: wordperch.server.automation.AutomationService? = null,
    /** The long-running work the owner watches in Admin → Jobs (#150). */
    val jobs: wordperch.server.jobs.Jobs? = null,
    /** Each agent program's egress proxy (#176). */
    val agentEgress: wordperch.server.providers.AgentEgress = wordperch.server.providers.AgentEgress.none(),
    /** The last runs of each agent program (#175). */
    val agentRuns: wordperch.server.providers.AgentRuns = wordperch.server.providers.AgentRuns(),
    /** For tests: the voice fixed for this server. Otherwise the setup's current routes decide. */
    private val fixedVoice: wordperch.server.providers.CodexVoice? = null,
    /**
     * Whether this process runs models and agents: not once the front door does (`intelligence-runs`, #268). Then no
     * AI sign-in, QR handoff or voice session starts here.
     */
    val runsIntelligence: Boolean = true,
) {
    /** The AI providers readers sign in to with their own accounts (#101): none until the owner or operator turns one on. */
    val aiSignIns: wordperch.server.providers.AiSignIns
        get() = fixedSignIns.takeIf { it.listsAny } ?: setup?.accounts?.signIns ?: fixedSignIns
    /** The identity provider readers sign in with now, or null when none is set. */
    val oidc: wordperch.server.auth.OpenIdConnect? get() = identity.oidc
    val providerSessions: wordperch.server.auth.ProviderSessions? get() = identity.sessions
    /** The operator's ChatGPT voice through Codex (#170), when this server lists Codex. */
    val codexVoice: wordperch.server.providers.CodexVoice? get() = fixedVoice ?: setup?.accounts?.voice
}
