package wordperch.server.content

import org.w3c.dom.Element
import org.w3c.dom.Node
import wordperch.server.library.ReaderFailure
import java.io.ByteArrayOutputStream
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.util.Base64
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory

/** The text version of a book converted from FB2, and of a KEPUB with Kobo's spans taken out (#126). */
internal const val FB2_TEXT_VERSION = "wp-fb2-1"
internal const val KEPUB_TEXT_VERSION = "wp-kepub-1"

private const val FB2_NS = "http://www.gribuser.ru/xml/fictionbook/2.0"
private const val MAX_FB2_BYTES = 32 * 1024 * 1024
private const val MAX_BINARY_BYTES = 8 * 1024 * 1024
// Every entry of a converted EPUB carries the same time, so converting the same original twice gives the same bytes.
private const val ENTRY_TIME = 315_532_800_000L // 1980-01-01, the earliest a zip can say

/**
 * Ebook formats WordPerch reads by converting them, once, to the EPUB the reader already uses (#126). The original is kept
 * as it came, for Download original; the EPUB made from it is a cache that can always be made again, byte for byte.
 */
internal object Ebooks {
    enum class Format(val textVersion: String, val extension: String, val contentType: String) {
        /** An EPUB a Kobo made: every sentence in a `koboSpan`, the body in two wrappers. */
        KEPUB(KEPUB_TEXT_VERSION, ".kepub.epub", "application/epub+zip"),
        /** FictionBook 2: one XML file with its pictures inside, on its own or in a zip. */
        FB2(FB2_TEXT_VERSION, ".fb2", "application/x-fictionbook+xml"),
        FB2_ZIP(FB2_TEXT_VERSION, ".fb2.zip", "application/zip"),
    }

    /** A format to convert, null for anything else; a Kindle book is refused, with or without DRM. */
    fun format(path: Path): Format? {
        val head = Files.newInputStream(path).use { it.readNBytes(4096) }
        kindle(head)?.let { locked -> throw ReaderFailure(if (locked) "unsupported_ebook_drm" else "unsupported_kindle_book") }
        if (fb2Head(head)) return Format.FB2
        if (head.size < 4 || head[0] != 'P'.code.toByte() || head[1] != 'K'.code.toByte()) return null
        return runCatching {
            ZipFile(path.toFile()).use { zip ->
                val names = zip.entries().asSequence().take(4097).map { it.name }.toList()
                when {
                    zip.getEntry("mimetype") != null -> if (kobo(zip, names)) Format.KEPUB else null
                    names.size == 1 && names[0].lowercase().endsWith(".fb2") -> Format.FB2_ZIP
                    else -> null
                }
            }
        }.getOrNull()
    }

    /**
     * Whether [head] starts a Kindle book (a Palm database of type BOOKMOBI), and whether its text is encrypted.
     * Null when it isn't one.
     */
    internal fun kindle(head: ByteArray): Boolean? {
        if (head.size < 78 || String(head, 60, 8, Charsets.ISO_8859_1) != "BOOKMOBI") return null
        // The first record holds the PalmDOC header, whose bytes 12-13 say how the text is encrypted (0 for none).
        val first = ((head[78].toInt() and 0xff) shl 24) or ((head[79].toInt() and 0xff) shl 16) or
            ((head[80].toInt() and 0xff) shl 8) or (head[81].toInt() and 0xff)
        if (first < 0 || first + 14 > head.size) return false
        return ((head[first + 12].toInt() and 0xff) shl 8 or (head[first + 13].toInt() and 0xff)) != 0
    }

    private fun fb2Head(head: ByteArray): Boolean {
        val text = String(head, Charsets.ISO_8859_1)
        return text.trimStart('﻿', 'ï', '»', '¿', ' ', '\n', '\r', '\t').startsWith("<") && "<FictionBook" in text
    }

    /** A Kobo's EPUB marks its text with koboSpan spans; one in the first few chapters is enough to tell. */
    private fun kobo(zip: ZipFile, names: List<String>): Boolean = names.filter { it.lowercase().endsWith("html") }.take(8).any { name ->
        val entry = zip.getEntry(name)
        entry.size in 0..(1L shl 20) && zip.getInputStream(entry).use { it.readNBytes(1 shl 20) }.decodeToString().contains("koboSpan")
    }

