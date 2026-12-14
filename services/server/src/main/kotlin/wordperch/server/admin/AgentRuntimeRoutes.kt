package wordperch.server.admin

import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.http.HttpStatusCode
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.Harness
import wordperch.intelligence.sandbox.HarnessState
import wordperch.intelligence.sandbox.RuntimeReport
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.server.ServerContext
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.intelligence.sandbox.EgressState
import wordperch.server.providers.AgentEgress
import wordperch.server.providers.AgentImages
import wordperch.server.providers.AgentRuns
import wordperch.server.providers.ClaudeProvider

/** The container engine WordPerch found. No socket path, image id or account detail. */
@Serializable internal data class ContainerEngine(val kind: String, val version: String, val rootless: Boolean, val virtualMachine: Boolean)

/** The last update check of one program: `updated`, `unchanged`, `failed` or `waiting_for_idle`, and why it failed. */
@Serializable internal data class HarnessCheck(val at: Long, val outcome: String, val reasons: List<String> = emptyList())

/** One agent program: the version its recipe expects, the version installed, and `ready`, `update_available`, `not_installed` or `needs_engine`. */
@Serializable internal data class HarnessReadiness(
    val id: String, val label: String, val version: String, val installed: String?, val state: String,
    val lastCheck: HarnessCheck? = null,
    /** The image it runs now, and the one kept for rollback (#177). Only with an engine. */
    val image: AgentImageView? = null,
    val previous: AgentImageView? = null,
    /** Its last runs, newest first (#175). */
    val runs: List<AgentRunView> = emptyList(),
)

/**
 * One run of an agent program (#175): `status`, `sign_in`, `sign_out`, `explain` or `other`; when it started (epoch
 * seconds) and how long it took; `running`, `completed`, `failed`, `stopped` or `refused`, and why. Never a reader.
 */
@Serializable internal data class AgentRunView(val kind: String, val startedAt: Long, val seconds: Long?, val outcome: String, val reason: String?)

/**
 * One agent image (#177): its content-addressed ID, the program version and recipe revision it was built from, the
 * program's SHA-256, and whether the engine's image still matches that record. Recorded facts are null for an image
 * built before WordPerch kept them.
 */
@Serializable internal data class AgentImageView(
    val digest: String, val version: String?, val revision: String?, val programSha256: String?, val verified: Boolean,
)

internal fun agentImageView(report: wordperch.intelligence.sandbox.ImageReport) =
    AgentImageView(report.image, report.facts?.version, report.facts?.revision, report.facts?.sha256, report.verified)

@Serializable internal data class RolledBack(val status: String, val image: String)
@Serializable internal data class RollbackRefused(val code: String, val message: String)

/** One request a proxy refused: when, the method, host and port it asked for, and why. Never content. */
@Serializable internal data class EgressRefusalView(val at: String?, val method: String?, val host: String?, val port: String?, val reason: String?)

/**
 * One provider's egress proxy (#176): `stopped` (no agent has needed it yet), `running`, `restarting` or `failed`,
 * the hosts it admits, whether open web access is on, how often the server restarted it and why, its request
 * counts and the most recent refusals.
 */
@Serializable internal data class EgressView(
    val provider: String, val label: String, val state: String, val hosts: List<String>, val openWeb: Boolean,
    val since: Long?, val restarts: Int, val problem: String?, val admitted: Long, val refused: Long,
    val refusals: List<EgressRefusalView>,
)

/** The agent runtime as the owner's AI page shows it (#178). */
@Serializable internal data class AgentRuntimeStatus(
    val engine: ContainerEngine?,
    /** Set when the engine runs as root. */
    val warning: String?,
    /** Why no engine can be used, when none can. */
    val unavailable: String?,
    val harnesses: List<HarnessReadiness>,
    /** `daily` (checked once a day, updated only while idle) or `manual`. */
    val updates: String = "daily",
    /** Each agent program's egress proxy (#176). */
    val egress: List<EgressView> = emptyList(),
)

/**
 * Where the status comes from. The default looks for an engine at the standard sockets each time it is asked, at
 * most every few seconds; tests replace it.
 */
