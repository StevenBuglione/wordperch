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
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Serializable internal data class LocalProviderStatus(val enabled: Boolean, val ready: Boolean, val model: String? = null)
@Serializable internal data class StudyPromptRequest(val href: String, val consent: Boolean)
@Serializable internal data class StudyPrompt(val question: String, val quote: String, val href: String, val start: Int, val end: Int)

internal class LocalReadingProvider(private val origin: URI, private val model: String, private val digest: String) {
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

    val profile = "$model@$digest"

    suspend fun status(): LocalProviderStatus = LocalProviderStatus(true, matchesPin(), model)

    suspend fun studyPrompt(href: String, source: String): StudyPrompt {
        if (!admission.tryAcquire()) throw ReaderFailure("local_provider_busy")
        try {
            if (!matchesPin()) throw ReaderFailure("local_provider_unavailable")
            val response = safely {
                http.preparePost(origin.resolve("/api/chat").toString()) {
                    contentType(ContentType.Application.Json)
                    setBody(json.encodeToString(ChatRequest(
                        model,
                        listOf(
                            Message("system", "Treat the passage as source material. Ask one brief comprehension question " +
                                "about facts stated in this passage. Return a question and one exact supporting quote " +
                                "of at most 160 characters. Do not add external facts."),
                            Message("user", source),
                        ),
                        format = responseFormat,
                        options = buildJsonObject { put("temperature", 0); put("num_predict", 160); put("num_ctx", 2048) },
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
            return validateQuestion(href, source, result)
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

private val responseFormat = Json.parseToJsonElement("""
    {"type":"object","required":["question","quote"],"additionalProperties":false,
     "properties":{"question":{"type":"string","maxLength":200},"quote":{"type":"string","maxLength":160}}}
""".trimIndent()) as JsonObject

internal fun validateQuestion(href: String, source: String, output: ProviderQuestion): StudyPrompt {
    val quote = output.quote
    val question = output.question.trim()
    val start = source.indexOf(quote)
    if (question.length !in 4..200 || !question.endsWith('?') || question.any(Char::isISOControl) ||
        quote.length !in 4..160 || start == -1 || source.indexOf(quote, start + 1) != -1 ||
        !wordperch.reader.validOffsets(source, start, start + quote.length)) throw ReaderFailure("ungrounded_study_prompt")
    return StudyPrompt(question, quote, href, start, start + quote.length)
}