    /** Converts [original] to an EPUB at [target], replacing what was there, the same bytes every time. */
    fun convert(original: Path, format: Format, target: Path) {
        val bytes = when (format) {
            Format.KEPUB -> Kepub.clean(original)
            Format.FB2 -> Fb2.epub(Files.newInputStream(original).use { it.readNBytes(MAX_FB2_BYTES + 1) }.also {
                if (it.size > MAX_FB2_BYTES) throw ReaderFailure("epub_size_limit")
            })
            Format.FB2_ZIP -> Fb2.epub(ZipFile(original.toFile()).use { zip ->
                val entry = zip.entries().nextElement()
                if (entry.size > MAX_FB2_BYTES) throw ReaderFailure("epub_size_limit")
                zip.getInputStream(entry).use { it.readNBytes(MAX_FB2_BYTES + 1) }.also { if (it.size > MAX_FB2_BYTES) throw ReaderFailure("epub_size_limit") }
            })
        }
        Files.createDirectories(target.parent)
        val temp = Files.createTempFile(target.parent, ".converting-", ".epub")
        try {
            Files.write(temp, bytes)
            Files.move(temp, target, ATOMIC_MOVE, REPLACE_EXISTING)
        } finally {
            Files.deleteIfExists(temp)
        }
    }

    /** An EPUB's entries, written with the mimetype first and stored, and every time the same. */
    internal fun zip(entries: List<Pair<String, ByteArray>>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            for ((name, data) in entries) {
                val entry = ZipEntry(name).apply { time = ENTRY_TIME }
                if (name == "mimetype") {
                    entry.method = ZipEntry.STORED
                    entry.size = data.size.toLong(); entry.compressedSize = data.size.toLong()
                    entry.crc = CRC32().apply { update(data) }.value
                }
                zip.putNextEntry(entry)
                zip.write(data)
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }
}

/** Takes a Kobo's own markup out of a KEPUB, leaving every other byte of every file as it was. */
internal object Kepub {
    fun clean(path: Path): ByteArray = ZipFile(path.toFile()).use { zip ->
        val entries = zip.entries().asSequence().toList()
        if (entries.size > 4096) throw ReaderFailure("epub_text_limit")
        val ordered = entries.sortedBy { if (it.name == "mimetype") 0 else 1 }
        Ebooks.zip(ordered.filterNot { it.isDirectory }.map { entry ->
            val data = zip.getInputStream(entry).use { it.readNBytes(64 * 1024 * 1024) }
            val name = entry.name.lowercase()
            entry.name to if (name.endsWith(".xhtml") || name.endsWith(".html") || name.endsWith(".htm")) unwrap(data.decodeToString()).encodeToByteArray() else data
        })
    }

    private val open = Regex("<(span|div)\\b([^>]*)>", RegexOption.IGNORE_CASE)
    private val kobo = Regex("""class\s*=\s*["'][^"']*\bkoboSpan\b|id\s*=\s*["'](book-columns|book-inner)["']""", RegexOption.IGNORE_CASE)

    /**
     * Removes each `koboSpan` span and the `book-columns` and `book-inner` divs, keeping what they hold. Spans and divs
     * are matched by depth, so a closing tag goes only with the opening tag it belongs to.
     */
    internal fun unwrap(html: String): String {
        val out = StringBuilder(html.length)
        val stacks = mapOf("span" to ArrayDeque<Boolean>(), "div" to ArrayDeque<Boolean>())
        var i = 0
        while (i < html.length) {
            val lt = html.indexOf('<', i)
            if (lt < 0) { out.append(html, i, html.length); break }
            out.append(html, i, lt)
            // Comments and CDATA pass through whole.
            for ((start, end) in listOf("<!--" to "-->", "<![CDATA[" to "]]>")) if (html.startsWith(start, lt)) {
                val close = html.indexOf(end, lt).let { if (it < 0) html.length else it + end.length }
                out.append(html, lt, close); i = close
            }
            if (i > lt) continue
            val gt = html.indexOf('>', lt).let { if (it < 0) html.length - 1 else it }
            val tag = html.substring(lt, gt + 1)
            val closing = Regex("^</\\s*(span|div)\\s*>$", RegexOption.IGNORE_CASE).find(tag)
            val opening = open.matchEntire(tag)
            when {
                closing != null -> {
                    val stack = stacks.getValue(closing.groupValues[1].lowercase())
                    if (stack.removeLastOrNull() != true) out.append(tag)
                }
                opening != null && !tag.endsWith("/>") -> {
                    val drop = kobo.containsMatchIn(opening.groupValues[2])
                    stacks.getValue(opening.groupValues[1].lowercase()).addLast(drop)
                    if (!drop) out.append(tag)
                }
                else -> out.append(tag)
            }
            i = gt + 1
        }
        return out.toString()
    }
}

/**
 * Converts a FictionBook 2 file to an EPUB 3: a chapter for each top-level section of the main body (or of the one
 * section that holds them all), section titles as headings, its pictures from the binaries, and its notes body as
 * footnotes the chapters link to. Built from the FB2 format's own elements, nothing else.
 */
internal object Fb2 {
    private class Book(val root: Element) {
        val images = LinkedHashMap<String, Pair<String, ByteArray>>() // id -> (file name, bytes)
        val noteIds = HashSet<String>()
        var noteFile = "notes.xhtml"
    }

