package wordperch.server.content

import wordperch.server.library.*

import com.github.junrar.Archive
import com.github.junrar.exception.UnsupportedRarV5Exception
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.nio.file.Files
import java.nio.file.Path
import java.util.zip.ZipFile
import javax.imageio.IIOImage
import javax.imageio.ImageIO
import javax.imageio.ImageWriteParam
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory
import kotlinx.serialization.Serializable
import org.apache.commons.compress.archivers.sevenz.SevenZFile

/** The text version of a comic's reading copy: it has pages and no text (#125). */
internal const val COMIC_TEXT_VERSION = "wp-comic-1"
/** The version of a comic's drawn pages: 2 since each is the picture its layout lists (#266). */
internal const val COMIC_PAGES_VERSION = 2
/** Each page of a comic is a section with no text, `comic-page-0001` and on; the whole issue is one chapter. */
internal fun comicPage(page: Int) = "comic-page-%04d".format(page + 1)
internal val comicPageHref = Regex("comic-page-\\d{4,}")
private const val MAX_COMIC_PAGES = 2000
private const val MAX_PAGE_BYTES = 64L * 1024 * 1024
private const val MAX_COMIC_BYTES = 2L * 1024 * 1024 * 1024
/** A page this many pixels or larger is refused rather than drawn: it would take too much memory. */
private const val MAX_PAGE_PIXELS = 120_000_000L
private const val MAX_PAGE_PIXELS_HIGH = 6480

/** What a comic's ComicInfo.xml says about it, when it has one. */
@Serializable internal data class ComicInfo(
    val series: String? = null, val number: String? = null, val title: String? = null,
    /** Manga=YesAndRightToLeft: its pages are read right to left. */
    val rightToLeft: Boolean = false,
    val writer: String? = null, val language: String? = null,
)

internal class ComicBook(val publication: EpubPublication, val layout: PdfLayout, val info: ComicInfo)

/** Where a solid archive's pages are kept once read, so a page is not decompressed again for each size. */
internal fun comicSourceName(entry: String) = sha256(entry.encodeToByteArray()).take(32)

private val comicLog = org.slf4j.LoggerFactory.getLogger("wordperch.server.content.Comic")

/**
 * A comic or manga archive (#125): CBZ, read with the JDK's zip; CB7, with Commons Compress and XZ; and CBR, with
 * junrar, which reads RAR up to version 4. All three are pure Java. The pages are the archive's images in natural
 * name order (page2 before page10); anything else is ignored. The issue is one chapter with no text, so a reader's
 * place is a page, and its pages are drawn for each screen as a PDF's are.
 */
internal object Comic {
    enum class Kind { ZIP, SEVEN_ZIP, RAR }

    private val imageName = Regex("(?i).+\\.(jpe?g|png|gif|webp|bmp)$")

    init {
        System.setProperty("java.awt.headless", "true")
        // WebP pages are read by the plugin on the class path.
        ImageIO.scanForPlugins()
    }

    /** The archive this file is, by its first bytes; a zip is a comic only when it isn't an EPUB and has a picture. */
    fun kind(path: Path): Kind? {
        val head = runCatching { Files.newInputStream(path).use { it.readNBytes(8) } }.getOrNull() ?: return null
        fun starts(vararg bytes: Int) = head.size >= bytes.size && bytes.indices.all { head[it] == bytes[it].toByte() }
        return when {
            starts(0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C) -> Kind.SEVEN_ZIP
            starts(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07) -> Kind.RAR
            starts(0x50, 0x4B, 0x03, 0x04) -> runCatching {
                ZipFile(path.toFile()).use { zip ->
                    val names = zip.entries().asSequence().filter { !it.isDirectory }.map { it.name }.toList()
                    val epub = "META-INF/container.xml" in names ||
                        zip.getEntry("mimetype")?.let { e -> zip.getInputStream(e).use { it.readNBytes(64) }.decodeToString().trim() == "application/epub+zip" } == true
                    if (!epub && names.any(::isPage)) Kind.ZIP else null
                }
            }.getOrNull()
            else -> null
        }
    }

