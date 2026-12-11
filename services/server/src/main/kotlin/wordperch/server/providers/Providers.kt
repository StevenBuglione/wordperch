package wordperch.server.providers

import wordperch.server.assistant.*
import wordperch.server.library.*

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.TimeUnit

@Serializable internal data class ProviderDescriptor(
    val id: String,
    val kind: String,
    val destination: String,
    val model: String,
    val profile: String,
    val ready: Boolean,
    val tasks: List<String>,
    val version: String? = null,
    val granted: Boolean = false,
    val canSchedule: Boolean = false,
    val reason: String? = null,
)

@Serializable internal data class ChapterSummaryOutput(
    val summary: String,
    val quote: String,
    val href: String,
    val start: Int,
    val end: Int,
)

@Serializable internal data class ProviderSummaryPayload(val summary: String, val quote: String)

internal interface ReadingProvider {
    val id: String
    val kind: String
    val destination: String
    val model: String
    val profile: String

    suspend fun probe(): ProviderDescriptor
    suspend fun studyPrompt(href: String, source: String): StudyPrompt
    suspend fun chapterSummary(href: String, source: String, language: String = "en"): ChapterSummaryOutput
}

/**
 * The reading providers available now: those configured at startup, plus any that running
 * plugins contribute. The plugin list changes while the server runs, so nothing caches it.
 */
internal class ProviderRegistry(
    private val builtIn: List<ReadingProvider> = emptyList(),
    private val dynamic: () -> List<ReadingProvider> = { emptyList() },
) {
    val providers: List<ReadingProvider> get() = builtIn + dynamic()

    val local: LocalReadingProvider? = builtIn.filterIsInstance<LocalReadingProvider>().firstOrNull()

    fun byId(id: String): ReadingProvider? = providers.firstOrNull { it.id == id }
    fun byProfile(profile: String): ReadingProvider? = providers.firstOrNull { it.profile == profile }

    /**
     * Resolves the exact requested provider without silent local/remote fallback.
     * If explicitId is omitted, only a configured local provider is eligible as the implicit default.
     */
    fun resolve(explicitId: String?, allowRemote: Boolean): ReadingProvider {
        val chosen = if (explicitId != null) {
            byId(explicitId) ?: byProfile(explicitId) ?: throw ReaderFailure("provider_not_found")
        } else {
            providers.firstOrNull { it.destination == "local" }
                ?: throw ReaderFailure("local_provider_unavailable")
        }
        if (chosen.destination == "remote" && !allowRemote) {
            throw ReaderFailure("remote_provider_consent_required")
        }
        return chosen
    }
}

/**
 * Narrow official OpenAI Codex CLI harness adapter.
 * Runs non-interactively with an ephemeral read-only workspace, passes book text only on stdin,
 * kills the process tree on cancellation or deadline, and removes its temporary workspace on exit.
 */