    fun epub(bytes: ByteArray): ByteArray {
        val doc = try {
            DocumentBuilderFactory.newInstance().apply {
                isNamespaceAware = true
                isXIncludeAware = false
                setExpandEntityReferences(false)
                setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
                setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
                setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "")
                setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "")
            }.newDocumentBuilder().apply { setErrorHandler(null) }.parse(bytes.inputStream())
        } catch (e: Exception) {
            throw ReaderFailure("invalid_fb2")
        }
        val root = doc.documentElement
        if (root.localName != "FictionBook") throw ReaderFailure("invalid_fb2")
        val book = Book(root)

        // Pictures: each binary with an image type, under a name made from its id.
        var total = 0L
        for (bin in children(root, "binary")) {
            val id = bin.getAttribute("id").takeIf { it.isNotBlank() } ?: continue
            val type = bin.getAttribute("content-type").lowercase()
            val ext = when (type) { "image/jpeg", "image/jpg" -> "jpg"; "image/png" -> "png"; "image/gif" -> "gif"; else -> continue }
            val data = runCatching { Base64.getMimeDecoder().decode(bin.textContent.trim()) }.getOrNull() ?: continue
            if (data.size > MAX_BINARY_BYTES) continue
            total += data.size
            if (total > MAX_FB2_BYTES) throw ReaderFailure("epub_size_limit")
            val name = "image-%03d-%s.%s".format(book.images.size + 1, id.replace(Regex("[^A-Za-z0-9_-]"), "").take(40), ext)
            book.images[id] = name to data
        }

        val bodies = children(root, "body")
        val main = bodies.firstOrNull { it.getAttribute("name").isEmpty() } ?: bodies.firstOrNull() ?: throw ReaderFailure("invalid_fb2")
        val notes = bodies.filter { it !== main }
        for (body in notes) for (section in descendants(body, "section")) section.getAttribute("id").takeIf { it.isNotEmpty() }?.let(book.noteIds::add)

        // Chapters: the main body's top-level sections, or the sections inside a single one that holds them all.
        val sections = children(main, "section").let { top -> if (top.size == 1 && children(top[0], "section").size > 1) children(top[0], "section") else top }
        val lead = children(main).filter { it.localName in setOf("title", "epigraph", "image") }
        val chapters = mutableListOf<Pair<String, String>>() // file, xhtml body
        if (sections.isEmpty()) {
            chapters += "chapter-001.xhtml" to buildString { for (child in children(main)) block(child, book, 1, this) }
        } else {
            sections.forEachIndexed { index, section ->
                val html = StringBuilder()
                // What comes before the first section (the body's title, its epigraphs) opens the first chapter.
                if (index == 0) for (child in lead) block(child, book, 1, html)
                section(section, book, if (index == 0 && lead.any { it.localName == "title" }) 2 else 1, html)
                chapters += "chapter-%03d.xhtml".format(index + 1) to html.toString()
            }
        }
        val notesHtml = StringBuilder()
        for (body in notes) {
            children(body, "title").forEach { block(it, book, 1, notesHtml) }
            for (section in children(body, "section")) {
                val id = section.getAttribute("id")
                notesHtml.append("<aside epub:type=\"footnote\"").append(if (id.isNotEmpty()) " id=\"${attr(id)}\"" else "").append('>')
                for (child in children(section)) block(child, book, 3, notesHtml)
                notesHtml.append("</aside>\n")
            }
        }

        val info = children(root, "description").firstOrNull()?.let { children(it, "title-info").firstOrNull() }
        val title = info?.let { children(it, "book-title").firstOrNull()?.textContent?.let(::clean) }?.takeIf { it.isNotEmpty() } ?: "Untitled"
        val authors = info?.let { children(it, "author") }.orEmpty().mapNotNull { a ->
            listOf("first-name", "middle-name", "last-name").mapNotNull { n -> children(a, n).firstOrNull()?.textContent?.let(::clean)?.takeIf(String::isNotEmpty) }
                .joinToString(" ").ifEmpty { children(a, "nickname").firstOrNull()?.textContent?.let(::clean).orEmpty() }.takeIf { it.isNotEmpty() }
        }
        val language = info?.let { children(it, "lang").firstOrNull()?.textContent?.let(::clean) }?.takeIf { it.matches(Regex("[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*")) } ?: "und"
        val publisher = children(root, "description").firstOrNull()?.let { children(it, "publish-info").firstOrNull() }
            ?.let { children(it, "publisher").firstOrNull()?.textContent?.let(::clean) }?.takeIf { it.isNotEmpty() }
        val cover = info?.let { children(it, "coverpage").firstOrNull() }?.let { descendants(it, "image").firstOrNull() }
            ?.let { href(it)?.removePrefix("#") }?.let { book.images[it]?.first }

