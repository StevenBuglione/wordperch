package wordperch.client

import kotlinx.serialization.Serializable

/*
 * First-run setup and server administration, as contracts/v2/setup.openapi.json describes them.
 * Only the server's owner (the browser holding the owner session) may use the admin calls.
 */

/** Who `/api/v2/me` says this browser is: a reader (with an id) or the server's owner. */
@Serializable data class SessionIdentity(val name: String, val role: String, val id: String? = null) {
    val isOwner: Boolean get() = role == "instance_administrator"
}

/** What the server can do; [libraryConfigured] is false until the owner connects Kavita. */
@Serializable data class Capabilities(val apiMajor: Int = 2, val libraryConfigured: Boolean = false, val displayMajor: Int = 0)

@Serializable data class ClaimRequest(val name: String, val code: String)

@Serializable data class ServerHealth(
    val cpuPercent: Int? = null, val memoryPercent: Int? = null, val diskPercent: Int? = null,
    val diskUsedBytes: Long? = null, val diskTotalBytes: Long? = null,
)

/**
 * A library on the owner's list (#186). [first] is the one readers sign in to: it stays first and can only be replaced.
 * [state] is "connected", "disabled" or "unavailable"; [books] is null until a reader's first sync of it.
 */
@Serializable data class AdminLibrary(
    val id: String, val name: String, val kind: String, val location: String, val first: Boolean = false,
    val state: String = "connected", val books: Int? = null,
    /** Its kind has accounts of its own, so readers could link theirs; [readerAccounts] when they do, [linkedReaders] have. */
    val accounts: Boolean = false, val readerAccounts: Boolean = false, val linkedReaders: Int = 0,
)

/**
 * A kind of library the owner can add: what its [location] field is called, an [example], and its [credential]'s label,
 * if any. [accounts]: it has accounts of its own, so each reader can link theirs.
 */
@Serializable data class LibraryKind(
    val id: String, val name: String, val location: String, val example: String = "", val credential: String? = null, val accounts: Boolean = false,
)

@Serializable data class AdminLibraries(val libraries: List<AdminLibrary> = emptyList(), val kinds: List<LibraryKind> = emptyList())
@Serializable data class NewLibrary(
    val provider: String, val name: String, val location: String, val credential: String? = null, val readerAccounts: Boolean = false,
)
@Serializable data class LibraryOrder(val ids: List<String>)
@Serializable data class LibraryChange(val enabled: Boolean? = null, val readerAccounts: Boolean? = null)

/** One library's entry for a work, as the owner reads it (#187). */
@Serializable data class MatchBook(val work: String, val title: String, val library: String, val writers: List<String> = emptyList())
/** Two works that may be one book: [reason] is "file", "isbn", "title_and_author" or "title". */
@Serializable data class WorkSuggestion(val a: MatchBook, val b: MatchBook, val reason: String, val sameLibrary: Boolean = false)
/** A copy that joined another library's work by itself, as "identifier" or "hash". */
@Serializable data class WorkAutoLink(
    val work: String, val copy: String, val title: String, val library: String, val joined: String, val link: String, val linkedAt: Long,
)
/** The owner's answer about two works, "same" or "different". */
@Serializable data class WorkDecision(val a: MatchBook, val b: MatchBook, val decision: String, val decidedBy: String? = null, val decidedAt: Long)
@Serializable data class WorkMatches(
    val suggestions: List<WorkSuggestion> = emptyList(), val links: List<WorkAutoLink> = emptyList(), val decisions: List<WorkDecision> = emptyList(),
)
@Serializable data class WorkSplit(val work: String)
@Serializable data class WorkPair(val a: String, val b: String)

@Serializable data class AdminOverview(
    val version: String,
    val uptimeSeconds: Long,
    val kavitaOrigin: String? = null,
    /** The catalogue size when a reader last opened the whole library; null until one has. */
    val books: Int? = null,
    val readers: Int = 0,
    val devices: Int = 0,
    val plugins: Int = 0,
    val pluginsWaiting: Int = 0,
    val signInCovers: Int = 0,
    val health: ServerHealth = ServerHealth(),
)

/** The container engine the server found: `podman` or `docker`, and whether it runs rootless. */
/** [virtualMachine]: Docker Desktop or a Podman machine, running in the signed-in user's own virtual machine (#179). */
@Serializable data class ContainerEngine(val kind: String, val version: String, val rootless: Boolean, val virtualMachine: Boolean = false)