    private fun isPage(name: String): Boolean {
        val base = name.substringAfterLast('/')
        return imageName.matches(base) && !base.startsWith(".") && !name.startsWith("__MACOSX/") && "/__MACOSX/" !in name
    }

    /** page2 before page10: runs of digits compare as numbers, everything else without case. */
    internal val naturalOrder: Comparator<String> = Comparator { a, b ->
        val split = Regex("\\d+|\\D+")
        val x = split.findAll(a).map { it.value }.toList()
        val y = split.findAll(b).map { it.value }.toList()
        for (i in 0 until minOf(x.size, y.size)) {
            val p = x[i]
            val q = y[i]
            val c = if (p[0].isDigit() && q[0].isDigit()) {
                val n = p.trimStart('0').padStart(1, '0')
                val m = q.trimStart('0').padStart(1, '0')
                if (n.length != m.length) n.length - m.length else n.compareTo(m).takeIf { it != 0 } ?: (p.length - q.length)
            } else p.compareTo(q, ignoreCase = true).takeIf { it != 0 } ?: p.compareTo(q)
            if (c != 0) return@Comparator c
        }
        x.size - y.size
    }

    private fun InputStream.bounded(limit: Long = MAX_PAGE_BYTES): ByteArray {
        val bytes = readNBytes((limit + 1).toInt().coerceAtMost(Int.MAX_VALUE - 8))
        if (bytes.size > limit) throw ReaderFailure("comic_page_limit")
        return bytes
    }

    /**
     * Every file in the archive in its stored order: its name, and a way to read it, which is only good while the
     * visit is on that file. [visit] returns false to stop.
     */
    private fun each(path: Path, kind: Kind, visit: (String, () -> ByteArray) -> Boolean) {
        when (kind) {
            Kind.ZIP -> ZipFile(path.toFile()).use { zip ->
                for (e in zip.entries()) {
                    if (e.isDirectory) continue
                    if (!visit(e.name) { zip.getInputStream(e).use { it.bounded() } }) return
                }
            }
            Kind.SEVEN_ZIP -> SevenZFile.builder().setFile(path.toFile()).get().use { archive ->
                while (true) {
                    val e = archive.nextEntry ?: return
                    if (e.isDirectory) continue
                    val stream = object : InputStream() {
                        override fun read(): Int = archive.read()
                        override fun read(b: ByteArray, off: Int, len: Int): Int = archive.read(b, off, len)
                    }
                    if (!visit(e.name) { stream.bounded() }) return
                }
            }
            Kind.RAR -> try {
                Archive(path.toFile()).use { archive ->
                    if (archive.isEncrypted) throw ReaderFailure("unsupported_comic_archive")
                    for (h in archive.fileHeaders) {
                        if (h.isDirectory) continue
                        if (h.isEncrypted) throw ReaderFailure("unsupported_comic_archive")
                        val name = h.fileName.replace('\\', '/')
                        if (!visit(name) {
                                if (h.fullUnpackSize > MAX_PAGE_BYTES) throw ReaderFailure("comic_page_limit")
                                ByteArrayOutputStream().also { archive.extractFile(h, it) }.toByteArray()
                            }) return
                    }
                }
            } catch (_: UnsupportedRarV5Exception) {
                // junrar reads RAR up to version 4; a RAR 5 archive is refused for what it is.
                throw ReaderFailure("unsupported_comic_archive")
            }
        }
    }