        val files = mutableListOf<Pair<String, ByteArray>>()
        files += "mimetype" to "application/epub+zip".encodeToByteArray()
        files += "META-INF/container.xml" to """<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>
""".encodeToByteArray()
        val spine = chapters.map { it.first } + if (notesHtml.isNotEmpty()) listOf(book.noteFile) else emptyList()
        files += "OEBPS/content.opf" to buildString {
            append("""<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:wordperch:fb2:${sha256(bytes).take(32)}</dc:identifier>
<dc:title>${text(title)}</dc:title>
""")
            for (a in authors) append("<dc:creator>${text(a)}</dc:creator>\n")
            append("<dc:language>${text(language)}</dc:language>\n")
            publisher?.let { append("<dc:publisher>${text(it)}</dc:publisher>\n") }
            append("<meta property=\"dcterms:modified\">2000-01-01T00:00:00Z</meta>\n</metadata>\n<manifest>\n")
            append("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n")
            spine.forEachIndexed { i, f -> append("<item id=\"c${i + 1}\" href=\"text/$f\" media-type=\"application/xhtml+xml\"/>\n") }
            book.images.values.forEachIndexed { i, (name, _) ->
                val type = when (name.substringAfterLast('.')) { "png" -> "image/png"; "gif" -> "image/gif"; else -> "image/jpeg" }
                append("<item id=\"i${i + 1}\" href=\"images/$name\" media-type=\"$type\"${if (name == cover) " properties=\"cover-image\"" else ""}/>\n")
            }
            append("</manifest>\n<spine>\n")
            spine.forEachIndexed { i, f -> append("<itemref idref=\"c${i + 1}\"${if (f == book.noteFile) " linear=\"no\"" else ""}/>\n") }
            append("</spine>\n</package>\n")
        }.encodeToByteArray()
        files += "OEBPS/nav.xhtml" to page(title, buildString {
            append("<nav epub:type=\"toc\"><ol>")
            chapters.forEachIndexed { i, (f, _) ->
                val heading = sections.getOrNull(i)?.let { s -> children(s, "title").firstOrNull()?.textContent?.let(::clean) }?.takeIf { it.isNotEmpty() } ?: "Chapter ${i + 1}"
                append("<li><a href=\"text/$f\">${text(heading)}</a></li>")
            }
            append("</ol></nav>")
        }).encodeToByteArray()
        for ((f, html) in chapters) files += "OEBPS/text/$f" to page(title, html).encodeToByteArray()
        if (notesHtml.isNotEmpty()) files += "OEBPS/text/${book.noteFile}" to page("Notes", notesHtml.toString()).encodeToByteArray()
        for ((name, data) in book.images.values) files += "OEBPS/images/$name" to data
        return Ebooks.zip(files)
    }

    private fun page(title: String, body: String) = """<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>${text(title)}</title></head>
<body>
$body
</body></html>
"""

    /** A section: its title as a heading at [depth], then its content, its own sections one level deeper. */
    private fun section(section: Element, book: Book, depth: Int, out: StringBuilder) {
        val id = section.getAttribute("id")
        if (id.isNotEmpty()) out.append("<section id=\"${attr(id)}\">") else out.append("<section>")
        for (child in children(section)) {
            if (child.localName == "section") section(child, book, depth + 1, out) else block(child, book, depth, out)
        }
        out.append("</section>\n")
    }

