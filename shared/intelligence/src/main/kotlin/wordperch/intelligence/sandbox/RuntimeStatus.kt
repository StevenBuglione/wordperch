package wordperch.intelligence.sandbox

import java.net.URLEncoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** An agent program WordPerch can run, and the version its recipe expects. */
data class Harness(val program: String, val label: String, val version: String)

enum class HarnessState {
    /** The engine is usable and the recipe's version is installed. */
    READY,

    /** An older or newer build is installed; the owner can update it. */
    UPDATE_AVAILABLE,

    /** The engine is usable but no image for this program is on the server. */
    NOT_INSTALLED,

    /** No usable container engine, so nothing can run. */
    NEEDS_ENGINE,
}

data class HarnessStatus(val harness: Harness, val installed: String?, val state: HarnessState)

/**
 * What a settings screen may show about the agent runtime (#178): the engine, the rootful warning and each harness.
 * It holds no socket path, image id or account detail.
 */
data class RuntimeReport(
    val engine: EngineFacts?,
    val warning: String?,
    val unavailable: String?,
    val harnesses: List<HarnessStatus>,
)

/**
 * Read-only status over [EngineStatus] (#178). It only lists images; it never creates, pulls or starts anything.
 *
 * A harness image carries [PROGRAM_LABEL] (the program's name) and [VERSION_LABEL] (the program's version). The
 * recipe image builder (#177) applies both labels.
 */
object RuntimeStatus {
    const val PROGRAM_LABEL = "dev.wordperch.harness"
    const val VERSION_LABEL = "dev.wordperch.harness.version"
    private val PROGRAM = Regex("[a-z][a-z0-9-]{0,39}")

    fun report(status: EngineStatus, harnesses: List<Harness>): RuntimeReport = when (status) {
        is EngineStatus.Unavailable -> RuntimeReport(null, null, status.reason,
            harnesses.map { HarnessStatus(it, null, HarnessState.NEEDS_ENGINE) })
        is EngineStatus.Ready -> {
            val installed = runCatching { installedVersions(status.api, harnesses) }
            installed.fold(
                { versions ->
                    RuntimeReport(status.facts, status.warning, null, harnesses.map { harness ->
                        val found = versions[harness.program].orEmpty()
                        when {
                            harness.version in found -> HarnessStatus(harness, harness.version, HarnessState.READY)
                            found.isNotEmpty() -> HarnessStatus(harness, found.max(), HarnessState.UPDATE_AVAILABLE)
                            else -> HarnessStatus(harness, null, HarnessState.NOT_INSTALLED)
                        }
                    })
                },
                {
                    RuntimeReport(null, null, "The container engine did not answer",
                        harnesses.map { HarnessStatus(it, null, HarnessState.NEEDS_ENGINE) })
                },
            )
        }
    }

    /** Each program's installed versions, from the images' labels. */
    private fun installedVersions(api: EngineApi, harnesses: List<Harness>): Map<String, Set<String>> {
        val programs = harnesses.map { it.program }.filter { PROGRAM.matches(it) }.toSet()
        if (programs.isEmpty()) return emptyMap()
        val filters = buildJsonObject { put("label", buildJsonArray { add(JsonPrimitive(PROGRAM_LABEL)) }) }
        val query = URLEncoder.encode(Json.encodeToString(JsonElement.serializer(), filters), Charsets.UTF_8)
        val images = api.json("GET", "/images/json?filters=$query", timeoutSeconds = 15).jsonArray
        val found = mutableMapOf<String, MutableSet<String>>()
        for (image in images) {
            val labels = runCatching { image.jsonObject["Labels"]!!.jsonObject }.getOrNull() ?: continue
            val program = labels[PROGRAM_LABEL]?.jsonPrimitive?.contentOrNull ?: continue
            val version = labels[VERSION_LABEL]?.jsonPrimitive?.contentOrNull?.take(40) ?: continue
            if (program in programs) found.getOrPut(program) { mutableSetOf() } += version
        }
        return found
    }
}
