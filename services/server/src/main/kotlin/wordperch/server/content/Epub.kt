package wordperch.server.content

import wordperch.server.library.*

import kotlinx.serialization.Serializable
import org.jsoup.Jsoup
import java.net.URI
import java.nio.file.Path
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory
import org.w3c.dom.Element

internal const val MAX_EPUB_BYTES = 32L * 1024 * 1024
/** The largest original kept: a comic's pictures take far more room than a book's text (#125). */
internal const val MAX_ORIGINAL_BYTES = 512L * 1024 * 1024
private const val MAX_TEXT_ENTRY = 1024 * 1024
private const val MAX_TEXT_TOTAL = 8 * MAX_TEXT_ENTRY
private const val CONTAINER_NS = "urn:oasis:names:tc:opendocument:xmlns:container"
private const val OPF_NS = "http://www.idpf.org/2007/opf"
private const val DC_NS = "http://purl.org/dc/elements/1.1/"
private val whitespace = Regex("[\\p{Z}\\s]+")
private val blockTags = setOf("p", "h1", "h2", "h3", "h4", "h5", "h6", "div", "li", "pre", "blockquote", "section", "article")

private val epubLog = org.slf4j.LoggerFactory.getLogger("wordperch.server.content.Epub")

/** Rejects a book that isn't a readable EPUB, logging which check it failed (structure only, never its text). */
private fun invalid(why: String): Nothing {
    epubLog.warn("EPUB rejected: {}", why.take(300))
    throw ReaderFailure("invalid_epub")
}

internal fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(bytes).toHexString()

internal class Epub private constructor(private val archive: ZipFile) {
    private var remaining = MAX_TEXT_TOTAL

    private fun text(path: String): ByteArray {
        val entry = archive.getEntry(path) ?: invalid("missing entry $path")
        if (entry.isDirectory || entry.size !in 0..MAX_TEXT_ENTRY.toLong()) throw ReaderFailure("epub_text_limit")
        val bytes = archive.getInputStream(entry).use { it.readNBytes(MAX_TEXT_ENTRY + 1) }
        remaining -= bytes.size
        if (bytes.size > MAX_TEXT_ENTRY || remaining < 0) throw ReaderFailure("epub_text_limit")
        return bytes
    }

