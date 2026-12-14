package wordperch.plugin.api

import kotlin.time.Duration

/**
 * The version of this API. A plugin's manifest names the major version it was built against.
 * The host loads a plugin only when the majors match; minors only add to the API.
 */
object PluginApi {
    const val MAJOR: Int = 1
    /**
     * 1: the AI provider and library provider ([wordperch.plugin.api.library.LibraryProvider]) contracts.
     * 2: [TaskRequest.locator], so a provider can name where its passages come from.
     * 3: drafts for Ask, X-Ray, Word and study sets ([Draft.Answer], [Draft.Entity], [Draft.Definition],
     *    [Draft.StudySet]) and the request fields they need.
     * 4: [ProviderProblem.QUOTA] and [Usage.estimated], so a receipt can tell a refusal and an estimate apart.
     * 5: [SignIn.finished], so a device-code sign-in's screen can say it was refused or expired (#101).
     * 6: [ProviderDeclaration.deviceSignIn], a provider's declared device sign-in endpoints and client (#101).
     * 7: [PluginManifest.apiMinor], so a plugin names the minor it needs and an older server refuses it plainly (#110).
     * 8: [TaskRequest.onReference], [TaskRequest.maxCost] and [IntelligenceProvider.usage], so a cancelled or unclear
     *    task is billed only as the provider reports and a request is held to the reader's spend bound.
     * 9: [ExtensionPoint.Hooks], [ReaderEvent] and the `events:<kind>` permissions, for readers' automations (#108).
     * 10: [ViewNode.ActionButton], [ViewNode.Toggle], [ViewNode.Choice], [PluginView.actions], [PluginView.act] and
     *     [ViewSlot.READER], for plugin UI that round-trips its actions to the server (#107).
     * 11: [ProviderDeclaration.hosts], and the experimental speech, transcription and image description providers
     *     ([ExperimentalModalities]), each with its own contract suite (#71).
     * 12: [ProviderProblem.SIGN_IN_SETTING], for an account that must turn a setting on at the provider first (#170).
     * 13: [ProviderDeclaration.branding], [ProviderDeclaration.models] with [IntelligenceProvider.models], and
     *     [ProviderDeclaration.actions] with [ActionGate]; the experimental live voice provider ([RealtimeVoiceProvider]).
     *     The conversation task is live voice only (#202).
     */
    const val MINOR: Int = 13
}

/**
 * The entry point of a plugin. The class named by `main` in the manifest must have a public
 * no-argument constructor.
 *
 * The host calls [start] once after loading, and [stop] once before unloading, which happens
 * when the plugin is disabled, uninstalled or replaced by a new version. The server keeps
 * running throughout. Everything registered through the [PluginContext] is withdrawn
 * automatically, so [stop] only needs to release what the plugin created itself.
 */
interface WordPerchPlugin {
    fun start(context: PluginContext)
    fun stop() {}
}

/** What the host offers a running plugin. Each service checks the permissions the owner granted. */
interface PluginContext {
    val manifest: PluginManifest
    val log: PluginLog

    /** Values the owner entered for the settings the manifest declares. */
    val settings: PluginSettings

    /** A private key-value store, kept across restarts and upgrades. Needs [Permission.STORAGE]. */
    val storage: PluginStorage

    /** Outbound HTTPS to the hosts named by `network:` permissions only. */
    val http: PluginHttp

    /** Adds an extension. Throws [PermissionDenied] when the extension needs an ungranted permission. */
    fun <T : Any> contribute(point: ExtensionPoint<T>, extension: T)

    /** Runs [task] every [every], starting after one interval, until the plugin stops. */
    fun schedule(name: String, every: Duration, task: suspend () -> Unit)

    /** Runs [action] when the plugin stops, after its extensions are withdrawn. */
    fun onStop(action: () -> Unit)
}

/** The places a plugin can extend WordPerch. The set is closed: the host defines every point. */
sealed class ExtensionPoint<T : Any>(val id: String, val requires: Set<String>) {
    /** Book details from an outside catalog. Sends titles and authors out, so needs `library:read`. */
    data object MetadataSources : ExtensionPoint<MetadataSource>("metadata-source", setOf(Permission.LIBRARY_READ))

    /** A study and summary model. Receives passages of book text, so needs `text:read`. */
    data object ReadingAssistants : ExtensionPoint<ReadingAssistant>("reading-assistant", setOf(Permission.TEXT_READ))

    /** HTTP endpoints under `/api/v2/plugins/{id}/api/`. */
    data object Endpoints : ExtensionPoint<PluginEndpoint>("endpoint", emptySet())

    /** Declarative views that clients render with their own components. */
    data object Views : ExtensionPoint<PluginView>("view", emptySet())

    /**
     * Automations readers turn on for themselves (#108). Each [Hook.events] kind needs its `events:<kind>` permission,
     * which the host checks when the hook is contributed.
     */
    data object Hooks : ExtensionPoint<Hook>("hook", emptySet())
}

object Permission {
    const val STORAGE = "storage"
    const val LIBRARY_READ = "library:read"
    const val TEXT_READ = "text:read"
    const val NETWORK_PREFIX = "network:"
    /** `events:<kind>`: a hook may receive readers' events of that kind (#108). See [ReaderEvents.KINDS]. */
    const val EVENTS_PREFIX = "events:"

    fun network(host: String): String = NETWORK_PREFIX + host
}

class PermissionDenied(val permission: String) : RuntimeException("The owner has not granted '$permission'.")

interface PluginLog {
    fun info(message: String)
    fun warn(message: String, error: Throwable? = null)
}

interface PluginSettings {
    operator fun get(key: String): String?
}

interface PluginStorage {
    fun get(key: String): String?
    fun put(key: String, value: String)
    fun delete(key: String)
    fun keys(prefix: String = ""): List<String>
}

interface PluginHttp {
    /** GETs [url], which must be https and on a granted host. Bodies over 4 MiB are refused. */
    suspend fun get(url: String, headers: Map<String, String> = emptyMap()): HttpResult

    /**
     * POSTs [body] to [url], under the same rules as [get]. Bodies over 1 MiB are refused. Since plugin API 1.9 (#108),
     * so a hook can send what it receives.
     */
    suspend fun post(url: String, body: String, contentType: String = "application/json", headers: Map<String, String> = emptyMap()): HttpResult =
        throw UnsupportedOperationException("This server's plugin API is older than 1.9.")
}

class HttpResult(val status: Int, val body: String, val headers: Map<String, List<String>>)