/** One agent program: `ready`, `update_available`, `not_installed` or `needs_engine`. */
/** The last update check of one agent program (#154): `updated`, `unchanged`, `failed` or `waiting_for_idle`. */
@Serializable data class HarnessCheck(val at: Long, val outcome: String, val reasons: List<String> = emptyList())

@Serializable data class HarnessReadiness(
    val id: String, val label: String, val version: String, val installed: String? = null, val state: String,
    val lastCheck: HarnessCheck? = null,
    /** The image it runs now, and the one kept for rollback (#177). */
    val image: AgentImage? = null,
    val previous: AgentImage? = null,
    /** Its last runs, newest first (#175). */
    val runs: List<AgentRun> = emptyList(),
)

/**
 * One run of an agent program (#175): [kind] is `status`, `sign_in`, `sign_out`, `explain` or `other`; [outcome] is
 * `running`, `completed`, `failed`, `stopped` or `refused`, with the [reason] for a refusal or failure.
 */
@Serializable data class AgentRun(
    val kind: String, val startedAt: Long, val seconds: Long? = null, val outcome: String, val reason: String? = null,
)

/**
 * One agent image (#177): [digest] is its content-addressed ID; [version], [revision] and [programSha256] are what it
 * was built from (null for an image built before they were recorded); [verified] says the engine's image still matches.
 */
@Serializable data class AgentImage(
    val digest: String, val version: String? = null, val revision: String? = null, val programSha256: String? = null,
    val verified: Boolean = false,
)

/** The image a rollback switched to. */
@Serializable data class AgentRolledBack(val status: String, val image: String)

/** A rollback the server refused, with the reason in words. */
/** [detail] is the server's reason in words, or null when it gave none: there is nothing to roll back to. */
class AgentRollbackRefused(val detail: String?) : Exception(detail)

/** The agent runtime's status for the owner (#178). [warning] is set for a rootful engine. */
@Serializable data class AgentRuntimeStatus(
    val engine: ContainerEngine? = null,
    val warning: String? = null,
    val unavailable: String? = null,
    val harnesses: List<HarnessReadiness> = emptyList(),
    /** `daily` (once a day, applied only while idle) or `manual`. */
    val updates: String = "daily",
    /** Each agent program's egress proxy (#176). */
    val egress: List<EgressProxyStatus> = emptyList(),
)

/** A request an egress proxy refused. Never content, which the proxy never sees. */
@Serializable data class EgressRefusal(
    val at: String? = null, val method: String? = null, val host: String? = null, val port: String? = null, val reason: String? = null,
)

/** One provider's egress proxy: `stopped`, `running`, `restarting` or `failed`, with its counts and last refusals. */
@Serializable data class EgressProxyStatus(
    val provider: String,
    val label: String,
    val state: String,
    val hosts: List<String> = emptyList(),
    val openWeb: Boolean = false,
    val since: Long? = null,
    val restarts: Int = 0,
    val problem: String? = null,
    val admitted: Long = 0,
    val refused: Long = 0,
    val refusals: List<EgressRefusal> = emptyList(),
)

@Serializable data class AdminDevice(val id: String, val name: String, val expiresAt: Long)
@Serializable data class AdminReader(
    val id: String, val name: String, val active: Boolean, val signedIn: Boolean, val devices: List<AdminDevice> = emptyList(),
    /** The reader can sign in with the owner's identity provider. */
    val oidcLinked: Boolean = false,
)
@Serializable data class AdminReaders(val readers: List<AdminReader>)

@Serializable data class LibraryConfiguration(val origin: String, val authKey: String)
@Serializable data class LibraryConfigured(val version: String, val configured: Boolean = true, val found: SetupFound? = null)

/** What connecting the library found (#76): library names, the number of books and a few titles. */
@Serializable data class SetupFound(val libraries: List<String> = emptyList(), val books: Int = 0, val titles: List<String> = emptyList())

/** One setup step: "owner", "library", "preview", "invite" or "read", and "done", "skipped" or "todo". */
@Serializable data class SetupStep(val id: String, val state: String)

/** Where the household's setup stands (#76), for the owner. [next] is the first step neither done nor skipped. */
@Serializable data class SetupProgress(
    val steps: List<SetupStep> = emptyList(),
    val next: String? = null,
    val found: SetupFound? = null,
    val readers: Int = 0,
    val invitations: Int = 0,
    val dismissed: Boolean = false,
    val finished: Boolean = false,
) {
    fun state(id: String): String = steps.firstOrNull { it.id == id }?.state ?: "todo"
    /** Admin offers "Finish setting up" until every step is done or the owner says it's finished. */
    val unfinished: Boolean get() = !finished && !dismissed
}

