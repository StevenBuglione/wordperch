package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.content.Epub
import java.nio.file.Files
import java.nio.file.Path
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class MarkupTest {
    @get:Rule val directory = TemporaryFolder()

    private fun book(): Path {
        val path = directory.root.toPath().resolve("rich.epub")
        val png = byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 1, 2, 3)
        val entries = linkedMapOf<String, ByteArray>(
            "mimetype" to "application/epub+zip".encodeToByteArray(),
            "META-INF/container.xml" to """<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""".encodeToByteArray(),
            "OEBPS/content.opf" to """<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Rich</dc:title></metadata>
                <manifest><item id="c1" href="text/c1.xhtml" media-type="application/xhtml+xml"/><item id="n" href="text/notes.xhtml" media-type="application/xhtml+xml"/>
                <item id="c2" href="text/c2.xhtml" media-type="application/xhtml+xml"/><item id="c3" href="text/c3.xhtml" media-type="application/xhtml+xml"/>
                <item id="i" href="images/map.png" media-type="image/png"/></manifest><spine><itemref idref="c1"/><itemref idref="c2"/><itemref idref="c3"/><itemref idref="n"/></spine></package>""".encodeToByteArray(),
            "OEBPS/text/c1.xhtml" to """<html xmlns:epub="http://www.idpf.org/2007/ops"><body><h1>Chapter   One</h1>
                <p>The <em>harbour</em> was <strong>quiet</strong>.<a epub:type="noteref" href="notes.xhtml#n1">1</a></p>
                <div><img src="../images/map.png" alt="A map of the harbour"/></div><p>Then the bell.</p></body></html>""".encodeToByteArray(),
            "OEBPS/text/notes.xhtml" to """<html><body><aside id="n1"><p>1. The old harbour, before the wall.</p></aside></body></html>""".encodeToByteArray(),
            "OEBPS/text/c2.xhtml" to """<html><body><h1>Two</h1><blockquote><p>Every lamp is a promise.</p><p>The Keeper's Book</p></blockquote>
                <p>The harbour woke.</p><blockquote><p>A letter, quoted later.</p></blockquote></body></html>""".encodeToByteArray(),
            "OEBPS/text/c3.xhtml" to """<html xmlns:epub="http://www.idpf.org/2007/ops"><body><h1>Three</h1><p>Morning came.</p>
                <div epub:type="epigraph"><p>Not every epigraph opens a chapter.</p></div></body></html>""".encodeToByteArray(),
            "OEBPS/images/map.png" to png,
        )
        ZipOutputStream(Files.newOutputStream(path)).use { zip -> for ((name, data) in entries) { zip.putNextEntry(ZipEntry(name)); zip.write(data); zip.closeEntry() } }
        return path
    }

    @Test fun marksHeadingsEmphasisNotesAndPicturesWithoutChangingTheText() {
        val path = book()
        val text = Epub.read(path).first().text
        assertEquals("Chapter One\n\nThe harbour was quiet.1\n\nThen the bell.", text)
        val marks = Epub.markup(path, "text/c1.xhtml")
        fun at(kind: String) = marks.filter { it.kind == kind }
        assertEquals("Chapter One", at("heading").single().let { text.substring(it.start, it.end) })
        assertEquals(1, at("heading").single().level)
        assertEquals("harbour", at("em").single().let { text.substring(it.start, it.end) })
        assertEquals("quiet", at("strong").single().let { text.substring(it.start, it.end) })
        val note = at("note").single()
        assertEquals("1", text.substring(note.start, note.end))
        assertEquals("1. The old harbour, before the wall.", note.note)
        val figure = at("figure").single()
        assertEquals(text.indexOf("Then"), figure.start)
        assertEquals("OEBPS/images/map.png", figure.image)
        assertEquals("A map of the harbour", figure.alt)
    }

    @Test fun marksAnEpigraphButNotALaterQuotation() {
        val path = book()
        val text = Epub.read(path).first { it.href == "text/c2.xhtml" }.text
        assertEquals("Two\n\nEvery lamp is a promise.\n\nThe Keeper's Book\n\nThe harbour woke.\n\nA letter, quoted later.", text)
        val epigraph = Epub.markup(path, "text/c2.xhtml").filter { it.kind == "epigraph" }.map { text.substring(it.start, it.end) }
        assertEquals(listOf("Every lamp is a promise.", "The Keeper's Book"), epigraph)
        // One the book marks as an epigraph counts wherever it stands.
        val three = Epub.read(path).first { it.href == "text/c3.xhtml" }.text
        assertEquals(listOf("Not every epigraph opens a chapter."),
            Epub.markup(path, "text/c3.xhtml").filter { it.kind == "epigraph" }.map { three.substring(it.start, it.end) })
    }

    @Test fun servesOnlyListedPictures() {
        val path = book()
        assertNotNull(Epub.image(path, "OEBPS/images/map.png")).also { assertEquals("image/png", it.second) }
        assertNull(Epub.image(path, "OEBPS/text/c1.xhtml"))
        assertNull(Epub.image(path, "../etc/passwd"))
        assertTrue(Epub.markup(path, "missing.xhtml").isEmpty())
    }
}
