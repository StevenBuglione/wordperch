package wordperch.plugins.kavita

import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.Cover
import wordperch.plugin.api.library.LibraryFailure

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

/**
 * Kavita's REST API, for the accounts WordPerch's readers link. Pinned to Kavita 0.9.1.4: an account on any other
 * version is refused with `upstream_version`. [KavitaLibraryProvider] puts it behind the library contract.
 */
class Kavita(private val base: URI, trust: SSLContext? = null) : AutoCloseable {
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

    /**
     * Exchanges a Kavita username and password for that account's API key, once, at sign-in. The
     * password goes no further than this call: nothing stores or logs it.
     */
    suspend fun login(username: String, password: String): String {
        val user = try {
            response<KavitaLogin> {
                http.post(endpoint("Account/login")) {
                    contentType(ContentType.Application.Json)
                    setBody(json.encodeToString(KavitaLoginBody.serializer(), KavitaLoginBody(username, password)))
                }
            }
        } catch (error: KavitaFailure) {
            throw if (error.reason == "upstream_key_rejected") KavitaFailure("upstream_credentials_rejected") else error
        }
        return user.apiKey?.trim()?.takeIf { it.matches(KEY_FORMAT) } ?: throw KavitaFailure("upstream_contract")
    }

    suspend fun installation(key: String): String = response<KavitaInstallation> {
        http.get(endpoint("Server/server-info-slim")) { header("x-api-key", key) }
    }.installId.takeIf { it.matches(Regex("[A-Za-z0-9_-]{4,128}")) } ?: throw KavitaFailure("upstream_contract")

    suspend fun libraries(key: String): List<KavitaLibrary> = response {
        http.get(endpoint("Library/libraries")) { header("x-api-key", key) }
    }

    /**
     * A page of series. [filter] narrows it with one of Kavita's filter fields: the writer's person
     * ID ([KavitaFilter.Writer]) or a collection's ID ([KavitaFilter.Collection]).
     */
    suspend fun series(key: String, page: Int, size: Int, filter: KavitaFilter? = null): KavitaPage {
        var pagination: String? = null
        val statements = filter?.let { """[{"comparison":0,"field":${it.field},"value":"${it.id}"}]""" } ?: "[]"
        val rows = response<List<KavitaSeries>> {
            http.post(endpoint("Series/v2")) {
                header("x-api-key", key)
                parameter("PageNumber", page)
                parameter("PageSize", size)
                contentType(ContentType.Application.Json)
                // Newest first, as the library's "Recently added" order.
                setBody("""{"statements":$statements,"combination":1,"entityType":0,"sortOptions":{"sortField":2,"isAscending":false}}""")
            }.also { pagination = it.headers["Pagination"] }
        }.map { it.copy(name = bookTitle(it.name)) }
        val info = try {
            pagination?.let { json.decodeFromString<KavitaPagination>(it) }
        } catch (_: SerializationException) {
            throw KavitaFailure("upstream_contract")
        }
        return KavitaPage(rows, info?.totalPages?.let { page < it } ?: (rows.size == size), info?.totalItems?.takeIf { it >= 0 })
    }

    /** The writers in the libraries this key's account may read. */
    suspend fun writers(key: String): List<KavitaPerson> = response {
        http.get(endpoint("Metadata/people-by-role")) {
            header("x-api-key", key)
            parameter("role", 3)
        }
    }

    /** The collections this key's account can see: its own and those its server promotes. */
    suspend fun collections(key: String): List<KavitaCollection> = response {
        http.get(endpoint("Collection")) { header("x-api-key", key) }
    }

    /** The reading lists this key's account can see: its own and those its server promotes. Kavita owns them. */
    suspend fun readingLists(key: String): List<KavitaReadingList> = response {
        http.post(endpoint("ReadingList/lists")) {
            header("x-api-key", key)
            parameter("includePromoted", true)
            parameter("sortByLastModified", false)
            contentType(ContentType.Application.Json)
            setBody("{}")
        }
    }

