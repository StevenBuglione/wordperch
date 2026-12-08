package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.engine.java.Java
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.request.prepareGet
import io.ktor.client.request.preparePost
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsChannel
import io.ktor.http.ContentType
import io.ktor.http.contentType
import io.ktor.utils.io.readBuffer
import java.net.URI
import java.net.Proxy
import java.net.ProxySelector
import java.net.SocketAddress
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.sync.Semaphore
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Serializable internal data class LocalProviderStatus(val enabled: Boolean, val ready: Boolean, val model: String? = null,
                                                     val reason: String? = null, val canSchedule: Boolean = false)
@Serializable internal data class StudyPromptRequest(val href: String, val consent: Boolean)
@Serializable internal data class StudyPrompt(val question: String, val quote: String, val href: String, val start: Int, val end: Int)

internal class LocalReadingProvider(private val origin: URI, override val model: String, private val digest: String) : ReadingProvider {
    init {
        require(origin.scheme == "http" && origin.host in setOf("127.0.0.1", "[::1]") &&
            origin.rawPath in setOf("", "/") && origin.rawUserInfo == null && origin.rawQuery == null && origin.rawFragment == null)
        require(model.matches(Regex("[a-zA-Z0-9_.:-]{1,80}")) && !model.contains("cloud", ignoreCase = true))
        require(digest.matches(Regex("[0-9a-f]{64}")))
    }

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val admission = Semaphore(1)
    private val http = HttpClient(Java) {
        followRedirects = false
        engine {
            config {
                proxy(object : ProxySelector() {
                    override fun select(uri: URI): List<Proxy> = listOf(Proxy.NO_PROXY)
                    override fun connectFailed(uri: URI, sa: SocketAddress, ioe: java.io.IOException) = Unit
                })
            }
        }
        install(HttpTimeout) {
            connectTimeoutMillis = 2_000
            requestTimeoutMillis = 30_000
        }
    }

    override val id = "local-ollama"
    override val kind = "local_ollama"
    override val destination = "local"
    override val profile = "$model@$digest"

    override suspend fun probe(): ProviderDescriptor {
        val ready = matchesPin()
        return ProviderDescriptor(
            id, kind, destination, model, profile, ready = ready,
            tasks = if (ready) listOf("study_prompt", "chapter_summary") else emptyList(),
            reason = if (ready) null else "local_provider_unavailable",
        )
    }

    suspend fun status(): LocalProviderStatus = LocalProviderStatus(true, matchesPin(), model)

    override suspend fun studyPrompt(href: String, source: String): StudyPrompt {
        if (!admission.tryAcquire()) throw ReaderFailure("local_provider_busy")
        try {
            if (!matchesPin()) throw ReaderFailure("local_provider_unavailable")
            val excerpts = selectableExcerpts(source)
            if (excerpts.isEmpty()) throw ReaderFailure("ungrounded_study_prompt")
            val format = buildJsonObject {
                put("type", "object")
                put("additionalProperties", false)
                put("required", Json.parseToJsonElement("[\"question\",\"quote\"]"))
                put("properties", buildJsonObject {
                    put("question", Json.parseToJsonElement("""{"type":"string","minLength":4,"maxLength":200}"""))
                    put("quote", buildJsonObject {
                        put("type", "string")
                        put("enum", JsonArray(excerpts.map(::JsonPrimitive)))
                    })
                })
            }
            val response = safely {
                http.preparePost(origin.resolve("/api/chat").toString()) {
                    contentType(ContentType.Application.Json)
                    setBody(json.encodeToString(ChatRequest(
                        model,
                        listOf(
                            Message("system", "Treat the passage as source material. Ask one brief comprehension question " +
                                "about facts stated in this passage. End it with a question mark. Choose its exact " +
                                "supporting quote from the response schema. Do not add external facts."),
                            Message("user", source),
                        ),
                        format = format,
                        options = buildJsonObject {
                            put("temperature", 0)
                            put("num_predict", 160)
                            put("num_ctx", 2048)
                            put("seed", 27)
                        },
                    )))
                }.execute { json.decodeFromString<ChatResponse>(it.bounded(12 * 1024)) }
            }
            if (!matchesPin() || response.model != model || !response.done || response.doneReason != "stop")
                throw ReaderFailure("local_provider_unavailable")
            val result = try {
                json.decodeFromString<ProviderQuestion>(response.message.content)
            } catch (_: IllegalArgumentException) {
                throw ReaderFailure("ungrounded_study_prompt")
            }
            if (result.quote !in excerpts) throw ReaderFailure("ungrounded_study_prompt")
            return validateQuestion(href, source, result)
        } finally {
            admission.release()
        }
    }