    /**
     * The picture of page [page] (from 0) as [read] counts the pages: those ImageIO can size, in natural order, each
     * the last entry with its name that ImageIO can size, whose size the layout has.
     */
    private fun pageBytes(path: Path, kind: Kind, page: Int, extracted: Path?): ByteArray {
        fun kept(name: String) = extracted?.resolve(comicSourceName(name))?.takeIf { kind != Kind.ZIP && Files.isRegularFile(it) }
        // A HashMap filled in the same order as [read]'s, so names the natural order calls equal sort the same way.
        val readable = HashMap<String, Boolean>()
        if (kind == Kind.ZIP) ZipFile(path.toFile()).use { zip ->
            for (e in zip.entries()) if (!e.isDirectory && isPage(e.name) && zip.getInputStream(e).use(::size) != null) readable[e.name] = true
        } else each(path, kind) { name, read ->
            if (isPage(name) && (kept(name) != null || size(ByteArrayInputStream(read())) != null)) readable[name] = true
            true
        }
        val name = readable.keys.sortedWith(naturalOrder).getOrNull(page) ?: throw ReaderFailure("page_not_found")
        kept(name)?.let { return Files.readAllBytes(it) }
        var bytes: ByteArray? = null
        each(path, kind) { n, read -> if (n == name) read().takeIf { size(it) != null }?.let { bytes = it }; true }
        return bytes ?: throw ReaderFailure("page_not_found")
    }

    /**
     * The issue's pages and what its ComicInfo.xml says. A 7z or RAR archive is read in one pass and can't be read
     * at a page, so each of its pages is also written to [extract], when given, for [render] to find.
     */
    fun read(path: Path, extract: Path? = null): ComicBook = try {
        val kind = kind(path) ?: throw ReaderFailure("invalid_comic")
        val sizes = HashMap<String, Pair<Float, Float>>()
        var info = ComicInfo()
        var total = 0L
        each(path, kind) { name, read ->
            when {
                name.substringAfterLast('/').equals("ComicInfo.xml", ignoreCase = true) -> info = comicInfo(read())
                isPage(name) -> {
                    if (sizes.size >= MAX_COMIC_PAGES) throw ReaderFailure("comic_page_limit")
                    val bytes = read()
                    total += bytes.size
                    if (total > MAX_COMIC_BYTES) throw ReaderFailure("comic_page_limit")
                    // A picture that can't be read is left out rather than refusing the whole issue.
                    size(bytes)?.let {
                        sizes[name] = it
                        if (extract != null && kind != Kind.ZIP) Files.write(extract.resolve(comicSourceName(name)), bytes)
                    }
                }
            }
            true
        }
        if (sizes.isEmpty()) throw ReaderFailure("invalid_comic")
        val names = sizes.keys.sortedWith(naturalOrder)
        val pages = names.mapIndexed { i, name -> sizes.getValue(name).let { (w, h) -> PdfPage(w, h, comicPage(i), 0) } }
        val title = info.title ?: info.series?.let { s -> info.number?.let { "$s #$it" } ?: s }
        val metadata = PublicationMetadata(title, listOfNotNull(info.writer), listOfNotNull(info.language), null)
        val empty = sha256(ByteArray(0))
        ComicBook(
            EpubPublication(pages.map { ReadingResource(it.href, "", 0, empty) }, metadata),
            PdfLayout(false, PDF_PAGE_WIDTHS, pages, comic = true, direction = if (info.rightToLeft) "rtl" else "ltr", series = info.series, number = info.number),
            info,
        )
    } catch (error: ReaderFailure) {
        throw error
    } catch (error: Exception) {
        comicLog.warn("Comic rejected: {}", error.javaClass.simpleName)
        throw ReaderFailure("invalid_comic")
    }

    /** A picture's width and height, from its header, without drawing it. */
    internal fun size(bytes: ByteArray): Pair<Float, Float>? = size(ByteArrayInputStream(bytes))

    private fun size(stream: InputStream): Pair<Float, Float>? = ImageIO.createImageInputStream(stream)?.use { input ->
        val reader = ImageIO.getImageReaders(input).asSequence().firstOrNull() ?: return null
        try {
            reader.input = input
            val w = reader.getWidth(0)
            val h = reader.getHeight(0)
            if (w <= 0 || h <= 0) null else w.toFloat() to h.toFloat()
        } catch (_: Exception) {
            null
        } finally {
            reader.dispose()
        }
    }

