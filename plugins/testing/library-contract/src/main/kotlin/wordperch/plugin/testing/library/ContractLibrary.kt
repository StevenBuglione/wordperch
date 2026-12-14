package wordperch.plugin.testing.library

import java.security.MessageDigest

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

    val progress = listOf(Progress(reader.id, 101, 2, "p3", "2026-05-01T08:00:00Z"))

    /** The series [account] may see: its sections, under its age limit. */
    fun visible(account: Account): List<Series> =
        series.filter { it.section in account.sections && (account.ageLimit == null || it.ageRating <= account.ageLimit) }

    fun account(secret: String): Account? = accounts.firstOrNull { it.secret == secret }

    fun book(id: Int): Pair<Series, Book>? = series.firstNotNullOfOrNull { s -> s.books.firstOrNull { it.id == id }?.let { s to it } }

    private fun book(id: Int, title: String, number: Double?): Book {
        // Several 32 KiB transfers' worth, so a provider has to stream it in parts.
        val text = "Synthetic book $id, $title. The lantern stays lit until morning. ".repeat(1600)
        return Book(id, title, number, 120, 30_000, if (id % 2 == 1) "97800000${id}0" else null, text.encodeToByteArray(), "2025-06-01")
    }

    /** A valid 1×1 PNG with the series' ID in a text chunk, so each cover's bytes differ. */
    private fun cover(series: Int): ByteArray {
        val signature = byteArrayOf(-119, 80, 78, 71, 13, 10, 26, 10)
        val ihdr = byteArrayOf(0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, -60, -119)
        val label = "series $series".encodeToByteArray()
        return signature + ihdr + label + byteArrayOf(0, 0, 0, 0, 73, 69, 78, 68, -82, 66, 96, -126)
    }
}