internal fun interface AgentRuntimeProbe {
    fun report(): RuntimeReport

    companion object {
        /** The agent programs WordPerch itself supplies recipes for (#88: only WordPerch supplies them in 1.0). */
        val harnesses: List<Harness> get() = listOfNotNull(
            ClaudeProvider.DECLARATION.let { d -> d.recipe?.let { Harness(it.program, d.label, it.version) } },
        )

        fun system(env: Map<String, String> = System.getenv(), harnesses: () -> List<Harness> = { this.harnesses }): AgentRuntimeProbe {
            var cached: Pair<Long, RuntimeReport>? = null
            return AgentRuntimeProbe {
                synchronized(this) {
                    val now = System.nanoTime()
                    cached?.takeIf { now - it.first < 10_000_000_000L }?.let { return@AgentRuntimeProbe it.second }
                    // The standard places for this system: Linux sockets, or the Mac's and Windows' per-user engines (#179).
                    val places = EngineDiscovery.standard(env = { name -> env[name]?.takeIf { it.isNotBlank() } })
                    // A rootful engine is reported with its warning; whether agents may use it is the runtime's call.
                    val status: EngineStatus = runCatching { EngineDiscovery.detect(places, allowRootful = true) }
                        .getOrElse { EngineStatus.Unavailable(EngineDiscovery.NONE) }
                    RuntimeStatus.report(status, harnesses()).also { cached = now to it }
                }
            }
        }
    }
}

internal fun egressView(label: String, state: EgressState) = EgressView(
    provider = state.provider, label = label, state = state.status.name.lowercase(), hosts = state.hosts,
    openWeb = state.openWeb, since = state.since?.epochSecond, restarts = state.restarts, problem = state.problem,
    admitted = state.admitted, refused = state.refused,
    refusals = state.refusals.map { EgressRefusalView(it.time, it.method, it.host, it.port, it.reason) },
)

internal fun RuntimeReport.view(
    images: AgentImages = AgentImages.none(),
    egress: AgentEgress = AgentEgress.none(),
    built: Map<String, wordperch.intelligence.sandbox.ProgramImages> = if (engine == null) emptyMap() else images.images(),
    runs: AgentRuns = AgentRuns(),
) = AgentRuntimeStatus(
    engine = engine?.let { ContainerEngine(if (it.kind == EngineKind.PODMAN) "podman" else "docker", it.version, it.rootless, it.virtualMachine) },
    warning = warning,
    unavailable = unavailable,
    harnesses = harnesses.map {
        HarnessReadiness(it.harness.program, it.harness.label, it.harness.version, it.installed, when (it.state) {
            HarnessState.READY -> "ready"
            HarnessState.UPDATE_AVAILABLE -> "update_available"
            HarnessState.NOT_INSTALLED -> "not_installed"
            HarnessState.NEEDS_ENGINE -> "needs_engine"
        }, images.last()[it.harness.program]?.let { check ->
            HarnessCheck(check.at.epochSecond, check.outcome.name.lowercase(), check.reasons)
        }, built[it.harness.program]?.current?.let(::agentImageView), built[it.harness.program]?.previous?.let(::agentImageView),
            runs.last(it.harness.program).map { run -> AgentRunView(run.kind, run.startedAt.epochSecond, run.seconds, run.outcome, run.reason) })
    },
    updates = images.schedule,
    egress = if (engine == null) emptyList() else egress.states().map { (label, state) -> egressView(label, state) },
)

/** The container engine and the agent programs, for the server's owner only. */
internal fun Route.agentRuntimeRoutes(ctx: ServerContext) {
    get("/api/v2/admin/agent-runtime") {
        call.owner(ctx) ?: return@get
        val report = withContext(Dispatchers.IO) { ctx.agentRuntime.report() }
        call.privateResponse()
        val view = withContext(Dispatchers.IO) { report.view(ctx.agentImages, ctx.agentEgress, runs = ctx.agentRuns) }
        call.respond(view)
    }
    // The owner's manual update: check now, build if the recipe changed, qualify, and switch only while idle.
    post("/api/v2/admin/agent-runtime/{program}/update") {
        call.owner(ctx) ?: return@post
        call.privateResponse()
        val program = call.parameters["program"].orEmpty()
        if (!Regex("[a-z][a-z0-9-]{0,31}").matches(program) || !ctx.agentImages.request(program))
            return@post call.error(HttpStatusCode.NotFound, "harness_not_found")
        call.respond(HttpStatusCode.Accepted, mapOf("status" to "checking"))
    }
    // The owner's rollback to the image kept from the last update, checked against its build record first (#177).
    post("/api/v2/admin/agent-runtime/{program}/rollback") {
        call.owner(ctx) ?: return@post
        call.privateResponse()
        val program = call.parameters["program"].orEmpty()
        if (!Regex("[a-z][a-z0-9-]{0,31}").matches(program)) return@post call.error(HttpStatusCode.NotFound, "harness_not_found")
        val image = try {
            withContext(Dispatchers.IO) { ctx.agentImages.rollback(program) }
        } catch (refused: wordperch.intelligence.sandbox.SandboxRefused) {
            return@post call.respond(HttpStatusCode.Conflict, RollbackRefused("rollback_unavailable", refused.message ?: "Nothing to roll back to"))
        } ?: return@post call.error(HttpStatusCode.NotFound, "harness_not_found")
        call.respond(RolledBack("rolled_back", image))
    }
}
