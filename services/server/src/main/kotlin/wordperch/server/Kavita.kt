package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.engine.java.Java
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.prepareGet
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsChannel
import io.ktor.http.ContentType
import io.ktor.http.contentType
import io.ktor.utils.io.readBuffer
import io.ktor.utils.io.readAvailable
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.net.UnknownHostException
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLException

internal class Kavita(private val base: URI, trust: SSLContext? = null) : AutoCloseable {
    private val json = Json { ignoreUnknownKeys = true }
    private val http = HttpClient(Java) {
        if (trust != null) engine { config { sslContext(trust) } }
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
        it.creation()
        if (it.kavitaVersion.removePrefix("v") != "0.9.1.4") throw KavitaFailure("upstream_version")
    }

    suspend fun installation(key: String): String = response<KavitaInstallation> {
        http.get(endpoint("Server/server-info-slim")) { header("x-api-key", key) }
    }.installId.takeIf { it.matches(Regex("[A-Za-z0-9_-]{4,128}")) } ?: throw KavitaFailure("upstream_contract")

    suspend fun libraries(key: String): List<KavitaLibrary> = response {
        http.get(endpoint("Library/libraries")) { header("x-api-key", key) }
    }

    suspend fun series(key: String, page: Int, size: Int): KavitaPage {
        var pagination: String? = null
        val rows = response<List<KavitaSeries>> {
            http.post(endpoint("Series/v2")) {
                header("x-api-key", key)
                parameter("PageNumber", page)
                parameter("PageSize", size)
                contentType(ContentType.Application.Json)
                setBody("""{"statements":[],"entityType":0}""")
            }.also { pagination = it.headers["Pagination"] }
        }
        val last = try {
            pagination?.let { json.decodeFromString<KavitaPagination>(it).totalPages }
        } catch (_: SerializationException) {
            throw KavitaFailure("upstream_contract")
        }
        return KavitaPage(rows, last?.let { page < it } ?: (rows.size == size))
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

    suspend fun chapters(key: String, seriesId: Int): List<Int> = response<List<KavitaVolume>> {
        http.get(endpoint("Series/volumes")) {
            header("x-api-key", key)
            parameter("seriesId", seriesId)
        }
    }.flatMap { volume -> volume.chapters.map { it.id } }.distinct()

    suspend fun acquire(key: String, chapterId: Int, path: Path): String {
        try {
            return http.prepareGet(endpoint("Download/chapter")) {
                header("x-api-key", key)
                parameter("chapterId", chapterId)
            }.execute { response ->
                when (response.status.value) {
                    200 -> Unit
                    401, 403 -> throw ReaderFailure("download_denied")
                    404 -> throw ReaderFailure("book_not_found")
                    else -> throw KavitaFailure("upstream_unavailable")
                }
                val digest = MessageDigest.getInstance("SHA-256")
                withContext(Dispatchers.IO) {
                    val input = response.bodyAsChannel()
                    val buffer = ByteArray(32 * 1024)
                    var total = 0L
                    Files.newOutputStream(path).use { out ->
                        while (true) {
                            val count = input.readAvailable(buffer, 0, buffer.size)
                            if (count == -1) break
                            total += count
                            if (total > MAX_EPUB_BYTES) throw ReaderFailure("epub_size_limit")
                            digest.update(buffer, 0, count)
                            out.write(buffer, 0, count)
                        }
                    }
                    val expected = response.headers["Content-Length"]?.toLongOrNull()
                    if (total == 0L || expected != null && expected != total) throw ReaderFailure("incomplete_epub")
                }
                digest.digest().toHexString()
            }
        } catch (error: CancellationException) {
            throw error
        } catch (error: ReaderFailure) {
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
        } catch (error: Exception) {
            if (generateSequence<Throwable>(error) { it.cause }.any { it is SSLException }) {
                throw KavitaFailure("upstream_tls_error")
            }
            if (generateSequence<Throwable>(error) { it.cause }.any { it is UnknownHostException }) {
                throw KavitaFailure("upstream_dns_error")
            }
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

@Serializable internal data class KavitaAccount(
    val id: Int, val username: String, val kavitaVersion: String, val createdUtc: String, val roles: List<String> = emptyList(),
) {
    fun canDownload(): Boolean = roles.any { it == "Download" || it == "Admin" }

    fun creation(): String {
        val instant = try {
            // The stock serializer may omit the zone on a SQLite value whose DTO field is UTC.
            DateTimeFormatter.ISO_DATE_TIME.parseBest(createdUtc, Instant::from, LocalDateTime::from).let {
                when (it) {
                    is Instant -> it
                    is LocalDateTime -> it.toInstant(ZoneOffset.UTC)
                    else -> throw KavitaFailure("upstream_contract")
                }
            }
        } catch (_: DateTimeParseException) {
            throw KavitaFailure("upstream_contract")
        }
        if (instant < Instant.EPOCH) throw KavitaFailure("upstream_contract")
        return instant.toString()
    }
}
@Serializable internal data class KavitaLibrary(val id: Int, val name: String)
@Serializable private data class KavitaInstallation(val installId: String)
@Serializable internal data class KavitaSeries(val id: Int, val libraryId: Int, val name: String)
@Serializable private data class KavitaSearch(val series: List<KavitaSearchItem>)
@Serializable private data class KavitaSearchItem(val seriesId: Int, val libraryId: Int, val name: String)

internal class KavitaFailure(val reason: String) : Exception(reason)

internal data class Cover(val type: String, val bytes: ByteArray)

@Serializable private data class KavitaVolume(val chapters: List<KavitaChapter>)
@Serializable private data class KavitaChapter(val id: Int)

internal data class KavitaPage(val rows: List<KavitaSeries>, val hasMore: Boolean)
@Serializable private data class KavitaPagination(val totalPages: Int)
