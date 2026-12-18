package wordperch.server.frontdoor

import java.util.UUID

/*
 * What the Rust front door (#259, M3 #263) passes to this server when it runs it as its child on a loopback port. Each
 * part is off unless its environment variable is set, so a server started on its own behaves as before. See
 * docs/v2.0/platform/rust-server-shared-state.md, "Recommended order and hooks".
 */

/**
 * The ID that marks this server's lease rows as live (S10): shared reading, the reading evidence writer and voice
 * bookmark turns. A row with another ID counts as left by a dead process. Behind the front door both processes use the
 * one the front door made for this start (`WORDPERCH_BOOT_ID`), so neither takes the other's live leases for dead
 * ones; on its own, the server makes a random one each start.
 */
internal object BootId {
    const val VARIABLE = "WORDPERCH_BOOT_ID"
    private val valid = Regex("[A-Za-z0-9_-]{16,128}")

    /** The ID [env] sets, or a random one. A set value that isn't 16 to 128 of `A-Z a-z 0-9 _ -` refuses to start. */
    fun resolve(env: Map<String, String>): String {
        val set = env[VARIABLE] ?: return UUID.randomUUID().toString()
        require(valid.matches(set)) { "$VARIABLE must be 16 to 128 letters, digits, '_' or '-'." }
        return set
    }

    /** This process's boot ID; every lease owner takes it from here. */
    val current: String by lazy { resolve(System.getenv()) }
}

/** The background work a single process must run (S3, S7, S14 to S17, S20, S25, N5-1), by the name `WORDPERCH_KOTLIN_OFF` uses. */
internal enum class KotlinRunner(val id: String) {
    /** The one-minute check of identity-provider sign-ins, which spends rotated refresh tokens (S3). */
    PROVIDER_SESSIONS("provider-sessions"),
    /** Catalogue syncs, started by readers' requests or run from the job queue (S7). */
    CATALOG_SYNC("catalog-sync"),
    /**
     * Running catalogue syncs only (S7, S14): readers' requests still queue them, and the front door runs the queued
     * `catalog_sync` jobs. This process neither claims those jobs nor puts back one left running.
     */
    CATALOG_SYNC_RUNS("catalog-sync-runs"),
    /** The job queue: putting back interrupted runs at start, and running queued jobs (S14). */
    JOBS("jobs"),
    /** The one-minute push round (S15). */
    PUSH("push"),
    /** The automation delivery round (S16). */
    AUTOMATIONS("automations"),
    /** Home editions: the hourly build and the build after the owner turns the model on (S17). */
    HOME_EDITIONS("home-editions"),
    /** The start-up sweep that marks every queued or running AI task failed (S20). */
    AI_SWEEP("ai-sweep"),
    /** The one-minute refresh of readers' device-code tokens (S25). */
    DEVICE_CODE("device-code"),
    /**
     * Putting the covers readers open on the sign-in wall (N5-1). The front door records every cover either process
     * serves, so one process writes the wall's files; this one still reads them.
     */
    SIGN_IN_WALL("sign-in-wall"),
    /**
     * Preparing books (#266): downloading originals, reading them into editions, keeping and evicting them, and
     * preparing the next book ahead. Off here, every book this process would prepare is prepared by the front door's
     * `POST /internal/prepare` ([RustPrepare]), so one process writes every edition.
     */
    ORIGINALS("originals"),
    /** Drawing a PDF's pages ahead of the reader (#150, #266): the front door runs every `pdf_pages` job. */
    PDF_PAGES_RUNS("pdf-pages-runs"),
    /**
     * Running backups the owner starts in Admin → Jobs (#150, #267): this process still queues, lists and controls
     * `backup` jobs, but never claims one or puts back one left running; the front door runs them.
     */
    BACKUP_RUNS("backup-runs"),
    /**
     * Sending readers' automations to webhooks, Readwise and Markdown folders (#267, S16): the front door sends those.
     * This process's round still sends to plugin hooks, which stay with the plugin host until M9.
     */
    AUTOMATION_SENDS("automation-sends"),
    /**
     * Every model and agent run (#268, M8): this process builds no agent runtime, egress proxy or image updates, starts
     * no model call, agent container, sign-in or voice session, and sweeps no AI task at start (as `ai-sweep`). A request
     * that still arrives here, with an API key or while the front door switches, is refused with its provider's
     * `*_unavailable` code. The front door sets it once it runs Intelligence itself (S9); until then it never does.
     */
    INTELLIGENCE_RUNS("intelligence-runs"),
    /**
     * The plugin host (#269, M9, S29): this process builds no plugin host, so it loads, watches and runs no plugin, serves
     * no plugin route, lists no plugin assistant and delivers to no plugin hook. The front door's WebAssembly host runs
     * them. It needs `automations` too, or this process's round would mark every hook "The plugin isn't running."
     */
    PLUGINS("plugins"),
}

