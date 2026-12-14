package wordperch.plugins.protocol

import io.ktor.client.HttpClient
import io.ktor.client.engine.java.Java
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.timeout
import io.ktor.client.request.header
import io.ktor.client.request.prepareRequest
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsChannel
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.contentType
import io.ktor.utils.io.readAvailable
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.library.AgeLimit
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.BookRef
import wordperch.plugin.api.library.CatalogChange
import wordperch.plugin.api.library.CatalogPage
import wordperch.plugin.api.library.ChangePage
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.Cover
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryCollection
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryInstallation
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.LibrarySection
import wordperch.plugin.api.library.LinkedAccount
import wordperch.plugin.api.library.PageRequest
import wordperch.plugin.api.library.Person
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.api.library.ReadingList
import wordperch.plugin.api.library.ReadingListItem
import wordperch.plugin.api.library.SeriesFilter
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesMetadata
import wordperch.plugin.api.library.SeriesPage
import wordperch.plugin.api.library.SeriesRef
import java.io.ByteArrayOutputStream
import java.net.URI
import java.net.URLEncoder
import java.net.UnknownHostException
import java.security.MessageDigest
import java.util.Base64
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLException

/**
 * A library that speaks the WordPerch Library Protocol (`contracts/library/v1.openapi.json`,
 * `docs/v2.0/platform/library-protocol.md`), behind the library contract. [connect] reads the server's discovery
 * document first: it refuses another major version, and the provider declares exactly the capabilities the server
 * lists that this client knows. An optional operation whose capability isn't listed fails as
 * [LibraryFailure.UNSUPPORTED] without a request.
 */