@Serializable data class SetupChange(val step: String? = null, val action: String)

@Serializable data class ReplacementArchive(val readers: Int = 0, val titles: Int = 0, val checkpoints: Int = 0)
@Serializable data class SourceReplacementPreview(
    val reviewId: String,
    val currentGeneration: Int,
    val nextGeneration: Int,
    val origin: String,
    val version: String,
    val availableLibraries: Int,
    val archived: ReplacementArchive,
    val expiresAt: Long,
    val matchesCurrentInstallation: Boolean,
)
@Serializable data class SourceReplacementInput(val reviewId: String, val authKey: String)
@Serializable data class SourceReplacementResult(val generation: Int)

@Serializable data class InviteReaderRequest(val upstreamName: String)
/** A one-time code a reader enters at sign-in; [expiresAt] is in UTC Unix seconds. */
@Serializable data class ReaderInvitation(val code: String, val expiresAt: Long)

/** Whether a reader may use the server's own (local) AI model, and schedule work on it. */
@Serializable data class LocalProviderGrant(val id: String, val name: String, val allowed: Boolean, val canSchedule: Boolean = false)
@Serializable data class LocalProviderGrantUpdate(val allowed: Boolean, val canSchedule: Boolean? = null)

@Serializable data class FeedbackList(val items: List<FeedbackItem>)
@Serializable data class FeedbackChange(val state: String)

@Serializable data class ServerSettings(
    val signInCovers: Boolean? = null, val name: String? = null,
    /** The most the server keeps of prepared books for reading while the library is down, in GB (#93). */
    val offlineCacheGb: Int? = null,
    /** Bytes of prepared books the server keeps now; read only. */
    val offlineCacheUsed: Long? = null,
    /** Readers may lend books to each other (#100); turning it off ends every loan. */
    val lending: Boolean? = null,
    /** Readers may connect their own Claude plan (#155); off until the owner turns it on. */
    val claudeReaders: Boolean? = null,
    /** Whether this server can run Claude for readers at all; read only. */
    val claudeOffered: Boolean? = null,
    /** The operator's own ChatGPT plan through Codex (#170); turning it on makes the signed-in reader the operator. */
    val codexOperator: Boolean? = null,
    /** The reader who operates the server while [codexOperator] is on; read only. */
    val codexOperatorName: String? = null,
    /** Whether this server lists ChatGPT through Codex at all; read only. */
    val codexOffered: Boolean? = null,
    /** Whether readers may connect OpenCode, with OpenRouter as its first service (#207). */
    val readerOpenCode: ReaderOpenCode? = null,
    /** The operator's ChatGPT voice through Codex (#170); needs [codexOperator] on. */
    val codexVoice: Boolean? = null,
)

/**
 * Readers' own OpenCode (#207), off by default. [freeModel] is what a reader's OpenRouter key uses while Free models
 * only is on, unless they chose another. [fixed] is read only: the server's environment decides, so Admin only shows
 * it. In a change, a value left null stays as it is.
 */
@Serializable data class ReaderOpenCode(val on: Boolean? = null, val freeModel: String? = null, val fixed: Boolean? = null)

/** One setting a plugin asks the owner for; [type] is TEXT, SECRET or BOOLEAN. */
@Serializable data class PluginSettingSpec(val key: String, val label: String, val type: String = "TEXT", val required: Boolean = false, val help: String = "") // i18n-ignore: a setting type code
/** A setting's current state; a secret's [value] is never sent back, only whether it [isSet]. */
@Serializable data class PluginSetting(val spec: PluginSettingSpec, val isSet: Boolean = false, val value: String? = null)

/**
 * An installed plugin. [status] is ACTIVE, AWAITING_APPROVAL, NEEDS_SETTINGS, DISABLED, FAILED or
 * INVALID; [permissions] is what it asks for and [granted] what the owner allowed.
 */
@Serializable data class AdminPlugin(
    val id: String,
    val name: String,
    val version: String = "",
    val description: String = "",
    val author: String = "",
    val status: String,
    val problem: String? = null,
    val permissions: List<String> = emptyList(),
    val granted: List<String> = emptyList(),
    val settings: List<PluginSetting> = emptyList(),
)
@Serializable data class AdminPlugins(val plugins: List<AdminPlugin>)
@Serializable data class PluginApproval(val permissions: List<String>)
@Serializable data class PluginSettingsChange(val values: Map<String, String>)

