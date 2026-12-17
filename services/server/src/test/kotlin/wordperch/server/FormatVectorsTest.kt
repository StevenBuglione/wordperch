package wordperch.server

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.content.COMIC_TEXT_VERSION
import wordperch.server.content.ChapterMarkup
import wordperch.server.content.Comic
import wordperch.server.content.Ebooks
import wordperch.server.content.Epub
import wordperch.server.content.Pdf
import wordperch.server.content.readingBlocks
import wordperch.server.fonts.FontFiles
import wordperch.server.library.EPUB_TEXT_VERSION
import wordperch.server.library.PDF_TEXT_VERSION
import wordperch.server.library.ReaderFailure
import java.io.ByteArrayInputStream
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.zip.ZipFile
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The book-format golden vectors (#266), `tests/fixtures/formats/`: what the Kotlin server makes of every book in
 * `tests/fixtures` and of the awkward synthetic corpus `tests/fixtures/formats.py` writes, plus the JVM rules the
 * formats lean on ([JavaRuleVectors]). The Rust server's `wordperch-content` reads the same files and must answer alike:
 * the stored text, blocks and metadata, the markup the reader is sent, PDF and comic layouts and words, and fonts.
 *
 * This test fails when a committed file is not what Kotlin answers now. To write them again, run it with
 * `-Pwordperch.test.writeFormatVectors=true`, then `./tools/verify fixture-parity`.
 */
private val PICTURES = setOf("jpg", "jpeg", "png", "gif", "webp", "bmp")

/**
 * Pictures (or damaged copies, by their damage) whose size depends on the JDK's libjpeg, left out of `images.json` so
 * it is the same on every JDK 17. Nix's JDK links libjpeg-turbo 3.1, which reads 12-bit and lossless JPEGs and
 * refuses an unknown marker code where a marker should be; Temurin's bundles IJG libjpeg 6b, which does the reverse.
 */
private val LIBJPEG_DEPENDENT = setOf(
    "corpus/images/jpeg-12-bit.jpg",
    "corpus/images/jpeg-lossless.jpg",
    "corpus/images/jpeg-cmyk.jpg [[3,16],[28,228],[56,74],[51,250]]",
    "corpus/images/jpeg-cmyk.jpg [[30,136],[13,47],[33,195],[3,80]]",
    "corpus/images/jpeg-colour.jpg [[31,220],[3,103],[8,45]]",
    "corpus/images/jpeg-grey.jpg [[3,166]]",
    "corpus/images/jpeg-icc.jpg [[53,79],[27,98],[41,140],[12,53]]",
    "corpus/images/jpeg-progressive.jpg [[38,170],[4,195],[45,225],[3,190]]",
    "corpus/images/jpeg-progressive.jpg [[3,252],[51,141],[46,34]]",
)

class FormatVectorsTest {
    @get:Rule val folder = TemporaryFolder()

    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures")
    private val directory = fixtures.resolve("formats")
    private val corpus = directory.resolve("corpus")
    private val write = System.getProperty("wordperch.test.writeFormatVectors") == "true"

    @Test fun floats() = check("java-float.json", JavaRuleVectors.floats())
    @Test fun text() = check("java-text.json", JavaRuleVectors.text())
    @Test fun uris() = check("java-uri.json", JavaRuleVectors.uris())
    @Test fun naturalOrder() = check("java-natural-order.json", JavaRuleVectors.naturalOrder())
    @Test fun zips() = check("zip.json", JavaRuleVectors.zips(corpus))
    @Test fun fonts() = check("fonts.json", fontVectors())
    @Test fun base64() = check("java-base64.json", EbookRuleVectors.base64())
    @Test fun kepub() = check("kepub.json", EbookRuleVectors.kepub())
    @Test fun charsets() = check("java-charsets.json", EbookRuleVectors.charsets())
    @Test fun images() = check("images.json", imageVectors())

    @Test fun books() {
        val inputs = listOf("ebooks", "comics", "pdf").flatMap { files(fixtures.resolve(it)) } +
            listOf("epub", "ebooks", "comics").flatMap { files(corpus.resolve(it)) }
        val expected = inputs.map { "books/" + name(it) + ".json" }.toSet()
        for (input in inputs) check("books/" + name(input) + ".json", book(input))
        val committed = files(directory.resolve("books")).map { directory.relativize(it).toString() }.toSet()
        if (write) for (stale in committed - expected) Files.delete(directory.resolve(stale))
        else assertTrue(committed == expected, "tests/fixtures/formats/books has files for inputs that are gone: ${committed - expected}")
    }

    private fun files(dir: Path): List<Path> = if (!Files.isDirectory(dir)) emptyList() else
        Files.walk(dir).use { s -> s.filter(Files::isRegularFile).sorted().toList() }

    /** `ebooks/orchard.epub`, `corpus/epub/quirks.epub`: where a book is, below tests/fixtures (and formats/). */
    private fun name(path: Path): String =
        if (path.startsWith(corpus)) "corpus/" + corpus.relativize(path) else fixtures.relativize(path).toString()

    private fun sha256(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).toHexString()

    /** What preparing [path] stores and serves, step by step as `Library.prepareForGrant` and its routes take them. */
    private fun book(path: Path): JsonObject = buildJsonObject {
        put("input", name(path))
        put("sha256", sha256(Files.readAllBytes(path)))
        val work = folder.newFolder()
        val isPdf = Pdf.isPdf(path)
        val kind = if (isPdf) null else Comic.kind(path)
        put("pdf", isPdf)
        put("comic", kind?.name)
        try {
            val ebook = if (isPdf || kind != null) null else Ebooks.format(path)
            put("ebook", ebook?.name)
            val pdf = if (isPdf) Pdf.read(path) else null
            val extracted = Files.createDirectories(work.toPath().resolve("src"))
            val comic = if (kind != null) Comic.read(path, extracted) else null
            val converted = ebook?.let { format -> work.toPath().resolve("converted.epub").also { Ebooks.convert(path, format, it) } }
            val readable = converted ?: path
            // The converted EPUB's files (its zip is a cache, written its own way by each server).
            if (converted != null) putJsonObject("converted") {
                ZipFile(converted.toFile()).use { zip -> for (e in zip.entries()) put(e.name, sha256(zip.getInputStream(e).readAllBytes())) }
            }
            val publication = pdf?.publication ?: comic?.publication ?: Epub.readPublication(readable)
            put("textVersion", when { pdf != null -> PDF_TEXT_VERSION; comic != null -> COMIC_TEXT_VERSION; else -> ebook?.textVersion ?: EPUB_TEXT_VERSION })
            putJsonArray("resources") {
                for (r in publication.resources) addJsonObject {
                    put("href", r.href); put("text", r.text); put("utf16Length", r.utf16Length); put("textSha256", r.textSha256)
                }
            }
            putJsonArray("blocks") {
                for (b in readingBlocks(publication.resources)) addJsonObject {
                    put("id", b.id); put("href", b.href); put("spineIndex", b.spineIndex); put("start", b.start); put("end", b.end); put("sha256", b.sha256)
                }
            }
            put("metadata", Json.encodeToString(publication.metadata))
            putJsonObject("markup") {
                for (href in publication.resources.map { it.href } + "missing.xhtml") {
                    val marks = if (isPdf) Pdf.markup(path, href) else Epub.markup(readable, href)
                    put(href, Json.encodeToString(ChapterMarkup(href, marks)))
                }
            }
            if (pdf == null && comic == null) putJsonObject("images") {
                val names = ZipFile(readable.toFile()).use { zip -> zip.entries().asSequence().map { it.name }.toList() }
                for (entry in names + "missing.png") {
                    val image = Epub.image(readable, entry)
                    put(entry, image?.let { (bytes, type) -> buildJsonObject { put("type", type); put("length", bytes.size); put("sha256", sha256(bytes)) } } ?: JsonNull)
                }
            }
            val layout = pdf?.layout ?: comic?.layout
            if (layout != null) put("layout", Json.encodeToString(layout))
            if (comic != null) putJsonArray("drawn") { for (page in comic.layout.pages.indices) add(drawn(path, page, extracted)) }
            if (pdf != null && pdf.layout.text) putJsonObject("words") {
                for (page in pdf.layout.pages.indices) {
                    val words = Pdf.words(path, page)
                    put("${page + 1}", Json.encodeToString(words.getValue(page)))
                }
            }
        } catch (failure: ReaderFailure) {
            put("error", failure.reason)
        } catch (failure: java.io.IOException) {
            // Not a ReaderFailure: the archive itself can't be read or written (a KEPUB with two files of one name).
            put("error", "io")
        }
    }

    /** Page [page] of a comic drawn 480 wide: its width and height, or why it isn't drawn. The JPEG is a cache. */
    private fun drawn(path: Path, page: Int, extracted: Path): String = try {
        ImageIO.read(ByteArrayInputStream(Comic.render(path, page, 480, extracted))).let { "${it.width}x${it.height}" }
    } catch (failure: ReaderFailure) {
        failure.reason
    }

    /**
     * The loose pictures of the corpus and the pictures in the ZIP comics, each once, as stored and damaged at
     * recorded places: the size ImageIO reads from a picture's header, which decides what a comic's pages are.
     */
    private fun imageVectors(): JsonObject = buildJsonObject {
        val seen = mutableSetOf<String>()
        val pictures = files(corpus.resolve("images")).map { name(it) to Files.readAllBytes(it) } +
            (files(fixtures.resolve("comics")) + files(corpus.resolve("comics"))).filter { Comic.kind(it) == Comic.Kind.ZIP }.flatMap { path ->
                ZipFile(path.toFile()).use { zip ->
                    zip.entries().asSequence().filter { !it.isDirectory && it.name.substringAfterLast('.').lowercase() in PICTURES }
                        .map { "${name(path)}!${it.name}" to zip.getInputStream(it).readBytes() }.toList()
                }
            }
        val random = java.util.Random(266)
        putJsonArray("images") {
            for ((input, original) in pictures) {
                if (!seen.add(sha256(original)) || original.isEmpty()) continue
                val variants = listOf(emptyList<Pair<Int, Int>>()) + List(12) {
                    List(1 + random.nextInt(4)) { random.nextInt(minOf(original.size, 64)) to random.nextInt(256) }
                } + listOf(listOf(-1 to original.size / 2), listOf(-1 to minOf(original.size - 1, 30)))
                for (damage in variants) {
                    // [offset, byte] writes one byte; [-1, n] cuts the picture to its first n bytes.
                    val written = JsonArray(damage.map { (at, value) -> buildJsonArray { add(at); add(value) } })
                    if (input in LIBJPEG_DEPENDENT || "$input $written" in LIBJPEG_DEPENDENT) continue
                    addJsonObject {
                        put("input", input)
                        put("damage", written)
                        var bytes = original.copyOf()
                        for ((at, value) in damage) if (at < 0) bytes = bytes.copyOf(value) else bytes[at] = value.toByte()
                        put("size", Comic.size(bytes)?.let { (w, h) -> "${w.toInt()}x${h.toInt()}" })
                    }
                }
            }
        }
    }

    /** Every font fixture as uploaded, then damaged at recorded places: what `FontFiles.check` keeps or refuses. */
    private fun fontVectors(): JsonObject = buildJsonObject {
        val names = (files(fixtures.resolve("fonts")) + files(corpus.resolve("fonts")))
            .filter { it.fileName.toString().substringAfterLast('.') in setOf("ttf", "otf", "woff", "woff2", "ttc") }
        val random = java.util.Random(266)
        putJsonArray("fonts") {
            for (path in names) {
                val original = Files.readAllBytes(path)
                val variants = listOf(emptyList<Pair<Int, Int>>()) + List(12) {
                    List(1 + random.nextInt(4)) { random.nextInt(original.size) to random.nextInt(256) }
                } + listOf(listOf(-1 to original.size / 2), listOf(-1 to 40))
                for (damage in variants) addJsonObject {
                    put("input", name(path))
                    // [offset, byte] writes one byte; [-1, n] cuts the file to its first n bytes.
                    put("damage", JsonArray(damage.map { (at, value) -> buildJsonArray { add(at); add(value) } }))
                    var bytes = original.copyOf()
                    for ((at, value) in damage) if (at < 0) bytes = bytes.copyOf(value) else bytes[at] = value.toByte()
                    try {
                        val font = FontFiles.check(bytes)
                        putJsonObject("font") {
                            put("format", font.format); put("family", font.family); put("style", font.style); put("glyphs", font.glyphs)
                            put("variable", font.variable); put("weight", font.weight); put("italic", font.italic)
                            put("scripts", JsonArray(font.scripts.map(::JsonPrimitive)))
                            put("sfntLength", font.sfnt.size); put("sfntSha256", sha256(font.sfnt))
                        }
                    } catch (refused: FontFiles.Refused) {
                        put("refused", refused.code)
                    }
                }
            }
        }
    }

    private fun check(name: String, vectors: JsonObject) {
        // As the database and the wire keep text: UTF-8, where a lone surrogate (jsoup keeps one for `&#55296;`) is `?`.
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        val file = directory.resolve(name)
        if (write) {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/formats/$name is not what Kotlin answers now: run this test with -Pwordperch.test.writeFormatVectors=true")
    }

    /** Objects indented, arrays one compact element per line: readable diffs without one line per number. */
    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") { "$indent  " + Json.encodeToString(JsonElement.serializer(), it) }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }
}