    private fun xml(path: String): Element {
        val factory = DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = true
            isXIncludeAware = false
            setExpandEntityReferences(false)
            setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
            setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
            setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "")
            setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "")
        }
        return factory.newDocumentBuilder().parse(text(path).inputStream()).documentElement
    }

    /**
     * One chapter's reading text, and where its headings, emphasis, note references and pictures fall in that text.
     * The text is exactly what anchors point into; the markup only describes it, so it can change without moving a note.
     */
    private fun chapter(archivePath: String, withMarkup: Boolean = false): Pair<String, List<Markup>> {
        val html = Jsoup.parse(text(archivePath).decodeToString(throwOnInvalidSequence = true))
        html.select("script, style, template, noscript, svg, math, iframe, object, [hidden]").remove()
        val body = html.body()
        val blocks = mutableListOf<String>()
        val current = StringBuilder()
        // Markup found in the block being gathered, at raw offsets into [current], and placed once the block is.
        class Raw(val kind: String, val start: Int, var end: Int, val target: String? = null, val alt: String? = null)
        val raw = mutableListOf<Raw>()
        val open = HashMap<org.jsoup.nodes.Node, Raw>()
        val marks = mutableListOf<Markup>()
        val figures = mutableListOf<Pair<Int, Raw>>()
        var heading: String? = null
        // An epigraph: what the book marks as one, or a short quotation that opens the chapter before its prose.
        var epigraph: org.jsoup.nodes.Node? = null
        var prose = 0
        var at = 0
        fun flush() {
            val (normalized, map) = normalize(current.toString())
            if (normalized.isNotEmpty()) {
                val base = if (blocks.isEmpty()) 0 else at + 2
                if (withMarkup) {
                    heading?.let { marks.add(Markup(base, base + normalized.length, "heading", level = it.drop(1).toIntOrNull())) }
                    if (epigraph != null && heading == null) marks.add(Markup(base, base + normalized.length, "epigraph"))
                    else if (heading == null) prose++
                    for (r in raw) {
                        val from = map[r.start.coerceAtMost(map.size - 1)]; val to = map[r.end.coerceAtMost(map.size - 1)]
                        if (to > from) marks.add(Markup(base + from, base + to, r.kind, target = r.target))
                    }
                }
                blocks.add(normalized)
                at = base + normalized.length
            }
            raw.clear()
            current.clear()
        }
        body.traverse(object : org.jsoup.select.NodeVisitor {
            override fun head(node: org.jsoup.nodes.Node, depth: Int) {
                when (node) {
                    is org.jsoup.nodes.TextNode -> current.append(node.wholeText)
                    is ElementNode -> {
                        val name = node.normalName()
                        if (name in blockTags || name == "br") flush()
                        if (!withMarkup) return
                        if (name.length == 2 && name[0] == 'h' && name[1] in '1'..'6') heading = name
                        val type = node.attr("epub:type") + " " + node.attr("role")
                        if (epigraph == null && ("epigraph" in type || "epigraph" in node.className().lowercase() ||
                                (name == "blockquote" && prose == 0 && node.text().length < 400))) epigraph = node
                        val kind = when {
                            name == "a" && ("noteref" in type || (node.attr("href").contains('#') &&
                                (node.parent()?.normalName() == "sup" || node.selectFirst("sup") != null))) -> "note"
                            name in setOf("em", "i", "cite") -> "em"
                            name in setOf("strong", "b") -> "strong"
                            else -> null
                        }
                        if (kind != null) Raw(kind, current.length, current.length, node.attr("href").takeIf { kind == "note" }).also { open[node] = it; raw.add(it) }
                        if (name == "img" || name == "image") {
                            val src = node.attr("src").ifEmpty { node.attr("xlink:href").ifEmpty { node.attr("href") } }
                            resolve(archivePath, src)?.let { figures.add(blocks.size to Raw("figure", 0, 0, it, node.attr("alt").take(300))) }
                        }
                    }
                }
            }

            override fun tail(node: org.jsoup.nodes.Node, depth: Int) {
                if (node !is ElementNode) return
                open.remove(node)?.let { it.end = current.length }
                val name = node.normalName()
                if (name in blockTags || node === epigraph) flush()
                if (node === epigraph) epigraph = null
                if (name == heading) heading = null
            }
        })
        flush()
        val content = blocks.joinToString("\n\n")
        if (!withMarkup) return content to emptyList()
        // A picture sits where the block after it begins, or at the chapter's end.
        var offset = 0
        val starts = blocks.map { b -> offset.also { offset += b.length + 2 } }
        for ((index, r) in figures) {
            val place = starts.getOrNull(index) ?: content.length
            marks.add(Markup(place, place, "figure", image = r.target, alt = r.alt?.takeIf { it.isNotBlank() }))
        }
        return content to marks.sortedBy { it.start }
    }

    /** Collapses whitespace as the reading text does, with where each raw character landed. */
    private fun normalize(raw: String): Pair<String, IntArray> {
        val out = StringBuilder(raw.length)
        val map = IntArray(raw.length + 1)
        var i = 0
        for (m in whitespace.findAll(raw)) {
            while (i < m.range.first) { map[i] = out.length; out.append(raw[i]); i++ }
            while (i <= m.range.last) { map[i] = out.length; i++ }
            out.append(' ')
        }
        while (i < raw.length) { map[i] = out.length; out.append(raw[i]); i++ }
        map[raw.length] = out.length
        val lead = if (out.startsWith(' ')) 1 else 0
        val trail = if (out.length > lead && out.endsWith(' ')) 1 else 0
        val text = out.substring(lead, out.length - trail)
        for (k in map.indices) map[k] = (map[k] - lead).coerceIn(0, text.length)
        return text to map
    }

    /** An archive path for [src] as written in the chapter at [from], or null when it leaves the book. */
    private fun resolve(from: String, src: String): String? {
        if (src.isBlank() || src.contains(':')) return null
        val parts = from.substringBeforeLast('/', "").split('/').filter { it.isNotEmpty() }.toMutableList()
        for (part in java.net.URLDecoder.decode(src.substringBefore('#'), Charsets.UTF_8).split('/')) {
            when (part) { "", "." -> Unit; ".." -> if (parts.isEmpty()) return null else parts.removeAt(parts.size - 1); else -> parts.add(part) }
        }
        return parts.joinToString("/").takeIf(::safePath)
    }

    /** The chapter at [href] (as the manifest gives it) with its markup; note references carry their note's words. */
    private fun markup(href: String): List<Markup> {
        val opf = rootfile()
        val archivePath = opf.substringBeforeLast('/', "").let { dir -> if (dir.isEmpty()) href else "$dir/$href" }
        val (_, marks) = chapter(archivePath, withMarkup = true)
        val docs = HashMap<String, org.jsoup.nodes.Document>()
        fun noteText(target: String): String? {
            val file = if (target.startsWith('#')) archivePath else resolve(archivePath, target) ?: return null
            val id = target.substringAfter('#', "").ifEmpty { return null }
            val doc = docs.getOrPut(file) { Jsoup.parse(text(file).decodeToString()) }
            var el = doc.getElementById(java.net.URLDecoder.decode(id, Charsets.UTF_8)) ?: return null
            // A bare anchor or a short label points into the paragraph or list item that holds the note.
            while (el.text().length < 12 && el.parent() != null && el.parent()!!.normalName() != "body") el = el.parent()!!
            return el.text().replace(whitespace, " ").trim().take(800).takeIf { it.isNotEmpty() }
        }
        return marks.map { m -> if (m.kind == "note") m.copy(note = runCatching { m.target?.let(::noteText) }.getOrNull(), target = null) else m }
    }

    /** A picture's bytes and media type, when the book lists it as an image. */
    private fun image(path: String): Pair<ByteArray, String>? {
        val opf = rootfile()
        val dir = opf.substringBeforeLast('/', "")
        val doc = xml(opf)
        val item = doc.getElementsByTagNameNS(OPF_NS, "item").let { nodes -> (0 until nodes.length).map { nodes.item(it) as Element } }
            .firstOrNull { resolve(if (dir.isEmpty()) "x" else "$dir/x", it.getAttribute("href")) == path } ?: return null
        val type = item.getAttribute("media-type").takeIf { it in setOf("image/jpeg", "image/png", "image/gif", "image/webp") } ?: return null
        val entry = archive.getEntry(path) ?: return null
        if (entry.size !in 1..MAX_IMAGE_BYTES) return null
        return archive.getInputStream(entry).use { it.readNBytes(MAX_IMAGE_BYTES.toInt() + 1) }.takeIf { it.size <= MAX_IMAGE_BYTES } ?.let { it to type }
    }

    private fun rootfile(): String {
        val container = xml("META-INF/container.xml")
        val root = container.getElementsByTagNameNS(CONTAINER_NS, "rootfile").item(0) as? Element ?: invalid("no rootfile in container.xml")
        return root.getAttribute("full-path").takeIf(::safePath) ?: invalid("unsafe rootfile path")
    }

    private fun publication(): EpubPublication {
        val entries = archive.entries().asSequence().take(4097).toList()
        if (entries.size > 4096) throw ReaderFailure("epub_text_limit")
        if (entries.any { !safePath(it.name) } || entries.map(ZipEntry::getName).toSet().size != entries.size) {
            invalid("unsafe or duplicate entry names")
        }
        if (entries.firstOrNull()?.name != "mimetype" || text("mimetype").decodeToString() != "application/epub+zip") {
            throw ReaderFailure("unsupported_epub")
        }
        if (archive.getEntry("META-INF/encryption.xml") != null) throw ReaderFailure("unsupported_epub_encryption")
        val container = xml("META-INF/container.xml")
        val root = container.getElementsByTagNameNS(CONTAINER_NS, "rootfile").item(0) as? Element
            ?: invalid("no rootfile in container.xml")
        val opfPath = root.getAttribute("full-path").takeIf(::safePath) ?: invalid("unsafe rootfile path")
        val opf = xml(opfPath)
        if (opf.getElementsByTagNameNS(OPF_NS, "meta").let { nodes ->
                (0 until nodes.length).map { nodes.item(it) as Element }.any {
                    it.getAttribute("property") == "rendition:layout" && it.textContent.trim() == "pre-paginated"
                }
            }) throw ReaderFailure("unsupported_epub")
        val manifest = opf.getElementsByTagNameNS(OPF_NS, "item").let { nodes ->
            (0 until nodes.length).map { nodes.item(it) as Element }.associateBy { it.getAttribute("id") }
        }
        val spine = opf.getElementsByTagNameNS(OPF_NS, "itemref")
        if (spine.length !in 1..2048) invalid("spine has ${spine.length} items")
        val resources = (0 until spine.length).map { index ->
            val ref = spine.item(index) as Element
            val item = manifest[ref.getAttribute("idref")] ?: invalid("spine item ${ref.getAttribute("idref")} not in manifest")
            if (item.getAttribute("media-type") !in setOf("application/xhtml+xml", "text/html")) {
                throw ReaderFailure("unsupported_epub")
            }
            // Real books often leave characters such as [ ] or spaces unescaped in their hrefs; escape them as readers do.
            val rawHref = URI(item.getAttribute("href").replace(Regex("[^A-Za-z0-9\\-._~!$&'()*+,;=:@/%?#]")) { m ->
                m.value.encodeToByteArray().joinToString("") { b -> "%" + (b.toInt() and 0xff).toString(16).uppercase().padStart(2, '0') }
            })
            if (rawHref.scheme != null || rawHref.rawAuthority != null || rawHref.rawQuery != null || rawHref.rawFragment != null) {
                invalid("href ${item.getAttribute("href")} has a scheme, query or fragment")
            }
            val href = rawHref.path.takeIf(::safePath) ?: invalid("unsafe href ${rawHref.path}")
            val archivePath = opfPath.substringBeforeLast('/', "").let { dir -> if (dir.isEmpty()) href else "$dir/$href" }
            val content = chapter(archivePath).first
            ReadingResource(href, content, content.length, sha256(content.encodeToByteArray()))
        }.also { resources ->
            if (resources.none { it.text.isNotEmpty() } || resources.map { it.href }.toSet().size != resources.size) {
                throw ReaderFailure("unsupported_epub")
            }
        }
        return EpubPublication(resources, metadata(opf))
    }

    private fun metadata(opf: Element): PublicationMetadata {
        fun fields(name: String, limit: Int): List<String> {
            val nodes = opf.getElementsByTagNameNS(DC_NS, name)
            return (0 until minOf(nodes.length, 64)).mapNotNull { index ->
                val value = nodes.item(index).textContent.replace(whitespace, " ").trim()
                value.takeIf { it.length in 1..256 && it.none(Char::isISOControl) }
            }.distinct().take(limit)
        }
        return PublicationMetadata(fields("title", 1).firstOrNull(), fields("creator", 16),
            fields("language", 8), fields("publisher", 1).firstOrNull())
    }

    companion object {
        fun read(path: Path): List<ReadingResource> = readPublication(path).resources

        /** Headings, emphasis, notes and pictures for one chapter of an already verified book. */
        fun markup(path: Path, href: String): List<Markup> = try {
            ZipFile(path.toFile()).use { Epub(it).markup(href) }
        } catch (error: Exception) {
            // A chapter the book doesn't have, or can't be read again, shows as plain text.
            emptyList()
        }

        fun image(path: Path, entry: String): Pair<ByteArray, String>? = try {
            ZipFile(path.toFile()).use { Epub(it).image(entry) }
        } catch (error: Exception) {
            null
        }

        fun readPublication(path: Path): EpubPublication = try {
            ZipFile(path.toFile()).use { Epub(it).publication() }
        } catch (error: ReaderFailure) {
            throw error
        } catch (error: java.io.IOException) {
            invalid("unreadable: $error")
        } catch (error: java.net.URISyntaxException) {
            invalid("bad href: ${error.message}")
        } catch (error: org.xml.sax.SAXException) {
            invalid("bad XML: ${error.message}")
        }

        private fun safePath(path: String): Boolean =
            path.isNotEmpty() && !path.startsWith('/') && '\\' !in path && ':' !in path &&
                '\u0000' !in path && path.trimEnd('/').split('/').none { it.isEmpty() || it == "." || it == ".." }
    }
}