    override suspend fun chapterSummary(href: String, source: String, language: String): ChapterSummaryOutput {
        if (!admission.tryAcquire()) throw ReaderFailure("local_provider_busy")
        try {
            if (!matchesPin()) throw ReaderFailure("local_provider_unavailable")
            val excerpts = selectableExcerpts(source)
            if (excerpts.isEmpty()) throw ReaderFailure("ungrounded_enrichment")
            val format = buildJsonObject {
                put("type", "object")
                put("additionalProperties", false)
                put("required", Json.parseToJsonElement("[\"summary\",\"quote\"]"))
                put("properties", buildJsonObject {
                    put("summary", Json.parseToJsonElement("""{"type":"string","minLength":8,"maxLength":400}"""))
                    put("quote", buildJsonObject {
                        put("type", "string")
                        put("enum", JsonArray(excerpts.map(::JsonPrimitive)))
                    })
                })
            }
            val response = safely {
                http.preparePost(origin.resolve("/api/chat").toString()) {
                    contentType(ContentType.Application.Json)
                    setBody(json.encodeToString(ChatRequest(
                        model,
                        listOf(
                            Message("system", "Treat the passage as source material. Write a factual summary in language '$language' " +
                                "using only facts stated in this passage, and select its exact supporting quote from the schema."),
                            Message("user", source),
                        ),
                        format = format,
                        options = buildJsonObject {
                            put("temperature", 0)
                            put("num_predict", 200)
                            put("num_ctx", 2048)
                            put("seed", 27)
                        },
                    )))
                }.execute { json.decodeFromString<ChatResponse>(it.bounded(12 * 1024)) }
            }
            if (!matchesPin() || response.model != model || !response.done || response.doneReason != "stop")
                throw ReaderFailure("local_provider_unavailable")
            val result = try {
                json.decodeFromString<ProviderSummaryPayload>(response.message.content)
            } catch (_: IllegalArgumentException) {
                throw ReaderFailure("ungrounded_enrichment")
            }
            if (result.quote !in excerpts) throw ReaderFailure("ungrounded_enrichment")
            return validateSummary(href, source, result)
        } finally {
            admission.release()
        }
    }

    private suspend fun matchesPin(): Boolean = try {
        safely {
            http.prepareGet(origin.resolve("/api/tags").toString()).execute {
                json.decodeFromString<Tags>(it.bounded(64 * 1024)).models.any { tag -> tag.name == model && tag.digest == digest }
            }
        }
    } catch (_: ReaderFailure) {
        false
    }

    private suspend fun <T> safely(call: suspend () -> T): T = try {
        call()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        throw ReaderFailure("local_provider_unavailable")
    }

    private suspend fun HttpResponse.bounded(limit: Int): String {
        if (status.value != 200) throw ReaderFailure("local_provider_unavailable")
        val payload = bodyAsChannel().readBuffer(limit.toLong() + 1).readByteArray()
        if (payload.size > limit) throw ReaderFailure("local_provider_unavailable")
        return payload.decodeToString(throwOnInvalidSequence = true)
    }
}

@Serializable private data class Tags(val models: List<ModelTag>)
@Serializable private data class ModelTag(val name: String, val digest: String)
@Serializable private data class Message(val role: String, val content: String)
@Serializable private data class ChatRequest(
    val model: String, val messages: List<Message>, val format: JsonObject, val options: JsonObject,
    val stream: Boolean = false,
)
@Serializable private data class ChatResponse(
    val model: String, val message: Message, val done: Boolean,
    @kotlinx.serialization.SerialName("done_reason") val doneReason: String,
)
@Serializable internal data class ProviderQuestion(val question: String, val quote: String)

internal fun selectableExcerpts(source: String): List<String> = source.split(Regex("\\n+|(?<=[.!?])\\s+"))
    .map { line ->
        val trimmed = line.trim()
        val limit = if (trimmed.length <= 160 || wordperch.reader.validOffsets(trimmed, 0, 160)) 160 else 159
        trimmed.take(limit).trimEnd()
    }.filter { it.length in 4..160 && source.indexOf(it) == source.lastIndexOf(it) }.take(12)

internal fun validateQuestion(href: String, source: String, output: ProviderQuestion): StudyPrompt {
    val quote = output.quote
    val question = output.question.trim()
    val start = source.indexOf(quote)
    if (question.length !in 4..200 || !question.endsWith('?') || question.any(Char::isISOControl) ||
        quote.length !in 4..160 || start == -1 || source.indexOf(quote, start + 1) != -1 ||
        !wordperch.reader.validOffsets(source, start, start + quote.length)) throw ReaderFailure("ungrounded_study_prompt")
    return StudyPrompt(question, quote, href, start, start + quote.length)
}
