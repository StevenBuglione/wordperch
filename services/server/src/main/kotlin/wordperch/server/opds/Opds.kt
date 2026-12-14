package wordperch.server.opds

import io.ktor.http.ContentDisposition
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.ApplicationCall
import io.ktor.server.http.content.LocalPathContent
import io.ktor.server.plugins.ratelimit.RateLimitName
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.response.respondText
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.routing.route
import java.io.StringWriter
import java.net.URLEncoder
import java.time.Instant
import java.time.temporal.ChronoUnit
import javax.xml.stream.XMLOutputFactory
import javax.xml.stream.XMLStreamWriter
import wordperch.server.ServerContext
import wordperch.server.http.privateResponse
import wordperch.server.library.AppAccess
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReadingApps
import wordperch.server.library.ShelfAsk
import wordperch.server.library.ShelfBook
import wordperch.server.library.providerIdParam

/**
 * OPDS 1.2 for other reading apps (#129): Atom feeds of one reader's library under `/opds/`, signed in with an app
 * password from Settings → Reading apps. Every feed comes from the same library views as WordPerch's own screens, so
 * a reading app sees what the reader sees and no more. See `docs/v2.0/platform/opds.md`.
 */
internal object Opds {
    const val ATOM = "http://www.w3.org/2005/Atom"
    const val OPDS = "http://opds-spec.org/2010/catalog"
    const val DC = "http://purl.org/dc/terms/"
    const val SEARCH = "http://a9.com/-/spec/opensearch/1.1/"
    const val NAVIGATION = "application/atom+xml;profile=opds-catalog;kind=navigation"
    const val ACQUISITION = "application/atom+xml;profile=opds-catalog;kind=acquisition"
    const val SEARCH_TYPE = "application/opensearchdescription+xml"
    const val EPUB = "application/epub+zip"
    const val REALM = "Basic realm=\"WordPerch reading apps\", charset=\"UTF-8\""

    fun segment(id: String): String = URLEncoder.encode(id, Charsets.UTF_8).replace("+", "%20")
    fun bookUrn(id: String) = "urn:wordperch:book:" + segment(id)

    /** One feed's frame; [base] is the configured base path, so every link resolves below it. */
    class Feed(val base: String, val path: String, val id: String, val title: String, val kind: String, val now: Instant) {
        val links = mutableListOf<Triple<String, String, String?>>()
        val entries = mutableListOf<(XMLStreamWriter) -> Unit>()
        fun href(relative: String) = "$base/opds/$relative"
    }

    fun render(feed: Feed): String {
        val out = StringWriter()
        val xml = XMLOutputFactory.newFactory().createXMLStreamWriter(out)
        xml.writeStartDocument("UTF-8", "1.0")
        xml.writeStartElement("feed")
        xml.writeDefaultNamespace(ATOM)
        xml.writeNamespace("opds", OPDS)
        xml.writeNamespace("dc", DC)
        xml.writeNamespace("opensearch", SEARCH)
        text(xml, "id", feed.id)
        text(xml, "title", feed.title)
        text(xml, "updated", stamp(feed.now))
        xml.writeStartElement("author"); text(xml, "name", "WordPerch"); xml.writeEndElement()
        link(xml, "self", feed.href(feed.path), feed.kind)
        link(xml, "start", feed.href(""), NAVIGATION)
        link(xml, "search", feed.href("search.xml"), SEARCH_TYPE)
        for ((rel, href, type) in feed.links) link(xml, rel, href, type)
        for (entry in feed.entries) entry(xml)
        xml.writeEndElement()
        xml.writeEndDocument()
        xml.close()
        return out.toString()
    }

    private fun stamp(now: Instant) = now.truncatedTo(ChronoUnit.SECONDS).toString()

    private fun text(xml: XMLStreamWriter, name: String, value: String, ns: String? = null) {
        if (ns == null) xml.writeStartElement(name) else xml.writeStartElement(ns, name)
        xml.writeCharacters(clean(value))
        xml.writeEndElement()
    }

    /** XML 1.0 can't carry most control characters, even escaped; a title from a library may hold one. */
    private fun clean(value: String) = value.filter { it == '\t' || it == '\n' || it == '\r' || it >= ' ' }.replace("￾", "").replace("￿", "")

    private fun link(xml: XMLStreamWriter, rel: String, href: String, type: String?) {
        xml.writeEmptyElement("link")
        xml.writeAttribute("rel", rel)
        xml.writeAttribute("href", href)
        if (type != null) xml.writeAttribute("type", type)
    }

    /** A navigation entry: a shelf, a series or a writer. */
    fun Feed.navigation(id: String, title: String, about: String, target: String, kind: String, rel: String = "subsection", cover: String? = null) {
        entries += { xml ->
            xml.writeStartElement("entry")
            text(xml, "title", title)
            text(xml, "id", id)
            text(xml, "updated", stamp(now))
            xml.writeStartElement("content"); xml.writeAttribute("type", "text"); xml.writeCharacters(clean(about)); xml.writeEndElement()
            link(xml, rel, href(target), kind)
            if (cover != null) {
                link(xml, "http://opds-spec.org/image", href("books/${segment(cover)}/cover"), null)
                link(xml, "http://opds-spec.org/image/thumbnail", href("books/${segment(cover)}/cover"), null)
            }
            xml.writeEndElement()
        }
    }

