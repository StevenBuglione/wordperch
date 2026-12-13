package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.TimeUnit
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class EpubTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun preservesOrderedSpinesUnicodeAndIndependentCanonicalDigests() {
        val root = Path.of(System.getProperty("wordperch.projectRoot"))
        val fixtures = root.resolve("tests/fixtures")
        val output = directory.root.toPath().resolve("generated")
        val generator = ProcessBuilder("python3", fixtures.resolve("generate.py").toString(), output.toString())
            .inheritIO().start()
        assertTrue(generator.waitFor(20, TimeUnit.SECONDS), "Fixture generation timed out")
        assertEquals(0, generator.exitValue())
        val vectors = Json.parseToJsonElement(Files.readString(fixtures.resolve("reading.json")))
            .jsonObject.getValue("resources").jsonArray
        val book = Epub.read(output.resolve("library/Shared/Harbor/Harbor.epub"))
        assertEquals(vectors.map { it.jsonObject.getValue("file").jsonPrimitive.content }, book.map { it.href })
        assertEquals(vectors.map { it.jsonObject.getValue("canonicalText").jsonPrimitive.content }, book.map { it.text })
        assertEquals(40, book.first().utf16Length)
        assertEquals(0, book[1].utf16Length)
        assertTrue(book.last().textSha256 != Epub.read(output.resolve("revisions/Harbor.epub")).last().textSha256)
    }

    @Test
    fun refusesTraversalAndExternalXml() {
        fun archive(name: String, entries: Map<String, String>): Path {
            val path = directory.root.toPath().resolve(name)
            ZipOutputStream(Files.newOutputStream(path)).use { zip ->
                for ((entry, data) in mapOf("mimetype" to "application/epub+zip") + entries) {
                    zip.putNextEntry(ZipEntry(entry))
                    zip.write(data.encodeToByteArray())
                    zip.closeEntry()
                }
            }
            return path
        }
        val unsafe = archive("unsafe.epub", mapOf("../outside" to "text"))
        assertEquals("invalid_epub", assertFailsWith<ReaderFailure> { Epub.read(unsafe) }.reason)
        val external = archive("external.epub", mapOf(
            "META-INF/container.xml" to """<!DOCTYPE a SYSTEM "file:///nonexistent"><a/>"""
        ))
        assertEquals("invalid_epub", assertFailsWith<ReaderFailure> { Epub.read(external) }.reason)
        val encrypted = archive("encrypted.epub", mapOf("META-INF/encryption.xml" to "<encryption />"))
        assertEquals("unsupported_epub_encryption", assertFailsWith<ReaderFailure> { Epub.read(encrypted) }.reason)

        // Real books leave brackets and spaces unescaped in their hrefs; those still open, and traversal still doesn't.
        fun book(name: String, href: String, entry: String) = archive(name, mapOf(
            "META-INF/container.xml" to """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>
                <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""",
            "OEBPS/content.opf" to """<package xmlns="http://www.idpf.org/2007/opf" version="2.0"><metadata/>
                <manifest><item id="a" href="$href" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="a"/></spine></package>""",
            entry to "<html><body><p>Paul stood at the window.</p></body></html>",
        ))
        val bracketed = Epub.read(book("bracketed.epub", "Herbert,Frank-[Dune-1] part 1.html", "OEBPS/Herbert,Frank-[Dune-1] part 1.html"))
        assertEquals("Paul stood at the window.", bracketed.single().text.trim())
        val climbing = book("climbing.epub", "../[x].html", "[x].html")
        assertEquals("invalid_epub", assertFailsWith<ReaderFailure> { Epub.read(climbing) }.reason)
    }
}