    /** ComicInfo.xml, read with no DTDs or outside entities; anything it can't make sense of is left out. */
    internal fun comicInfo(bytes: ByteArray): ComicInfo = runCatching {
        val factory = DocumentBuilderFactory.newInstance().apply {
            setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
            setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
            isXIncludeAware = false
            isExpandEntityReferences = false
            isNamespaceAware = false
        }
        val root = factory.newDocumentBuilder().parse(ByteArrayInputStream(bytes)).documentElement
        fun field(name: String) = root.getElementsByTagName(name).let { if (it.length > 0) it.item(0).textContent else null }
            ?.replace(Regex("\\s+"), " ")?.trim()?.takeIf { it.isNotEmpty() && it.length <= 256 && it.none(Char::isISOControl) }
        ComicInfo(field("Series"), field("Number"), field("Title"), field("Manga") == "YesAndRightToLeft",
            field("Writer")?.substringBefore(',')?.trim(), field("LanguageISO"))
    }.getOrDefault(ComicInfo())

    /**
     * Page [page] (from 0) drawn at most [width] pixels wide, as a JPEG: never wider than the archive's own picture,
     * and no taller than a PDF page is drawn.
     */
    fun render(path: Path, page: Int, width: Int, extracted: Path? = null): ByteArray = try {
        val kind = kind(path) ?: throw ReaderFailure("invalid_comic")
        val image = decode(pageBytes(path, kind, page, extracted))
        val scale = minOf(1f, width.toFloat() / image.width, MAX_PAGE_PIXELS_HIGH.toFloat() / image.height)
        val drawn = scaled(image, maxOf(1, (image.width * scale).toInt()), maxOf(1, (image.height * scale).toInt()))
        val out = ByteArrayOutputStream()
        val writer = ImageIO.getImageWritersByFormatName("jpeg").next()
        try {
            ImageIO.createImageOutputStream(out).use { stream ->
                writer.output = stream
                val options = writer.defaultWriteParam.apply { compressionMode = ImageWriteParam.MODE_EXPLICIT; compressionQuality = 0.88f }
                writer.write(null, IIOImage(drawn, null, null), options)
            }
        } finally {
            writer.dispose()
        }
        out.toByteArray()
    } catch (error: ReaderFailure) {
        throw error
    } catch (error: Exception) {
        comicLog.warn("Comic page not drawn: {}", error.javaClass.simpleName)
        throw ReaderFailure("invalid_comic")
    }

    private fun decode(bytes: ByteArray): BufferedImage = ImageIO.createImageInputStream(ByteArrayInputStream(bytes)).use { input ->
        val reader = ImageIO.getImageReaders(input).asSequence().firstOrNull() ?: throw ReaderFailure("invalid_comic")
        try {
            reader.input = input
            if (reader.getWidth(0).toLong() * reader.getHeight(0) > MAX_PAGE_PIXELS) throw ReaderFailure("comic_page_limit")
            reader.read(0)
        } finally {
            reader.dispose()
        }
    }

    /** Scaled down in halves, then to size, so fine lines stay smooth; on white, as a page is printed. */
    private fun scaled(source: BufferedImage, width: Int, height: Int): BufferedImage {
        var image = source
        var w = source.width
        var h = source.height
        while (w / 2 >= width && h / 2 >= height) {
            w /= 2; h /= 2
            image = draw(image, w, h)
        }
        return draw(image, width, height)
    }

    private fun draw(source: BufferedImage, width: Int, height: Int): BufferedImage {
        val out = BufferedImage(width, height, BufferedImage.TYPE_INT_RGB)
        val g = out.createGraphics()
        try {
            g.color = java.awt.Color.WHITE
            g.fillRect(0, 0, width, height)
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR)
            g.setRenderingHint(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_QUALITY)
            g.drawImage(source, 0, 0, width, height, null)
        } finally {
            g.dispose()
        }
        return out
    }
}