    /** An acquisition entry: one book, with its cover and its EPUB. */
    fun Feed.book(book: ShelfBook) {
        entries += { xml ->
            xml.writeStartElement("entry")
            text(xml, "title", book.title)
            text(xml, "id", bookUrn(book.id))
            text(xml, "updated", stamp(now))
            book.author?.let { xml.writeStartElement("author"); text(xml, "name", it); xml.writeEndElement() }
            book.year?.let { text(xml, "issued", "$it", DC) }
            val series = book.series?.let { name -> name + (book.number?.let { ", book " + number(it) } ?: "") }
            xml.writeStartElement("content"); xml.writeAttribute("type", "text")
            xml.writeCharacters(clean(listOfNotNull(book.author, series, book.year?.toString(), book.library).joinToString(" · ")))
            xml.writeEndElement()
            val cover = href("books/${segment(book.id)}/cover")
            link(xml, "http://opds-spec.org/image", cover, null)
            link(xml, "http://opds-spec.org/image/thumbnail", cover, null)
            link(xml, "http://opds-spec.org/acquisition", href("books/${segment(book.id)}/file"), EPUB)
            xml.writeEndElement()
        }
    }

    private fun number(n: Double) = if (n == Math.floor(n)) n.toLong().toString() else n.toString()

    fun openSearch(base: String): String {
        val out = StringWriter()
        val xml = XMLOutputFactory.newFactory().createXMLStreamWriter(out)
        xml.writeStartDocument("UTF-8", "1.0")
        xml.writeStartElement("OpenSearchDescription")
        xml.writeDefaultNamespace(SEARCH)
        text(xml, "ShortName", "WordPerch")
        text(xml, "Description", "Search the books you can read in WordPerch")
        text(xml, "InputEncoding", "UTF-8")
        text(xml, "OutputEncoding", "UTF-8")
        xml.writeEmptyElement("Url")
        xml.writeAttribute("type", ACQUISITION)
        xml.writeAttribute("template", "$base/opds/search?q={searchTerms}")
        xml.writeEndElement()
        xml.writeEndDocument()
        xml.close()
        return out.toString()
    }

    /** A book's title as a safe file name for the download. */
    fun fileName(title: String): String =
        title.map { if (it.isLetterOrDigit() || it in " .,'()_-") it else '_' }.joinToString("").trim(' ', '.').take(120).ifEmpty { "book" } + ".epub"
}

internal val readingAppLimit = RateLimitName("reading-apps")

