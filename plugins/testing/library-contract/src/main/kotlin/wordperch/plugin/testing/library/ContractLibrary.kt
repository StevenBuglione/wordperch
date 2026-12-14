package wordperch.plugin.testing.library

import java.io.ByteArrayOutputStream
import java.security.MessageDigest
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * How a provider under test spells the synthetic library's IDs. Kavita's are numbers; a folder library's are names.
 * Core and every provider must work with either, so the contract runs with both (#90).
 */
enum class ContractIds(private val prefix: String) {
    /** "10", as Kavita names things. */
    NUMBERS(""),
    /** "item-α10": never a number, and not ASCII. */
    TEXT("item-α");

    fun of(n: Int): String = prefix + n
    fun parse(id: String): Int? = if (id.startsWith(prefix)) id.substring(prefix.length).toIntOrNull()?.takeIf { of(it) == id } else null
}

/**
 * The synthetic library every provider is tested against. A provider's test serves exactly this: the in-memory
 * fake reads it directly, and a fake upstream (such as a fake Kavita) translates it into that library's own API.
 * All names and text are invented.
 */
object ContractLibrary {
    data class Account(
        val id: Int, val name: String, val secret: String, val created: String, val administrator: Boolean,
        val canDownload: Boolean, val sections: Set<Int>, val ageLimit: Int?,
        /** Username and password that [secret] can be exchanged for, if any. */
        val password: Pair<String, String>? = null,
    )

    data class Section(val id: Int, val name: String)
    data class Person(val id: Int, val name: String)

    data class Book(
        val id: Int, val title: String, val number: Double?, val pages: Int, val words: Long, val isbn: String?,
        val content: ByteArray, val released: String,
    ) {
        val sha256: String get() = MessageDigest.getInstance("SHA-256").digest(content).joinToString("") { "%02x".format(it) }
    }

    data class Series(
        val id: Int, val section: Int, val name: String, val created: String, val revision: String, val ageRating: Int,
        val author: Person, val genres: List<String>, val summary: String, val books: List<Book>, val cover: ByteArray,
    )

    data class Collection(val id: Int, val title: String, val series: Set<Int>)
    data class ReadingList(val id: Int, val owner: Int, val title: String, val items: List<Pair<Int, Int>>)
    data class Progress(val account: Int, val book: Int, val section: Int, val anchor: String?, val updated: String)

    const val INSTALL_ID = "contract-library-1"
    const val VERSION = "0.9.1.4"

    val sections = listOf(Section(1, "Fiction"), Section(2, "Archive"))

    val owner = Account(1, "owner", "owner-key-0000000000000000000000001", "2026-01-02T03:04:05Z", true, true, setOf(1, 2), null,
        "owner" to "owner-password")
    val reader = Account(2, "ada", "reader-key-000000000000000000000002", "2026-02-03T04:05:06Z", false, true, setOf(1), null)
    /** Sees no series rated above 9, and may not download. */
    val restricted = Account(3, "kit", "teen-key-00000000000000000000000003", "2026-03-04T05:06:07Z", false, false, setOf(1, 2), 9)
    val accounts = listOf(owner, reader, restricted)

    /** A credential no account has. */
    const val UNKNOWN_SECRET = "nobody-key-000000000000000000000000"

    private val mara = Person(7, "Mara Quill")
    private val jory = Person(8, "Jory Fenn")
    val authors = listOf(mara, jory)

    val series = listOf(
        Series(10, 1, "The Lantern", "2026-04-01T00:00:00Z", "r1", 0, mara, listOf("Fantasy"),
            "Mara leaves an iron key with Jory by the river.",
            listOf(book(101, "The Lantern", 1.0), book(102, "The Iron Key", 2.0)), cover(10)),
        Series(11, 1, "Riverside Tales", "2026-04-02T00:00:00Z", "r1", 12, jory, listOf("Mystery"),
            "A ferry, a missing ledger and a town that keeps its secrets.", listOf(book(111, "Riverside Tales", null)), cover(11)),
        Series(12, 2, "Old Ledger", "2026-04-03T00:00:00Z", "r1", 0, mara, listOf("History"),
            "Accounts from a harbour office, kept in a careful hand.", listOf(book(121, "Old Ledger", null)), cover(12)),
    )

    val collections = listOf(Collection(3, "Favourites", setOf(10)))

    val readingLists = listOf(ReadingList(5, owner.id, "Summer", listOf(10 to 101)))

    /** The reader is on the book's second page (counting from 0), at its fourth paragraph. */
    val progress = listOf(Progress(reader.id, 101, 1, "//html[1]/BODY/P[4]", "2026-05-01T08:00:00Z"))

    /** The series [account] may see: its sections, under its age limit. */
    fun visible(account: Account): List<Series> =
        series.filter { it.section in account.sections && (account.ageLimit == null || it.ageRating <= account.ageLimit) }

    fun account(secret: String): Account? = accounts.firstOrNull { it.secret == secret }

    fun book(id: Int): Pair<Series, Book>? = series.firstNotNullOfOrNull { s -> s.books.firstOrNull { it.id == id }?.let { s to it } }

    private fun book(id: Int, title: String, number: Double?): Book {
        return Book(id, title, number, 2, 30_000, if (id % 2 == 1) "97800000${id}0" else null, epub(id, title), "2025-06-01")
    }

    /**
     * A small valid EPUB with two chapters of synthetic text, the same bytes every run. Each chapter is one page, as
     * Kavita counts an EPUB's pages, and each has a heading and 500 numbered paragraphs for a position to point into. Its entries are stored rather
     * than compressed, so it is several 32 KiB transfers' worth and a provider has to stream it in parts.
     */
    private fun epub(id: Int, title: String): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            fun entry(name: String, content: String) {
                val data = content.encodeToByteArray()
                zip.putNextEntry(ZipEntry(name).apply {
                    method = ZipEntry.STORED; size = data.size.toLong(); compressedSize = data.size.toLong()
                    crc = CRC32().apply { update(data) }.value; time = 1_767_225_600_000
                })
                zip.write(data)
                zip.closeEntry()
            }
            entry("mimetype", "application/epub+zip")
            entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""")
            entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">""" +
                """<dc:identifier id="id">contract-$id</dc:identifier><dc:title>$title</dc:title><dc:language>en</dc:language></metadata><manifest>""" +
                """<item id="one" href="one.xhtml" media-type="application/xhtml+xml"/><item id="two" href="two.xhtml" media-type="application/xhtml+xml"/>""" +
                """</manifest><spine><itemref idref="one"/><itemref idref="two"/></spine></package>""")
            for ((name, heading) in listOf("one" to "Morning", "two" to "Evening")) {
                val paragraph = "<p>Synthetic book $id, $title. The lantern stays lit until morning.</p>".repeat(500)
                entry("$name.xhtml", """<html xmlns="http://www.w3.org/1999/xhtml"><head><title>$heading</title></head><body><h1>$heading</h1>$paragraph</body></html>""")
            }
        }
    }.toByteArray()

    /** A valid 1×1 PNG with the series' ID in a text chunk, so each cover's bytes differ. */
    private fun cover(series: Int): ByteArray {
        val signature = byteArrayOf(-119, 80, 78, 71, 13, 10, 26, 10)
        val ihdr = byteArrayOf(0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, -60, -119)
        val label = "series $series".encodeToByteArray()
        return signature + ihdr + label + byteArrayOf(0, 0, 0, 0, 73, 69, 78, 68, -82, 66, 96, -126)
    }
}
