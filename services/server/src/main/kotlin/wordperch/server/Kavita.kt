package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.engine.cio.CIO
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsChannel
import io.ktor.http.ContentType
import io.ktor.http.contentType
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import java.net.URI

internal class Kavita(private val base: URI) : AutoCloseable {
    private val json = Json { ignoreUnknownKeys = true }
    private val http = HttpClient(CIO) {
        followRedirects = false
        install(HttpTimeout) {
            connectTimeoutMillis = 3_000
            requestTimeoutMillis = 8_000
        }
    }

    suspend fun account(key: String): KavitaAccount = response<KavitaAccount> {
        http.get(endpoint("Account")) { header("x-api-key", key) }
    }.also {
        if (it.id <= 0 || it.username.isBlank()) throw KavitaFailure("upstream_contract")
        if (it.kavitaVersion.removePrefix("v") != "0.9.1.4") throw KavitaFailure("upstream_version")
    }

    suspend fun libraries(key: String): List<KavitaLibrary> = response {
        http.get(endpoint("Library/libraries")) { header("x-api-key", key) }
    }

    suspend fun series(key: String, page: Int, size: Int): List<KavitaSeries> = response {
        http.post(endpoint("Series/v2")) {
            header("x-api-key", key)
            parameter("PageNumber", page)
            parameter("PageSize", size)
            contentType(ContentType.Application.Json)
            setBody("""{"statements":[],"entityType":0}""")
        }
    }

    suspend fun search(key: String, query: String): List<KavitaSeries> = response<KavitaSearch> {
        http.get(endpoint("Search/search")) {
            header("x-api-key", key)
            parameter("queryString", query)
            parameter("includeChapterAndFiles", false)
        }
    }.series.map { KavitaSeries(it.seriesId, it.libraryId, it.name) }

    suspend fun detail(key: String, id: Int): KavitaSeries = response {
        http.get(endpoint("Series/$id")) { header("x-api-key", key) }
    }

    suspend fun cover(key: String, id: Int): Cover {
        try {
            val response = http.get(endpoint("Image/series-cover")) {
                header("x-api-key", key)
                parameter("seriesId", id)
            }
            when (response.status.value) {
                200 -> Unit
                401 -> throw KavitaFailure("upstream_key_rejected")
                403, 404 -> throw KavitaFailure("upstream_not_found")
                else -> throw KavitaFailure("upstream_unavailable")
            }
            val type = response.headers["Content-Type"]?.substringBefore(';')
            if (type !in setOf("image/jpeg", "image/png", "image/webp", "image/gif")) throw KavitaFailure("upstream_not_found")
            val bytes = response.bodyAsChannel().readBuffer(2_097_153L).readByteArray()
            if (bytes.isEmpty() || bytes.size > 2_097_152) throw KavitaFailure("upstream_not_found")
            return Cover(requireNotNull(type), bytes)
        } catch (error: CancellationException) {
            throw error
        } catch (error: KavitaFailure) {
            throw error
        } catch (_: Exception) {
            throw KavitaFailure("upstream_unavailable")
        }
    }

    private fun endpoint(route: String): String = "${base.toASCIIString().trimEnd('/')}/api/$route"

    private suspend inline fun <reified T> response(get: () -> HttpResponse): T {
        try {
            val response = get()
            when (response.status.value) {
                200 -> Unit
                401 -> throw KavitaFailure("upstream_key_rejected")
                403 -> throw KavitaFailure("upstream_access_denied")
                404 -> throw KavitaFailure("upstream_not_found")
                in 300..399 -> throw KavitaFailure("upstream_redirect_denied")
                else -> throw KavitaFailure("upstream_unavailable")
            }
            val data = response.bodyAsChannel().readBuffer(1_048_577L).readByteArray()
            if (data.size > 1_048_576) throw KavitaFailure("upstream_contract")
            return json.decodeFromString<T>(data.decodeToString(throwOnInvalidSequence = true))
        } catch (error: CancellationException) {
            throw error
        } catch (error: KavitaFailure) {
            throw error
        } catch (_: SerializationException) {
            throw KavitaFailure("upstream_contract")
        } catch (_: Exception) {
            throw KavitaFailure("upstream_unavailable")
        }
    }

    override fun close() = http.close()

    companion object {
        fun parse(value: String, allowPrivateHttp: Boolean): URI {
            val candidate = URI(value.trim().trimEnd('/'))
            require(candidate.host != null && candidate.rawUserInfo == null &&
                candidate.rawQuery == null && candidate.rawFragment == null &&
                candidate.port in -1..65535 && candidate.normalize() == candidate &&
                !candidate.rawPath.contains('%') &&
                (candidate.scheme == "https" || allowPrivateHttp && candidate.scheme == "http")) {
                "Set a valid Kavita base URL, including any deployment subpath."
            }
            return candidate
        }
    }
}

@Serializable internal data class KavitaAccount(val id: Int, val username: String, val kavitaVersion: String)
@Serializable internal data class KavitaLibrary(val id: Int, val name: String)
@Serializable internal data class KavitaSeries(val id: Int, val libraryId: Int, val name: String)
@Serializable private data class KavitaSearch(val series: List<KavitaSearchItem>)
@Serializable private data class KavitaSearchItem(val seriesId: Int, val libraryId: Int, val name: String)

internal class KavitaFailure(val reason: String) : Exception(reason)

internal data class Cover(val type: String, val bytes: ByteArray)