/** `/opds/…` below the base path. Only an app password opens these; a WordPerch session or Kavita key never does. */
internal fun Route.opdsRoutes(ctx: ServerContext) {
    val base = ctx.config.base

    /** The library and the reader an app password proves, or null once a refusal has been answered. */
    suspend fun ApplicationCall.app(): Pair<Library, AppAccess>? {
        privateResponse()
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val access = ReadingApps.basic(request.headers[HttpHeaders.Authorization])?.let { (login, secret) -> library.appAccess(login, secret) }
        if (access == null) {
            response.header(HttpHeaders.WWWAuthenticate, Opds.REALM)
            respondText("Sign in with a reading-app password from WordPerch's Settings.\n", ContentType.Text.Plain, HttpStatusCode.Unauthorized)
            return null
        }
        return library to access
    }

    suspend fun ApplicationCall.feed(feed: Opds.Feed) =
        respondText(Opds.render(feed), ContentType.parse(feed.kind + ";charset=utf-8"))

    fun feed(path: String, id: String, title: String, kind: String) = Opds.Feed(base, path, "urn:wordperch:opds:$id", title, kind, Instant.now())

    suspend fun ApplicationCall.shelf(path: String, id: String, title: String, ask: ShelfAsk) {
        val (library, access) = app() ?: return
        val cursor = request.queryParameters["cursor"]?.takeIf { it.length <= 200 }
        val shelf = library.appShelf(access.principal, ask, cursor)
        val out = feed(path, id, title, Opds.ACQUISITION)
        out.links += Triple("up", out.href(""), Opds.NAVIGATION)
        shelf.nextCursor?.let { next -> out.links += Triple("next", out.href("$path?cursor=" + Opds.segment(next)), Opds.ACQUISITION) }
        with(Opds) { shelf.books.forEach { out.book(it) } }
        feed(out)
    }

    rateLimit(readingAppLimit) {
        route("/opds") {
            get("/") {
                call.app() ?: return@get
                val out = feed("", "root", "WordPerch", Opds.NAVIGATION)
                with(Opds) {
                    out.navigation("urn:wordperch:opds:reading", "Continue reading", "Books you're reading", "reading", Opds.ACQUISITION)
                    out.navigation("urn:wordperch:opds:recent", "Recently added", "The newest books in your libraries", "recent", Opds.ACQUISITION,
                        rel = "http://opds-spec.org/sort/new")
                    out.navigation("urn:wordperch:opds:series", "Series", "Every series you can read", "series", Opds.NAVIGATION)
                    out.navigation("urn:wordperch:opds:authors", "Authors", "Every writer in your libraries", "authors", Opds.NAVIGATION)
                }
                call.feed(out)
            }
            get { call.respondRedirectToRoot(base) }
            get("/reading") { call.shelf("reading", "reading", "Continue reading", ShelfAsk(status = "reading", sort = "added")) }
            get("/recent") { call.shelf("recent", "recent", "Recently added", ShelfAsk(sort = "added")) }
            get("/series") {
                val (library, access) = call.app() ?: return@get
                val out = feed("series", "series", "Series", Opds.NAVIGATION)
                out.links += Triple("up", out.href(""), Opds.NAVIGATION)
                with(Opds) {
                    for (s in library.appSeries(access.principal).series) {
                        val about = listOfNotNull(s.books?.let { if (it == 1) "1 book" else "$it books" }, s.author).joinToString(" · ")
                        out.navigation("urn:wordperch:series:" + segment(s.id), s.name, about, "series/" + segment(s.id), Opds.ACQUISITION, cover = s.cover)
                    }
                }
                call.feed(out)
            }
            get("/series/{id}") {
                val (library, access) = call.app() ?: return@get
                val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("series_not_found")
                val series = library.appSeriesDetail(access.principal, id)
                val out = feed("series/" + Opds.segment(id), "series:" + Opds.segment(id), series.name, Opds.ACQUISITION)
                out.links += Triple("up", out.href("series"), Opds.NAVIGATION)
                with(Opds) { series.books.forEach { out.book(it) } }
                call.feed(out)
            }
            get("/authors") {
                val (library, access) = call.app() ?: return@get
                val out = feed("authors", "authors", "Authors", Opds.NAVIGATION)
                out.links += Triple("up", out.href(""), Opds.NAVIGATION)
                with(Opds) {
                    for (a in library.appAuthors(access.principal).authors) {
                        val about = listOfNotNull(a.books?.let { if (it == 1) "1 book" else "$it books" },
                            a.series?.takeIf { it > 0 }?.let { if (it == 1) "1 series" else "$it series" }).joinToString(" · ")
                        out.navigation("urn:wordperch:author:" + segment(a.id), a.name, about, "authors/" + segment(a.id), Opds.ACQUISITION, cover = a.cover)
                    }
                }
                call.feed(out)
            }
            get("/authors/{id}") {
                val (library, access) = call.app() ?: return@get
                val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("author_not_found")
                val author = library.appAuthorDetail(access.principal, id)
                val out = feed("authors/" + Opds.segment(id), "author:" + Opds.segment(id), author.name, Opds.ACQUISITION)
                out.links += Triple("up", out.href("authors"), Opds.NAVIGATION)
                with(Opds) { author.books.forEach { out.book(it) } }
                call.feed(out)
            }
            get("/search.xml") {
                call.app() ?: return@get
                call.respondText(Opds.openSearch(base), ContentType.parse(Opds.SEARCH_TYPE + ";charset=utf-8"))
            }
            get("/search") {
                val (library, access) = call.app() ?: return@get
                val query = call.request.queryParameters["q"].orEmpty().trim()
                if (query.length > 100) throw ReaderFailure("invalid_catalog_query")
                val out = feed("search?q=" + Opds.segment(query), "search:" + Opds.segment(query), "Search: $query", Opds.ACQUISITION)
                out.links += Triple("up", out.href(""), Opds.NAVIGATION)
                if (query.isNotEmpty()) {
                    val found = library.appSearch(access.principal, query)
                    with(Opds) { (listOfNotNull(found.top) + found.books).distinctBy { it.id }.forEach { out.book(it) } }
                }
                call.feed(out)
            }
            get("/books/{id}/cover") {
                val (library, access) = call.app() ?: return@get
                val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("book_not_found")
                val cover = library.appCover(access.principal, id)
                call.respondBytes(cover.bytes, ContentType.parse(cover.type))
            }
            get("/books/{id}/file") {
                val (library, access) = call.app() ?: return@get
                val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("book_not_found")
                val (original, title) = library.appOriginal(access.principal, id)
                library.appDownloaded(access, id, title)
                call.response.header(HttpHeaders.ContentDisposition,
                    ContentDisposition.Attachment.withParameter(ContentDisposition.Parameters.FileName, Opds.fileName(title)).toString())
                call.response.header(HttpHeaders.ETag, "\"${original.sha256}\"")
                call.respond(LocalPathContent(original.path, ContentType.parse(Opds.EPUB)))
            }
        }
    }
}

private suspend fun ApplicationCall.respondRedirectToRoot(base: String) {
    response.header(HttpHeaders.Location, "$base/opds/")
    respond(HttpStatusCode.MovedPermanently)
}