    suspend fun readingListItems(key: String, list: Int): List<KavitaReadingListItem> = response {
        http.get(endpoint("ReadingList/items")) { header("x-api-key", key); parameter("readingListId", list) }
    }

    suspend fun createReadingList(key: String, title: String): KavitaReadingList = response {
        http.post(endpoint("ReadingList/create")) {
            header("x-api-key", key)
            contentType(ContentType.Application.Json)
            setBody(json.encodeToString(KavitaListTitle.serializer(), KavitaListTitle(title)))
        }
    }

    /** Adds one book of a series ([chapter]) or a whole series to a reading list. */
    suspend fun addToReadingList(key: String, list: Int, series: Int, chapter: Int?) {
        accepted {
            http.post(endpoint(if (chapter != null) "ReadingList/update-by-chapter" else "ReadingList/update-by-series")) {
                header("x-api-key", key)
                contentType(ContentType.Application.Json)
                setBody(if (chapter != null) """{"readingListId":$list,"seriesId":$series,"chapterId":$chapter}""" else """{"readingListId":$list,"seriesId":$series}""")
            }
        }
    }

    suspend fun removeFromReadingList(key: String, list: Int, item: Int) {
        accepted {
            http.post(endpoint("ReadingList/delete-item")) {
                header("x-api-key", key)
                contentType(ContentType.Application.Json)
                setBody("""{"readingListId":$list,"readingListItemId":$item}""")
            }
        }
    }

    suspend fun search(key: String, query: String): List<KavitaSeries> = response<KavitaSearch> {
        http.get(endpoint("Search/search")) {
            header("x-api-key", key)
            parameter("queryString", query)
            parameter("includeChapterAndFiles", false)
        }
    }.series.map { KavitaSeries(it.seriesId, it.libraryId, bookTitle(it.name)) }

    suspend fun detail(key: String, id: Int): KavitaSeries = response<KavitaSeries> {
        http.get(endpoint("Series/$id")) { header("x-api-key", key) }
    }.let { it.copy(name = bookTitle(it.name)) }

    /**
     * Where Kavita's own reader has this reader in one book: the page and, for an EPUB, the scroll
     * anchor in it. Null when the reader hasn't opened it there.
     */
    suspend fun readerProgress(key: String, chapterId: Int): KavitaReaderProgress? = try {
        response<KavitaReaderProgress> {
            http.get(endpoint("Reader/get-progress")) {
                header("x-api-key", key)
                parameter("chapterId", chapterId)
            }
        }.takeIf { it.chapterId == chapterId || it.chapterId == 0 }
    } catch (e: KavitaFailure) {
        if (e.reason == "upstream_contract" || e.reason == "upstream_not_found") null else throw e
    }

    /** The series' descriptive metadata: its summary, genres, year and writers. */
    suspend fun metadata(key: String, id: Int): KavitaMetadata = response {
        http.get(endpoint("Series/metadata")) {
            header("x-api-key", key)
            parameter("seriesId", id)
        }
    }