private typealias ElementNode = org.jsoup.nodes.Element

/**
 * Something the plain reading text doesn't show by itself: a heading ([level] 1 to 6), an "epigraph", emphasis ("em", "strong"),
 * a note reference with its note's words, or a picture ("figure", [start] == [end]) with its archive path and alt text.
 */
@Serializable internal data class Markup(
    val start: Int, val end: Int, val kind: String, val level: Int? = null, val note: String? = null,
    val image: String? = null, val alt: String? = null, @kotlinx.serialization.Transient val target: String? = null,
)
@Serializable internal data class ChapterMarkup(val href: String, val marks: List<Markup>)

internal const val MAX_IMAGE_BYTES = 8L * 1024 * 1024

internal data class EpubPublication(val resources: List<ReadingResource>, val metadata: PublicationMetadata)
@Serializable internal data class PublicationMetadata(
    val title: String?, val creators: List<String>, val languages: List<String>, val publisher: String?,
)
@Serializable internal data class PublicationMetadataExport(
    val format: String, val sourceSha256: String, val textVersion: String, val publication: PublicationMetadata,
)

@Serializable internal data class ReadingResource(val href: String, val text: String, val utf16Length: Int, val textSha256: String)
@Serializable internal data class ReadingCopy(
    val editionId: String,
    val title: String,
    val sourceSha256: String,
    val textVersion: String,
    /**
     * "pdf" for a text PDF, which also reads in its original layout; "pdf-scan" for one read only that way (#124);
     * "comic" for a comic or manga, read page by page (#125).
     */
    val layout: String? = null,
    /**
     * "another_edition" when the reader's place was in another edition of this book and its text isn't in this one
     * word for word: they open at the section with the same title, else at the start, and are told so (#188).
     */
    val placeNotice: String? = null,
)