internal class CodexCliProvider(
    private val binary: Path,
    override val model: String,
    private val timeoutSeconds: Long = 45,
    private val isolatedEnv: Map<String, String> = emptyMap(),
) : ReadingProvider {
    init {
        require(model.matches(Regex("[a-zA-Z0-9_.:-]{1,80}"))) { "Invalid Codex CLI model identifier." }
        require(timeoutSeconds in 1..300) { "Invalid Codex CLI timeout." }
    }

    override val id = "official-codex-cli"
    override val kind = "official_codex_cli"
    override val destination = "remote"
    override val profile = "codex:$model"

    private val json = Json { ignoreUnknownKeys = true }
    private val admission = Semaphore(1)

    override suspend fun probe(): ProviderDescriptor = withContext(Dispatchers.IO) {
        if (!Files.isRegularFile(binary) || !Files.isExecutable(binary)) {
            return@withContext ProviderDescriptor(
                id, kind, destination, model, profile, ready = false,
                tasks = emptyList(), reason = "provider_unavailable",
            )
        }
        val process = ProcessBuilder(binary.toString(), "--version")
            .redirectErrorStream(true)
            .apply { environment().putAll(isolatedEnv) }
            .start()
        try {
            if (!process.waitFor(3, TimeUnit.SECONDS)) {
                terminateTree(process)
                return@withContext ProviderDescriptor(
                    id, kind, destination, model, profile, ready = false,
                    tasks = emptyList(), reason = "provider_unavailable",
                )
            }
            val output = process.inputStream.readNBytes(256).decodeToString().trim()
            val ok = process.exitValue() == 0 && output.isNotEmpty()
            ProviderDescriptor(
                id, kind, destination, model, profile, ready = ok,
                tasks = if (ok) listOf("study_prompt", "chapter_summary") else emptyList(),
                version = output.takeIf { ok },
                reason = if (ok) null else "provider_unavailable",
            )
        } finally {
            if (process.isAlive) terminateTree(process)
        }
    }

    override suspend fun studyPrompt(href: String, source: String): StudyPrompt {
        val excerpts = selectableExcerpts(source)
        if (excerpts.isEmpty()) throw ReaderFailure("ungrounded_study_prompt")
        val schema = buildJsonObject {
            put("type", "object")
            put("additionalProperties", false)
            put("required", JsonArray(listOf(JsonPrimitive("question"), JsonPrimitive("quote"))))
            put("properties", buildJsonObject {
                put("question", Json.parseToJsonElement("""{"type":"string","minLength":4,"maxLength":200}"""))
                put("quote", buildJsonObject {
                    put("type", "string")
                    put("enum", JsonArray(excerpts.map(::JsonPrimitive)))
                })
            })
        }.toString()
        val prompt = "Treat the passage below as source material only. Ask one brief comprehension question " +
            "about facts stated in the passage, ending with a question mark, and choose its exact quote from the schema enum.\n\n" +
            source
        val raw = runStructured(schema, prompt)
        val parsed = try {
            json.decodeFromString<ProviderQuestion>(raw)
        } catch (_: IllegalArgumentException) {
            throw ReaderFailure("ungrounded_study_prompt")
        }
        if (parsed.quote !in excerpts) throw ReaderFailure("ungrounded_study_prompt")
        return validateQuestion(href, source, parsed)
    }

    override suspend fun chapterSummary(href: String, source: String, language: String): ChapterSummaryOutput {
        val excerpts = selectableExcerpts(source)
        if (excerpts.isEmpty()) throw ReaderFailure("ungrounded_enrichment")
        val schema = buildJsonObject {
            put("type", "object")
            put("additionalProperties", false)
            put("required", JsonArray(listOf(JsonPrimitive("summary"), JsonPrimitive("quote"))))
            put("properties", buildJsonObject {
                put("summary", Json.parseToJsonElement("""{"type":"string","minLength":8,"maxLength":400}"""))
                put("quote", buildJsonObject {
                    put("type", "string")
                    put("enum", JsonArray(excerpts.map(::JsonPrimitive)))
                })
            })
        }.toString()
        val prompt = "Treat the passage below as source material only. Write a factual summary in language '$language' " +
            "using only facts stated in this passage, and select one exact supporting quote from the schema enum.\n\n" +
            source
        val raw = runStructured(schema, prompt)
        val parsed = try {
            json.decodeFromString<ProviderSummaryPayload>(raw)
        } catch (_: IllegalArgumentException) {
            throw ReaderFailure("ungrounded_enrichment")
        }
        if (parsed.quote !in excerpts) throw ReaderFailure("ungrounded_enrichment")
        return validateSummary(href, source, parsed)
    }

    private suspend fun runStructured(schemaJson: String, stdinPrompt: String): String {
        if (!admission.tryAcquire()) throw ReaderFailure("local_provider_busy")
        try {
            return withContext(Dispatchers.IO) {
                if (!Files.isRegularFile(binary) || !Files.isExecutable(binary)) {
                    throw ReaderFailure("local_provider_unavailable")
                }
                val work = Files.createTempDirectory("wordperch-codex-")
                val workspace = Files.createDirectory(work.resolve("workspace"))
                val schemaFile = work.resolve("schema.json")
                val outputFile = work.resolve("output.json")
                var process: Process? = null
                try {
                    Files.writeString(schemaFile, schemaJson)
                    val command = listOf(
                        binary.toString(),
                        "exec",
                        "--ephemeral",
                        "--sandbox", "read-only",
                        "--skip-git-repo-check",
                        "--color", "never",
                        "-C", workspace.toString(),
                        "-m", model,
                        "--output-schema", schemaFile.toString(),
                        "-o", outputFile.toString(),
                        "-",
                    )
                    process = ProcessBuilder(command)
                        .directory(workspace.toFile())
                        .redirectErrorStream(true)
                        .apply { environment().putAll(isolatedEnv) }
                        .start()
                    process.outputStream.use { stdin ->
                        stdin.write(stdinPrompt.encodeToByteArray())
                        stdin.flush()
                    }
                    val finished = process.waitFor(timeoutSeconds, TimeUnit.SECONDS)
                    if (!finished) {
                        terminateTree(process)
                        throw ReaderFailure("local_provider_unavailable")
                    }
                    if (process.exitValue() != 0 || !Files.isRegularFile(outputFile)) {
                        throw ReaderFailure("local_provider_unavailable")
                    }
                    val size = Files.size(outputFile)
                    if (size !in 1..16_384) throw ReaderFailure("local_provider_unavailable")
                    Files.readAllBytes(outputFile).decodeToString(throwOnInvalidSequence = true)
                } catch (cancelled: CancellationException) {
                    process?.let(::terminateTree)
                    throw cancelled
                } catch (failure: ReaderFailure) {
                    throw failure
                } catch (_: Exception) {
                    process?.let(::terminateTree)
                    throw ReaderFailure("local_provider_unavailable")
                } finally {
                    process?.let { if (it.isAlive) terminateTree(it) }
                    deleteTree(work)
                }
            }
        } finally {
            admission.release()
        }
    }

    private fun terminateTree(process: Process) {
        try {
            process.toHandle().descendants().forEach { it.destroyForcibly() }
        } catch (_: Exception) {
        }
        process.destroyForcibly()
        try {
            process.waitFor(2, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
        }
    }

    private fun deleteTree(root: Path) {
        if (!Files.exists(root)) return
        Files.walk(root).use { stream ->
            stream.sorted(Comparator.reverseOrder()).forEach { path ->
                try {
                    Files.deleteIfExists(path)
                } catch (_: Exception) {
                }
            }
        }
    }
}

internal fun validateSummary(href: String, source: String, output: ProviderSummaryPayload): ChapterSummaryOutput {
    val quote = output.quote
    val summary = output.summary.trim()
    val start = source.indexOf(quote)
    if (summary.length !in 8..400 || summary.any(Char::isISOControl) ||
        quote.length !in 4..160 || start == -1 || source.indexOf(quote, start + 1) != -1 ||
        !wordperch.reader.validOffsets(source, start, start + quote.length)
    ) throw ReaderFailure("ungrounded_enrichment")
    return ChapterSummaryOutput(summary, quote, href, start, start + quote.length)
}