/** A plugin the server refused, with the reason in words. */
class PluginRefused(val detail: String) : Exception(detail)

// Signed plugin registries (#95): the owner trusts a registry's keys, browses its listing and installs from it.
@Serializable data class PluginRegistryKey(val id: String, val addedAt: Long)
@Serializable data class PluginRegistry(val id: String, val label: String, val url: String, val keys: List<PluginRegistryKey>, val addedAt: Long)
@Serializable data class PluginRegistryList(val registries: List<PluginRegistry>, val defaultKeys: Int = 0)
@Serializable data class PluginRegistryInput(val label: String, val url: String, val publicKeys: List<String>)
/** One listed package. [action] is install, update, installed or unavailable, with [problem] saying why. */
@Serializable data class PluginRegistryEntry(
    val id: String, val name: String, val version: String, val description: String = "", val publisher: String,
    val permissions: List<String> = emptyList(), val newPermissions: List<String> = emptyList(),
    val signedBy: String? = null, val compatible: Boolean = false, val installed: String? = null,
    val action: String, val problem: String? = null,
)
@Serializable data class PluginRegistryListing(val registry: PluginRegistry, val name: String? = null, val plugins: List<PluginRegistryEntry>)
@Serializable data class PluginRegistryInstall(val plugin: String, val version: String, val permissions: List<String>)
@Serializable internal data class PluginProblemBody(val code: String = "", val detail: String = "")

/*
 * Recaps and X-Ray prepared ahead of reading. A reader the owner allows to schedule work picks books
 * and runs them now or on a schedule; the owner sees every reader's jobs and can cancel or retry one.
 * Every field the server needs is required here, so each is sent even when it holds its usual value.
 */

@Serializable data class MetadataSelection(val seriesId: String)

@Serializable data class MetadataBatchInput(
    val operationId: String, val items: List<MetadataSelection>, val recipe: String, val language: String,
    val visibility: String, val consent: Boolean,
)

/** [rule] is daily or weekly; [dayOfWeek] runs 1 (Monday) to 7, for weekly. */
@Serializable data class MetadataScheduleInput(
    val items: List<MetadataSelection>, val rule: String, val localTime: String, val dayOfWeek: Int? = null, val zoneId: String,
    val recipe: String, val language: String, val visibility: String, val consent: Boolean,
)

@Serializable data class MetadataScheduleChange(val etag: String, val paused: Boolean? = null)

/** One book's job; [state] is queued, running, succeeded, partial, blocked, failed or cancelled. */
@Serializable data class MetadataJob(
    val id: String, val seriesId: String, val state: String, val attempt: Int = 1, val completedStages: Int = 0, val totalStages: Int = 1,
    val reason: String? = null, val createdAt: Long = 0, val updatedAt: Long = 0,
)

@Serializable data class MetadataBatch(
    val id: String, val recipe: String = "chapter_summary", val visibility: String = "private", val scheduleId: String? = null,
    val completed: Int = 0, val partial: Int = 0, val blocked: Int = 0, val pending: Int = 0, val failed: Int = 0, val cancelled: Int = 0,
    val jobs: List<MetadataJob> = emptyList(), val createdAt: Long = 0,
)

@Serializable data class MetadataSchedule(
    val id: String, val etag: String, val rule: String, val localTime: String, val dayOfWeek: Int? = null, val zoneId: String,
    val paused: Boolean = false, val nextRunLocal: String? = null, val skippedMissedCount: Int = 0, val items: List<MetadataSelection> = emptyList(),
)

/** A job as the owner sees it: the book, the reader who asked, and how far it got. */
@Serializable data class AdminJob(
    val id: String, val seriesId: String, val title: String, val reader: String, val visibility: String, val recipe: String,
    val state: String, val attempt: Int = 1, val completedStages: Int = 0, val totalStages: Int = 1, val reason: String? = null,
    val createdAt: Long = 0, val updatedAt: Long = 0,
)
@Serializable data class AdminJobs(val jobs: List<AdminJob> = emptyList(), val running: Int = 0, val queued: Int = 0, val failed: Int = 0)

/** Whether the signed-in reader may use the server's own model, and schedule work on it. */
@Serializable data class LocalModelStatus(val enabled: Boolean = false, val ready: Boolean = false, val model: String? = null,
                                          val reason: String? = null, val canSchedule: Boolean = false)