class ProtocolLibraryProvider private constructor(
    private val base: String,
    private val http: HttpClient,
    override val kind: String,
    override val capabilities: Set<LibraryCapability>,
    /** The major.minor version the server reported. */
    val protocol: String,
) : LibraryProvider {

    override suspend fun installation(owner: ReaderLink): LibraryInstallation =
        get(Installation.serializer(), owner, "v1", "installation").let { LibraryInstallation(it.installId, it.version, it.administrator) }

    override suspend fun exchange(username: String, password: String): ReaderLink {
        need(LibraryCapability.PASSWORD_EXCHANGE)
        val body = JsonObject(mapOf("username" to JsonPrimitive(username), "password" to JsonPrimitive(password)))
        val link = call(HttpMethod.Post, listOf("v1", "links"), null, body = body, rejected = LibraryFailure.CREDENTIALS_REJECTED) { decode(it, Link.serializer()) }
        return ReaderLink(link.secret.takeIf(::isCredential) ?: throw LibraryFailure(LibraryFailure.CONTRACT))
    }

    override suspend fun account(link: ReaderLink): LinkedAccount = get(Account.serializer(), link, "v1", "account").let {
        if (it.id.isEmpty()) throw LibraryFailure(LibraryFailure.CONTRACT)
        LinkedAccount(it.id, it.name, it.createdAt, it.canDownload, it.ageLimit?.let { a -> AgeLimit(a.rating, a.includeUnrated) })
    }

    override suspend fun libraries(link: ReaderLink): List<LibrarySection> =
        get(LIST(Section.serializer()), link, "v1", "sections").map { LibrarySection(it.id, it.name) }

    override suspend fun catalog(link: ReaderLink, page: PageRequest): CatalogPage =
        get(CatalogPageBody.serializer(), link, "v1", "catalog", query = paging(page)).let { CatalogPage(it.rows.map(SeriesListingBody::toListing), it.hasMore) }

    override suspend fun books(link: ReaderLink, series: String): List<BookListing> =
        get(LIST(BookListingBody.serializer()), link, "v1", "series", series, "books").map(BookListingBody::toListing)

    override suspend fun readingOrder(link: ReaderLink, series: String): List<BookRef> =
        get(LIST(BookRefBody.serializer()), link, "v1", "series", series, "reading-order").map { BookRef(it.id, it.title) }

    override suspend fun series(link: ReaderLink, page: PageRequest, filter: SeriesFilter?): SeriesPage {
        val narrowed = when (filter) {
            null -> emptyMap()
            is SeriesFilter.Author -> mapOf("author" to filter.person)
            is SeriesFilter.Collection -> mapOf("collection" to filter.collection)
        }
        return get(SeriesPageBody.serializer(), link, "v1", "series", query = paging(page) + narrowed)
            .let { SeriesPage(it.rows.map(SeriesRefBody::toRef), it.hasMore, it.total) }
    }

    override suspend fun seriesDetail(link: ReaderLink, series: String): SeriesRef =
        get(SeriesRefBody.serializer(), link, "v1", "series", series).toRef()

    override suspend fun seriesMetadata(link: ReaderLink, series: String): SeriesMetadata =
        get(SeriesMetadataBody.serializer(), link, "v1", "series", series, "metadata").let { SeriesMetadata(it.summary, it.genres, it.releaseYear, it.writers, it.totalCount?.takeIf { n -> n > 0 }) }

    override suspend fun search(link: ReaderLink, query: String): List<SeriesRef> =
        get(LIST(SeriesRefBody.serializer()), link, "v1", "search", query = mapOf("q" to query)).map(SeriesRefBody::toRef)

    override suspend fun authors(link: ReaderLink): List<Person> =
        get(LIST(PersonBody.serializer()), link, "v1", "authors").map(PersonBody::toPerson)

    override suspend fun collections(link: ReaderLink): List<LibraryCollection> =
        get(LIST(CollectionBody.serializer()), link, "v1", "collections").map { LibraryCollection(it.id, it.title, it.itemCount) }

    override suspend fun cover(link: ReaderLink, series: String, book: String?): Cover =
        call(HttpMethod.Get, listOf("v1", "series", series, "cover"), link, query = listOfNotNull(book?.let { "book" to it }).toMap()) { response ->
            val type = response.headers[HttpHeaders.ContentType]?.substringBefore(';')?.trim()?.lowercase()
            if (type !in COVER_TYPES) throw LibraryFailure(LibraryFailure.CONTRACT)
            Cover(type!!, bounded(response, MAX_COVER).takeIf { it.isNotEmpty() } ?: throw LibraryFailure(LibraryFailure.CONTRACT))
        }

    override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
        // Once the library has promised a length, a connection that ends before it is a short book however it surfaces.
        // The JDK's client may report it from the exchange rather than from the body's reads, sometimes before this
        // block has seen the headers; it then says so in its own words.
        var promised = false
        val short = { error: Throwable ->
            val causes = generateSequence(error) { it.cause }
            causes.none { it is HttpRequestTimeoutException || it is java.net.SocketTimeoutException } &&
                (promised || causes.any { it is java.io.IOException && it.message.orEmpty().startsWith("fixed content-length:") })
        }
        return call(HttpMethod.Get, listOf("v1", "books", book, "content"), link, content = true, incomplete = short) { response ->
            val declared = response.headers[HttpHeaders.ContentLength]?.toLongOrNull()?.takeIf { it >= 0 }
                ?: throw LibraryFailure(LibraryFailure.CONTRACT)
            val expected = sha256Of(response.headers["Repr-Digest"]) ?: throw LibraryFailure(LibraryFailure.CONTRACT)
            if (declared > limit) throw LibraryFailure(LibraryFailure.TOO_LARGE)
            promised = true
            val digest = MessageDigest.getInstance("SHA-256")
            val input = response.bodyAsChannel()
            val buffer = ByteArray(32 * 1024)
            var total = 0L
            while (true) {
                // A connection that ends before the promised length is a short file, not an unavailable library.
                val count = try {
                    withTimeout(STALL) { input.readAvailable(buffer, 0, buffer.size) }
                } catch (_: TimeoutCancellationException) {
                    throw LibraryFailure(LibraryFailure.UNAVAILABLE)
                } catch (error: CancellationException) {
                    throw error
                } catch (_: Exception) {
                    throw LibraryFailure(LibraryFailure.INCOMPLETE)
                }
                if (count == -1) break
                total += count
                if (total > limit) throw LibraryFailure(LibraryFailure.TOO_LARGE)
                if (total > declared) throw LibraryFailure(LibraryFailure.INCOMPLETE)
                digest.update(buffer, 0, count)
                sink.write(buffer, 0, count)
            }
            val sha256 = digest.digest()
            if (total != declared || !sha256.contentEquals(expected)) throw LibraryFailure(LibraryFailure.INCOMPLETE)
            ContentReceipt(total, sha256.joinToString("") { "%02x".format(it) }, declared)
        }
    }

    override suspend fun progress(link: ReaderLink, book: String): ProgressLocator? =
        call(HttpMethod.Get, listOf("v1", "books", book, "progress"), link) { response ->
            if (response.status.value == 204) null else decode(response, ProgressBody.serializer()).toLocator()
        }

    override suspend fun writeProgress(link: ReaderLink, book: String, position: ProgressLocator) {
        need(LibraryCapability.PROGRESS_WRITE)
        val body = Json.encodeToJsonElement(ProgressBody.serializer(), ProgressBody.of(position.copy(book = book)))
        // 409: the library already holds a newer position and kept it. Core's own place is unaffected.
        call(HttpMethod.Put, listOf("v1", "books", book, "progress"), link, body = body, accept = setOf(409)) { }
    }

    override suspend fun changes(link: ReaderLink, since: String?): ChangePage {
        need(LibraryCapability.CHANGE_FEED)
        val page = get(ChangePageBody.serializer(), link, "v1", "changes", query = listOfNotNull(since?.let { "since" to it }).toMap())
        val changes = page.changes.map { change ->
            val entry = change as? JsonObject ?: throw LibraryFailure(LibraryFailure.CONTRACT)
            when (entry["type"]?.jsonPrimitive?.content) {
                "changed" -> CatalogChange.Changed(json.decodeFromJsonElement(SeriesListingBody.serializer(), entry.getValue("series")).toListing())
                "removed" -> CatalogChange.Removed(entry.getValue("series").jsonPrimitive.content)
                else -> throw LibraryFailure(LibraryFailure.CONTRACT)
            }
        }
        return ChangePage(changes, page.cursor, page.hasMore)
    }

    override suspend fun readingLists(link: ReaderLink): List<ReadingList> {
        need(LibraryCapability.READING_LISTS)
        return get(LIST(ReadingListBody.serializer()), link, "v1", "reading-lists").map(ReadingListBody::toList)
    }

    override suspend fun readingListItems(link: ReaderLink, list: String): List<ReadingListItem> {
        need(LibraryCapability.READING_LISTS)
        return get(LIST(ReadingListItemBody.serializer()), link, "v1", "reading-lists", list, "items").map { ReadingListItem(it.id, it.order, it.series, it.book) }
    }

    override suspend fun createReadingList(link: ReaderLink, title: String): ReadingList {
        need(LibraryCapability.READING_LISTS)
        val body = JsonObject(mapOf("title" to JsonPrimitive(title)))
        return call(HttpMethod.Post, listOf("v1", "reading-lists"), link, body = body) { decode(it, ReadingListBody.serializer()) }.toList()
    }

    override suspend fun addToReadingList(link: ReaderLink, list: String, series: String, book: String?) {
        need(LibraryCapability.READING_LISTS)
        val body = JsonObject(mapOf("series" to JsonPrimitive(series), "book" to (book?.let(::JsonPrimitive) ?: JsonNull)))
        call(HttpMethod.Post, listOf("v1", "reading-lists", list, "items"), link, body = body) { }
    }

    override suspend fun removeFromReadingList(link: ReaderLink, list: String, item: String) {
        need(LibraryCapability.READING_LISTS)
        call(HttpMethod.Delete, listOf("v1", "reading-lists", list, "items", item), link) { }
    }

    override fun close() = http.close()

    private fun need(capability: LibraryCapability) {
        if (capability !in capabilities) throw LibraryFailure(LibraryFailure.UNSUPPORTED)
    }

    private fun paging(page: PageRequest) = mapOf("page" to page.page.toString(), "size" to page.size.toString())

    private suspend fun <T> get(serializer: KSerializer<T>, link: ReaderLink, vararg path: String, query: Map<String, String> = emptyMap()): T =
        call(HttpMethod.Get, path.toList(), link, query = query) { decode(it, serializer) }

    /**
     * One request. [read] handles a 2xx answer, or a status in [accept]; any other status becomes a [LibraryFailure]
     * from the error body's code, or from the status when the body has none. [rejected] replaces the code for a
     * 401 without one, and [content] reads 403 and 404 as a book's own failures.
     */
    private suspend fun <T> call(
        method: HttpMethod, path: List<String>, link: ReaderLink?, query: Map<String, String> = emptyMap(), body: JsonElement? = null,
        accept: Set<Int> = emptySet(), rejected: String = LibraryFailure.KEY_REJECTED, content: Boolean = false,
        incomplete: (Throwable) -> Boolean = { false }, read: suspend (HttpResponse) -> T,
    ): T = request(http, base, method, path, link, query, body, content, incomplete) { response ->
        val status = response.status.value
        if (status in 200..299 || status in accept) read(response)
        else throw failureOf(status, bounded(response, MAX_ERROR, overflow = false), rejected, content)
    }

    companion object {
        /** The protocol major this client speaks. */
        const val MAJOR = 1

        /** The path a library serves the protocol under; the owner enters `{origin}/wordperch-library`. */
        const val PATH = "/wordperch-library"

        private const val MAX_JSON = 8L * 1024 * 1024

        /** How long a book's download may go without a byte before the library counts as unavailable. */
        private const val STALL = 30_000L
        private const val MAX_COVER = 2L * 1024 * 1024
        private const val MAX_ERROR = 64L * 1024
        private val COVER_TYPES = setOf("image/jpeg", "image/png", "image/webp", "image/gif")
        private val json = Json { ignoreUnknownKeys = true }

        /**
         * Reads the discovery document at [base] and returns a provider for that server, or fails with
         * [LibraryFailure.VERSION] for another protocol major and [LibraryFailure.CONTRACT] for a malformed answer.
         */
        suspend fun connect(base: URI, trust: SSLContext? = null): ProtocolLibraryProvider {
            val http = HttpClient(Java) {
                if (trust != null) engine { config { sslContext(trust) } }
                followRedirects = false
                expectSuccess = false
                install(HttpTimeout) {
                    connectTimeoutMillis = 3_000
                    requestTimeoutMillis = 15_000
                }
            }
            val root = base.toASCIIString().trimEnd('/')
            try {
                val discovery = request(http, root, HttpMethod.Get, listOf(".well-known", "wordperch-library"), null, emptyMap(), null, false) { response ->
                    if (response.status.value != 200) throw failureOf(response.status.value, ByteArray(0), LibraryFailure.KEY_REJECTED, false)
                    decode(response, Discovery.serializer())
                }
                val version = Regex("""(\d+)\.(\d+)""").matchEntire(discovery.protocol) ?: throw LibraryFailure(LibraryFailure.CONTRACT)
                if (version.groupValues[1].toInt() != MAJOR) throw LibraryFailure(LibraryFailure.VERSION)
                if (discovery.kind.isBlank()) throw LibraryFailure(LibraryFailure.CONTRACT)
                // Capabilities this client doesn't know belong to a later minor; they are ignored.
                val capabilities = discovery.capabilities.mapNotNull { name -> LibraryCapability.entries.firstOrNull { it.name == name } }.toSet()
                return ProtocolLibraryProvider(root, http, discovery.kind, capabilities, discovery.protocol)
            } catch (error: Throwable) {
                http.close()
                throw error
            }
        }

        private suspend fun <T> request(
            http: HttpClient, base: String, method: HttpMethod, path: List<String>, link: ReaderLink?, query: Map<String, String>,
            body: JsonElement?, long: Boolean, incomplete: (Throwable) -> Boolean = { false }, read: suspend (HttpResponse) -> T,
        ): T {
            if (link != null && !isCredential(link.secret)) throw LibraryFailure(LibraryFailure.KEY_REJECTED)
            val url = base + "/" + path.joinToString("/", transform = ::encode) +
                if (query.isEmpty()) "" else "?" + query.entries.joinToString("&") { (k, v) -> "${encode(k)}=${encode(v)}" }
            return try {
                http.prepareRequest(url) {
                    this.method = method
                    if (link != null) header(HttpHeaders.Authorization, "Bearer ${link.secret}")
                    if (body != null) {
                        contentType(ContentType.Application.Json)
                        setBody(body.toString())
                    }
                    // A book may take far longer than a catalog page; it is bounded by the size limit instead.
                    if (long) timeout { requestTimeoutMillis = 30 * 60_000L }
                }.execute { response ->
                    if (response.status.value in 300..399) throw LibraryFailure(LibraryFailure.REDIRECT_DENIED)
                    read(response)
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: LibraryFailure) {
                throw error
            } catch (_: SerializationException) {
                throw LibraryFailure(LibraryFailure.CONTRACT)
            } catch (_: IllegalArgumentException) {
                // A value the contract's types refuse, such as a fraction above 1.
                throw LibraryFailure(LibraryFailure.CONTRACT)
            } catch (error: Exception) {
                val causes = generateSequence<Throwable>(error) { it.cause }
                throw LibraryFailure(when {
                    // A book's body that broke off after its length was promised; a stall stays unavailable.
                    incomplete(error) -> LibraryFailure.INCOMPLETE
                    causes.any { it is SSLException } -> LibraryFailure.TLS_ERROR
                    causes.any { it is UnknownHostException } -> LibraryFailure.DNS_ERROR
                    else -> LibraryFailure.UNAVAILABLE
                })
            }
        }

        /** The failure a non-2xx answer stands for: its body's code when it has a known one, else its status. */
        private fun failureOf(status: Int, body: ByteArray, rejected: String, content: Boolean): LibraryFailure {
            val code = try {
                (Json.parseToJsonElement(body.decodeToString()) as? JsonObject)?.get("code")?.jsonPrimitive?.content
            } catch (_: Exception) {
                null
            }?.takeIf { it in LibraryFailure.CODES }
            return LibraryFailure(when {
                // An optional operation the server doesn't implement, whatever its body says.
                status == 501 -> LibraryFailure.UNSUPPORTED
                code != null -> code
                status == 401 -> rejected
                status == 403 -> if (content) LibraryFailure.DOWNLOAD_DENIED else LibraryFailure.ACCESS_DENIED
                status == 404 -> if (content) LibraryFailure.BOOK_NOT_FOUND else LibraryFailure.NOT_FOUND
                else -> LibraryFailure.UNAVAILABLE
            })
        }

        private suspend fun <T> decode(response: HttpResponse, serializer: KSerializer<T>): T {
            val type = response.headers[HttpHeaders.ContentType]?.substringBefore(';')?.trim()?.lowercase()
            if (type != "application/json") throw LibraryFailure(LibraryFailure.CONTRACT)
            return json.decodeFromString(serializer, bounded(response, MAX_JSON).decodeToString(throwOnInvalidSequence = true))
        }

        /** The body, at most [limit] bytes: past that it is [LibraryFailure.CONTRACT], or cut short when not [overflow]. */
        private suspend fun bounded(response: HttpResponse, limit: Long, overflow: Boolean = true): ByteArray {
            val input = response.bodyAsChannel()
            val out = ByteArrayOutputStream()
            val buffer = ByteArray(16 * 1024)
            while (true) {
                val count = input.readAvailable(buffer, 0, buffer.size)
                if (count == -1) break
                if (out.size() + count > limit) {
                    if (overflow) throw LibraryFailure(LibraryFailure.CONTRACT)
                    out.write(buffer, 0, (limit - out.size()).toInt())
                    break
                }
                out.write(buffer, 0, count)
            }
            return out.toByteArray()
        }

        /** The SHA-256 in an RFC 9530 `Repr-Digest` field, which may list several algorithms. */
        internal fun sha256Of(field: String?): ByteArray? = field?.split(',')?.map { it.trim() }?.firstNotNullOfOrNull { member ->
            val value = member.takeIf { it.lowercase().startsWith("sha-256=:") && it.endsWith(":") }
                ?.substringAfter("=:")?.removeSuffix(":") ?: return@firstNotNullOfOrNull null
            try {
                Base64.getDecoder().decode(value).takeIf { it.size == 32 }
            } catch (_: IllegalArgumentException) {
                null
            }
        }

        /** A credential that fits in a header: visible ASCII, no spaces. */
        private fun isCredential(secret: String) = secret.isNotEmpty() && secret.length <= 4096 && secret.all { it in '!'..'~' }

        private fun encode(value: String) = URLEncoder.encode(value, Charsets.UTF_8).replace("+", "%20")

        @Suppress("FunctionName")
        private fun <T> LIST(item: KSerializer<T>) = kotlinx.serialization.builtins.ListSerializer(item)
    }
}
