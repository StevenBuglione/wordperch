package wordperch.server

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
private const val MAX_TEXT_ENTRY = 1024 * 1024
private const val MAX_TEXT_TOTAL = 8 * MAX_TEXT_ENTRY
private const val CONTAINER_NS = "urn:oasis:names:tc:opendocument:xmlns:container"
private const val OPF_NS = "http://www.idpf.org/2007/opf"
private const val DC_NS = "http://purl.org/dc/elements/1.1/"
private val whitespace = Regex("[\\p{Z}\\s]+")
private val blockTags = setOf("p", "h1", "h2", "h3", "h4", "h5", "h6", "div", "li", "pre", "blockquote", "section", "article")

internal fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(bytes).toHexString()

internal class Epub private constructor(private val archive: ZipFile) {
    private var remaining = MAX_TEXT_TOTAL

    private fun text(path: String): ByteArray {
        val entry = archive.getEntry(path) ?: throw ReaderFailure("invalid_epub")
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

    private fun publication(): EpubPublication {
        val entries = archive.entries().asSequence().take(4097).toList()
        if (entries.size > 4096) throw ReaderFailure("epub_text_limit")
        if (entries.any { !safePath(it.name) } || entries.map(ZipEntry::getName).toSet().size != entries.size) {
            throw ReaderFailure("invalid_epub")
        }
        if (entries.firstOrNull()?.name != "mimetype" || text("mimetype").decodeToString() != "application/epub+zip") {
            throw ReaderFailure("unsupported_epub")
        }
        if (archive.getEntry("META-INF/encryption.xml") != null) throw ReaderFailure("unsupported_epub_encryption")
        val container = xml("META-INF/container.xml")
        val root = container.getElementsByTagNameNS(CONTAINER_NS, "rootfile").item(0) as? Element
            ?: throw ReaderFailure("invalid_epub")
        val opfPath = root.getAttribute("full-path").takeIf(::safePath) ?: throw ReaderFailure("invalid_epub")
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
        if (spine.length !in 1..2048) throw ReaderFailure("invalid_epub")
        val resources = (0 until spine.length).map { index ->
            val ref = spine.item(index) as Element
            val item = manifest[ref.getAttribute("idref")] ?: throw ReaderFailure("invalid_epub")
            if (item.getAttribute("media-type") !in setOf("application/xhtml+xml", "text/html")) {
                throw ReaderFailure("unsupported_epub")
            }
            val rawHref = URI(item.getAttribute("href"))
            if (rawHref.scheme != null || rawHref.rawAuthority != null || rawHref.rawQuery != null || rawHref.rawFragment != null) {
                throw ReaderFailure("invalid_epub")
            }
            val href = rawHref.path.takeIf(::safePath) ?: throw ReaderFailure("invalid_epub")
            val archivePath = opfPath.substringBeforeLast('/', "").let { dir -> if (dir.isEmpty()) href else "$dir/$href" }
            val html = Jsoup.parse(text(archivePath).decodeToString(throwOnInvalidSequence = true))
            html.select("script, style, template, noscript, svg, math, iframe, object, [hidden]").remove()
            val body = html.body()
            val blocks = mutableListOf<String>()
            val current = StringBuilder()
            fun flush() {
                val normalized = current.toString().replace(whitespace, " ").trim()
                if (normalized.isNotEmpty()) blocks.add(normalized)
                current.clear()
            }
            body.traverse(object : org.jsoup.select.NodeVisitor {
                override fun head(node: org.jsoup.nodes.Node, depth: Int) {
                    when (node) {
                        is org.jsoup.nodes.TextNode -> current.append(node.wholeText)
                        is ElementNode -> if (node.normalName() in blockTags || node.normalName() == "br") flush()
                    }
                }

                override fun tail(node: org.jsoup.nodes.Node, depth: Int) {
                    if (node is ElementNode && node.normalName() in blockTags) flush()
                }
            })
            flush()
            val content = blocks.joinToString("\n\n")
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

        fun readPublication(path: Path): EpubPublication = try {
            ZipFile(path.toFile()).use { Epub(it).publication() }
        } catch (error: ReaderFailure) {
            throw error
        } catch (_: java.io.IOException) {
            throw ReaderFailure("invalid_epub")
        } catch (_: java.net.URISyntaxException) {
            throw ReaderFailure("invalid_epub")
        } catch (_: org.xml.sax.SAXException) {
            throw ReaderFailure("invalid_epub")
        }

        private fun safePath(path: String): Boolean =
            path.isNotEmpty() && !path.startsWith('/') && '\\' !in path && ':' !in path &&
                '\u0000' !in path && path.trimEnd('/').split('/').none { it.isEmpty() || it == "." || it == ".." }
    }
}

private typealias ElementNode = org.jsoup.nodes.Element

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
)