    /** A series' cover, or with [chapter] the cover of one book in it. */
    suspend fun cover(key: String, id: Int, chapter: Int = 0): Cover {
        try {
            val response = http.get(endpoint(if (chapter > 0) "Image/chapter-cover" else "Image/series-cover")) {
                header("x-api-key", key)
                if (chapter > 0) parameter("chapterId", chapter) else parameter("seriesId", id)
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

    suspend fun chapters(key: String, seriesId: Int): List<Int> = files(key, seriesId).map { it.id }

    /** The files of a series in reading order, numbered volumes first and specials last, each with its own title when Kavita has one. */
    suspend fun files(key: String, seriesId: Int): List<KavitaFile> = response<List<KavitaVolume>> {
        http.get(endpoint("Series/volumes")) {
            header("x-api-key", key)
            parameter("seriesId", seriesId)
        }
    }.sortedWith(compareBy({ it.minNumber == null || it.minNumber <= 0.0 || it.minNumber >= 100000.0 }, { it.minNumber ?: 0.0 }))
        .flatMap { volume ->
            volume.chapters.map { c ->
                val title = listOf(c.titleName, volume.name, c.title).firstNotNullOfOrNull { it?.trim()?.takeIf { t -> t.isNotEmpty() && t.any(Char::isLetter) } }
                KavitaFile(c.id, title?.let(::bookTitle))
            }
        }.distinctBy { it.id }

    /** A page of every series this key's account can see, with what the catalog keeps of each, in Kavita's ID order. */
    suspend fun catalogPage(key: String, page: Int, size: Int): Pair<List<KavitaCatalogSeries>, Boolean> {
        var pagination: String? = null
        val rows = response<List<KavitaCatalogSeries>> {
            http.post(endpoint("Series/v2")) {
                header("x-api-key", key)
                parameter("PageNumber", page)
                parameter("PageSize", size)
                contentType(ContentType.Application.Json)
                setBody("""{"statements":[],"combination":1,"entityType":0,"sortOptions":{"sortField":1,"isAscending":true}}""")
            }.also { pagination = it.headers["Pagination"] }
        }
        val info = try {
            pagination?.let { json.decodeFromString<KavitaPagination>(it) }
        } catch (_: SerializationException) {
            throw KavitaFailure("upstream_contract")
        }
        return rows to (info?.totalPages?.let { page < it } ?: (rows.size == size))
    }

    /** Every book in a series, in reading order, with the metadata Kavita read from each file. */
    suspend fun books(key: String, seriesId: Int): List<KavitaBook> {
        val detail = response<KavitaSeriesDetail> {
            http.get(endpoint("Series/series-detail")) {
                header("x-api-key", key)
                parameter("seriesId", seriesId)
            }
        }
        fun bounded(n: Double?) = n?.takeIf { it > 0.0 && it < 100000.0 }
        val numbered = detail.volumes.sortedBy { bounded(it.minNumber) ?: Double.MAX_VALUE }.flatMap { volume ->
            volume.chapters.map { c -> KavitaBook(c, bounded(volume.minNumber) ?: bounded(c.minNumber).takeUnless { c.isSpecial }, volume.name) }
        }
        val loose = (detail.chapters + detail.storylineChapters).map { c -> KavitaBook(c, bounded(c.minNumber).takeUnless { c.isSpecial }, null) }
        val specials = detail.specials.map { c -> KavitaBook(c, null, null) }
        return (numbered + loose + specials).distinctBy { it.chapter.id }
    }

    /** Downloads one book to [path], at most [limit] bytes, and returns its SHA-256 in lowercase hex. */
    suspend fun acquire(key: String, chapterId: Int, path: Path, limit: Long): String = try {
        withContext(Dispatchers.IO) {
            Files.newOutputStream(path).use { out -> download(key, chapterId, limit) { bytes, offset, length -> out.write(bytes, offset, length) } }.sha256
        }
    } catch (error: CancellationException) {
        throw error
    } catch (error: KavitaFailure) {
        throw error
    } catch (_: Exception) {
        throw KavitaFailure(LibraryFailure.UNAVAILABLE)
    }

    /** Streams one book into [sink], at most [limit] bytes, hashing exactly what it wrote. */
    suspend fun download(key: String, chapterId: Int, limit: Long, sink: ContentSink): ContentReceipt {
        try {
            return http.prepareGet(endpoint("Download/chapter")) {
                header("x-api-key", key)
                parameter("chapterId", chapterId)
            }.execute { response ->
                when (response.status.value) {
                    200 -> Unit
                    401, 403 -> throw KavitaFailure(LibraryFailure.DOWNLOAD_DENIED)
                    404 -> throw KavitaFailure(LibraryFailure.BOOK_NOT_FOUND)
                    else -> throw KavitaFailure(LibraryFailure.UNAVAILABLE)
                }
                val digest = MessageDigest.getInstance("SHA-256")
                val expected = response.headers["Content-Length"]?.toLongOrNull()
                val total = withContext(Dispatchers.IO) {
                    val input = response.bodyAsChannel()
                    val buffer = ByteArray(32 * 1024)
                    var total = 0L
                    while (true) {
                        val count = input.readAvailable(buffer, 0, buffer.size)
                        if (count == -1) break
                        total += count
                        if (total > limit) throw KavitaFailure(LibraryFailure.TOO_LARGE)
                        digest.update(buffer, 0, count)
                        sink.write(buffer, 0, count)
                    }
                    if (total == 0L || expected != null && expected != total) throw KavitaFailure(LibraryFailure.INCOMPLETE)
                    total
                }
                ContentReceipt(total, digest.digest().toHexString(), expected)
            }
        } catch (error: CancellationException) {
            throw error
        } catch (error: KavitaFailure) {
            throw error
        } catch (_: Exception) {
            throw KavitaFailure(LibraryFailure.UNAVAILABLE)
        }
    }

    private fun endpoint(route: String): String = "${base.toASCIIString().trimEnd('/')}/api/$route"

    /** A change Kavita answers with a word ("Updated") rather than data: only its status counts. */
    private suspend inline fun accepted(get: () -> HttpResponse) {
        val status = try { get().status.value } catch (error: CancellationException) { throw error } catch (_: Exception) { throw KavitaFailure("upstream_unavailable") }
        when (status) {
            200, 204 -> Unit
            401 -> throw KavitaFailure("upstream_key_rejected")
            403 -> throw KavitaFailure("upstream_access_denied")
            404 -> throw KavitaFailure("upstream_not_found")
            else -> throw KavitaFailure("upstream_unavailable")
        }
    }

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
        /** The shape of a Kavita API key. */
        val KEY_FORMAT = Regex("[A-Za-z0-9._~-]{8,128}")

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

@Serializable data class KavitaAccount(
    val id: Int, val username: String, val kavitaVersion: String, val createdUtc: String, val roles: List<String> = emptyList(),
    val ageRestriction: KavitaAgeRestriction? = null,
    /** False when the owner has turned downloads off for this reader in WordPerch. */
    @kotlinx.serialization.Transient val downloadAllowed: Boolean = true,
) {
    fun canDownload(): Boolean = downloadAllowed && roles.any { it == "Download" || it == "Admin" }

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
@Serializable data class KavitaLibrary(val id: Int, val name: String)
@Serializable private data class KavitaInstallation(val installId: String)
@Serializable data class KavitaSeries(
    val id: Int, val libraryId: Int, val name: String,
    /** The book within the series this row stands for, when a WordPerch book is one of several; 0 for the series' only book. */
    @kotlinx.serialization.Transient val chapter: Int = 0,
)

/** A title as a reader would write it: no leading "(1999) ", and "Dune--The Heir" as "Dune: The Heir". */
fun bookTitle(name: String): String = name.replaceFirst(Regex("^\\(\\d{4}\\)\\s+"), "")
    .replace(Regex("(?<=\\w)\\s*-{2,}\\s*(?=\\w)"), ": ").ifBlank { name }
@Serializable private data class KavitaLoginBody(val username: String, val password: String)
@Serializable private data class KavitaLogin(val apiKey: String? = null)
@Serializable data class KavitaNamed(val title: String? = null, val name: String? = null)
@Serializable data class KavitaMetadata(
    val summary: String? = null,
    val genres: List<KavitaNamed> = emptyList(),
    val releaseYear: Int = 0,
    val writers: List<KavitaNamed> = emptyList(),
    /** The series' expected number of books, which Kavita reads from ComicInfo's Count; 0 when unknown. */
    val totalCount: Int = 0,
)
@Serializable private data class KavitaSearch(val series: List<KavitaSearchItem>)
@Serializable private data class KavitaSearchItem(val seriesId: Int, val libraryId: Int, val name: String)

/** A Kavita failure, with one of the library contract's codes. */
class KavitaFailure(reason: String) : LibraryFailure(reason)

@Serializable data class KavitaAgeRestriction(val ageRating: Int = 0, val includeUnknowns: Boolean = true)
@Serializable data class KavitaCatalogSeries(
    val id: Int, val libraryId: Int, val name: String, val sortName: String? = null, val created: String = "",
    val lastChapterAdded: String = "", val lastFolderScanned: String = "", val wordCount: Long = 0,
    val pages: Int = 0, val pagesRead: Int = 0, val latestReadDate: String? = null,
)
@Serializable private data class KavitaSeriesDetail(
    val volumes: List<KavitaDetailVolume> = emptyList(), val chapters: List<KavitaDetailChapter> = emptyList(),
    val specials: List<KavitaDetailChapter> = emptyList(), val storylineChapters: List<KavitaDetailChapter> = emptyList(),
)
@Serializable private data class KavitaDetailVolume(val name: String? = null, val minNumber: Double? = null, val chapters: List<KavitaDetailChapter> = emptyList())
@Serializable data class KavitaDetailChapter(
    val id: Int, val title: String? = null, val titleName: String? = null, val range: String? = null, val minNumber: Double? = null,
    val isSpecial: Boolean = false, val pages: Int = 0, val pagesRead: Int = 0, val lastReadingProgressUtc: String? = null,
    val summary: String? = null, val writers: List<KavitaPerson> = emptyList(), val genres: List<KavitaNamed> = emptyList(),
    val ageRating: Int = 0, val releaseDate: String? = null, val language: String? = null, val isbn: String? = null,
    val wordCount: Long = 0, val files: List<KavitaFileInfo> = emptyList(), val createdUtc: String? = null, val created: String? = null,
    /** The book's tags, such as "Winter" or "Cozy", as the library's metadata gives them (#99). */
    val tags: List<KavitaNamed> = emptyList(),
)
@Serializable data class KavitaFileInfo(val extension: String? = null)
/** One book of a series: its chapter in Kavita, its number in the series when it has one, and its volume's name. */
data class KavitaBook(val chapter: KavitaDetailChapter, val number: Double?, val volumeName: String?)
@Serializable private data class KavitaVolume(val chapters: List<KavitaChapter>, val name: String? = null, val minNumber: Double? = null)
@Serializable private data class KavitaChapter(val id: Int, val titleName: String? = null, val title: String? = null)
data class KavitaFile(val id: Int, val title: String?)

/** One of Kavita's series filters: field 17 is Writers and field 7 is collection tags. */
sealed class KavitaFilter(val field: Int, val id: Int) {
    class Writer(id: Int) : KavitaFilter(17, id)
    class Collection(id: Int) : KavitaFilter(7, id)
}
@Serializable data class KavitaPerson(val id: Int, val name: String? = null)
@Serializable data class KavitaCollection(val id: Int, val title: String? = null, val itemCount: Int? = null)
@Serializable data class KavitaReadingList(val id: Int, val title: String = "", val itemCount: Int = 0, val promoted: Boolean = false, val ownerUserName: String? = null)
@Serializable data class KavitaReadingListItem(val id: Int, val order: Int = 0, val chapterId: Int, val seriesId: Int)
@Serializable data class KavitaListTitle(val title: String)
data class KavitaPage(val rows: List<KavitaSeries>, val hasMore: Boolean, val total: Int? = null)
@Serializable private data class KavitaPagination(val totalPages: Int, val totalItems: Int? = null)

@Serializable data class KavitaReaderProgress(
    val chapterId: Int = 0,
    val pageNum: Int = 0,
    val bookScrollId: String? = null,
    val lastModifiedUtc: String? = null,
)