    /** One block element of a section, as XHTML. */
    private fun block(el: Element, book: Book, depth: Int, out: StringBuilder) {
        val level = depth.coerceIn(1, 6)
        when (el.localName) {
            "title" -> {
                val lines = children(el, "p").map { inline(it, book) }.filter { it.isNotBlank() }
                if (lines.isNotEmpty()) out.append("<h$level>").append(lines.joinToString("<br/>")).append("</h$level>\n")
            }
            "subtitle" -> out.append("<h${(level + 1).coerceAtMost(6)}>").append(inline(el, book)).append("</h${(level + 1).coerceAtMost(6)}>\n")
            "p" -> out.append("<p>").append(inline(el, book)).append("</p>\n")
            "empty-line" -> out.append("<div class=\"space\"></div>\n")
            "image" -> image(el, book)?.let { out.append("<div class=\"figure\">$it</div>\n") }
            "epigraph" -> {
                out.append("<blockquote epub:type=\"epigraph\">")
                for (child in children(el)) block(child, book, depth, out)
                out.append("</blockquote>\n")
            }
            "cite" -> {
                out.append("<blockquote>")
                for (child in children(el)) block(child, book, depth, out)
                out.append("</blockquote>\n")
            }
            "text-author" -> out.append("<p class=\"author\">").append(inline(el, book)).append("</p>\n")
            "poem" -> {
                out.append("<div class=\"poem\">")
                for (child in children(el)) when (child.localName) {
                    "stanza" -> {
                        out.append("<div class=\"stanza\">")
                        for (line in children(child)) when (line.localName) {
                            "v" -> out.append("<p class=\"verse\">").append(inline(line, book)).append("</p>")
                            else -> block(line, book, depth + 1, out)
                        }
                        out.append("</div>\n")
                    }
                    "title" -> block(child, book, depth + 1, out)
                    else -> block(child, book, depth, out)
                }
                out.append("</div>\n")
            }
            // A table reads a row at a time, its cells apart, since the reading text has no columns.
            "table" -> for (row in children(el, "tr")) {
                val cells = children(row).filter { it.localName in setOf("td", "th") }.map { inline(it, book) }
                if (cells.isNotEmpty()) out.append("<p class=\"row\">").append(cells.joinToString(" · ")).append("</p>\n")
            }
            "section" -> section(el, book, depth + 1, out)
            "annotation" -> for (child in children(el)) block(child, book, depth, out)
            else -> Unit
        }
    }

    /** A paragraph's words, with emphasis, notes, links and pictures. */
    private fun inline(el: Element, book: Book): String = buildString {
        for (node in nodes(el)) when (node) {
            is Element -> when (node.localName) {
                "emphasis" -> append("<em>").append(inline(node, book)).append("</em>")
                "strong" -> append("<strong>").append(inline(node, book)).append("</strong>")
                "strikethrough" -> append("<s>").append(inline(node, book)).append("</s>")
                "sub" -> append("<sub>").append(inline(node, book)).append("</sub>")
                "sup" -> append("<sup>").append(inline(node, book)).append("</sup>")
                "code" -> append("<code>").append(inline(node, book)).append("</code>")
                "image" -> image(node, book)?.let(::append)
                "a" -> {
                    val href = href(node).orEmpty()
                    val target = href.removePrefix("#")
                    when {
                        href.startsWith("#") && (node.getAttribute("type") == "note" || target in book.noteIds) ->
                            append("<sup><a epub:type=\"noteref\" href=\"${attr(book.noteFile + "#" + target)}\">").append(inline(node, book)).append("</a></sup>")
                        href.startsWith("http://") || href.startsWith("https://") -> append("<a href=\"${attr(href)}\">").append(inline(node, book)).append("</a>")
                        else -> append(inline(node, book))
                    }
                }
                else -> append(inline(node, book))
            }
            else -> if (node.nodeType == Node.TEXT_NODE || node.nodeType == Node.CDATA_SECTION_NODE) append(text(node.nodeValue))
        }
    }

    private fun image(el: Element, book: Book): String? {
        val id = href(el)?.takeIf { it.startsWith("#") }?.drop(1) ?: return null
        val (name, _) = book.images[id] ?: return null
        val alt = el.getAttribute("alt")
        return "<img src=\"../images/$name\" alt=\"${attr(alt)}\"/>"
    }

    private fun href(el: Element): String? = (0 until el.attributes.length).map { el.attributes.item(it) }
        .firstOrNull { it.localName == "href" || it.nodeName.endsWith(":href") || it.nodeName == "href" }?.nodeValue

    private fun nodes(el: Element): List<Node> = (0 until el.childNodes.length).map { el.childNodes.item(it) }
    private fun children(el: Element, name: String? = null): List<Element> =
        nodes(el).filterIsInstance<Element>().filter { name == null || it.localName == name }
    private fun descendants(el: Element, name: String): List<Element> =
        el.getElementsByTagNameNS("*", name).let { list -> (0 until list.length).map { list.item(it) as Element } }

    private fun clean(s: String) = s.replace(Regex("\\s+"), " ").trim()
    private fun text(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        .filter { it == '\t' || it == '\n' || it == '\r' || it >= ' ' }
    private fun attr(s: String) = text(s).replace("\"", "&quot;")

}