/** Which [KotlinRunner]s this process leaves to the front door. */
internal object KotlinRunners {
    const val VARIABLE = "WORDPERCH_KOTLIN_OFF"

    /** The runners a comma-separated [value] names. An unknown name refuses to start. */
    fun parse(value: String?): Set<KotlinRunner> {
        val names = value.orEmpty().split(',').map(String::trim).filter(String::isNotEmpty)
        return names.mapTo(LinkedHashSet()) { name ->
            requireNotNull(KotlinRunner.entries.firstOrNull { it.id == name }) {
                "$VARIABLE names an unknown runner, '$name'. Known: ${KotlinRunner.entries.joinToString(", ") { it.id }}."
            }
        }
    }

    /**
     * The runners a comma-separated [value] names, checked as a whole: `plugins` without `automations` refuses to start,
     * since this process's delivery round would then find no plugin for any hook (#269).
     */
    fun resolve(value: String?): Set<KotlinRunner> = parse(value).also { off ->
        require(KotlinRunner.PLUGINS !in off || KotlinRunner.AUTOMATIONS in off) {
            "$VARIABLE names plugins without automations; the front door runs plugin hooks only with the whole round."
        }
    }

    /** The runners turned off in this process. */
    val off: Set<KotlinRunner> by lazy { resolve(System.getenv(VARIABLE)) }

    /** Whether this process builds its plugin host: not with `plugins` off (#269). */
    fun runsPlugins(off: Set<KotlinRunner>): Boolean = KotlinRunner.PLUGINS !in off

    /** Whether this process runs [runner]: true unless `WORDPERCH_KOTLIN_OFF` names it. */
    fun runs(runner: KotlinRunner): Boolean = runner !in off

    /** Whether this process runs models and agent programs: not with `intelligence-runs` off (#268). */
    fun runsIntelligence(off: Set<KotlinRunner>): Boolean = KotlinRunner.INTELLIGENCE_RUNS !in off

    /** Whether this process sweeps AI tasks at start (S20): not with `ai-sweep` off, nor with `intelligence-runs`. */
    fun sweepsAiTasks(off: Set<KotlinRunner>): Boolean = KotlinRunner.AI_SWEEP !in off && runsIntelligence(off)

    /**
     * The code a model run is refused with while `intelligence-runs` is off: its provider's own `*_unavailable`, so a
     * client says the provider isn't reachable now, as it does when the provider is down. [account] is the reader's
     * account route's id (`openrouter`, `claude`, `codex`), or null for a model this server runs itself.
     */
    fun runRefusal(account: String?): String = when (account) {
        null -> "local_provider_unavailable"
        "openrouter", "claude", "codex" -> "${account}_unavailable"
        else -> "provider_unavailable"
    }

    /**
     * The jobs another process runs when [off] is switched off here (S14), by kind: an SQL condition on a `server_job`
     * row that holds for those jobs. This process's queue records, lists and controls them, but never claims one or
     * puts back one left running, which may be the other process's run. With only the runs switched off, the front
     * door runs the syncs of the library readers sign in to, and this process still runs other libraries' syncs.
     */
    fun elsewhere(off: Set<KotlinRunner>): Map<String, String> = buildMap {
        when {
            KotlinRunner.CATALOG_SYNC in off -> put("catalog_sync", "1")
            KotlinRunner.CATALOG_SYNC_RUNS in off -> put("catalog_sync", ACTIVE_LIBRARY_SYNC)
        }
        if (KotlinRunner.PDF_PAGES_RUNS in off) put(wordperch.server.library.PDF_PAGES_JOB, "1")
        if (KotlinRunner.BACKUP_RUNS in off) put(wordperch.server.ops.BackupJobKind.ID, "1")
    }

    /** A `catalog_sync` job of the library readers sign in to: its subject is `<connection>/<principal>`. */
    const val ACTIVE_LIBRARY_SYNC =
        "EXISTS (SELECT 1 FROM library_active_source a WHERE substr(subject, 1, length(a.connection_id) + 1) = a.connection_id || '/')"
}

/** The secret `POST /internal/invalidate` requires (`WORDPERCH_INTERNAL_SECRET`); without one the route doesn't exist. */
internal object InternalSecret {
    const val VARIABLE = "WORDPERCH_INTERNAL_SECRET"

    /** The secret [env] sets, or null. One shorter than 32 or longer than 512 characters, or not visible ASCII, refuses to start. */
    fun resolve(env: Map<String, String>): String? {
        val set = env[VARIABLE] ?: return null
        require(set.length in 32..512 && set.all { it in '!'..'~' }) {
            "$VARIABLE must be 32 to 512 visible ASCII characters."
        }
        return set
    }
}

/** Checks every front door variable in [env], so a mistake stops the server before it starts. */
internal fun checkFrontDoor(env: Map<String, String>) {
    BootId.resolve(env)
    val off = KotlinRunners.resolve(env[KotlinRunners.VARIABLE])
    InternalSecret.resolve(env)
    RustPrepare.resolve(env, off)
}
