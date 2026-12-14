package wordperch.plugins.hellolibrary

import java.io.InputStream

/**
 * The service a Hello Library library lives in, as [HelloLibraryProvider] needs it. Write a client for the real service
 * that implements this, and keep the stand-in in the tests answering exactly as the real service does.
 *
 * Every call is made for one account, named by the credential core passes in. The upstream answers only with what
 * that account may see: its sections, under its age limit. Throw [java.io.IOException] when the service can't be
 * reached; the provider turns that into the contract's failure code.
 */
interface HelloLibraryUpstream : AutoCloseable {
    /** The account [credential] belongs to, or null when the library doesn't know it. */
    suspend fun account(credential: String): Account?

    /** The library's stable identity and version. */
    suspend fun installation(): Installation

    /** The sections [account] may read. */
    suspend fun sections(account: Account): List<Section>

    /** Every series [account] may see, with its books. */
    suspend fun series(account: Account): List<Series>

    /** Every collection; the provider counts only what the account may see in each. */
    suspend fun collections(account: Account): List<Collection>

    /** A series' cover, or null when it has none. */
    suspend fun cover(account: Account, series: String): Image?

    /** One book's file, or null when the account can't see it. */
    suspend fun file(account: Account, book: String): BookFile?

    /** Where [account] stopped reading [book] in the library's own reader, or null. */
    suspend fun position(account: Account, book: String): Position?

    override fun close() {}

    data class Account(
        val id: String,
        val name: String,
        /** When the library created the account, in ISO 8601. */
        val createdAt: String,
        val administrator: Boolean,
        val canDownload: Boolean,
        /** The highest age rating the account may see, or null for none. */
        val ageLimit: Int?,
    )

    data class Installation(val id: String, val version: String)
    data class Section(val id: String, val name: String)
    data class Person(val id: String, val name: String)

    data class Series(
        val id: String,
        val section: String,
        val name: String,
        val createdAt: String,
        /** Changes whenever the series' books or their details change. */
        val revision: String,
        val ageRating: Int,
        val author: Person,
        val genres: List<String>,
        val summary: String,
        val books: List<Book>,
    )

    data class Book(
        val id: String,
        val title: String,
        val number: Double?,
        val pages: Int,
        val words: Long,
        val isbn: String?,
        /** ISO 8601 date. */
        val released: String,
        val language: String?,
    )

    data class Collection(val id: String, val title: String, val series: Set<String>)

    class Image(val type: String, val bytes: ByteArray)

    /** A book's EPUB: its size as the library reports it, and a way to read it from the start. */
    class BookFile(val size: Long, val open: () -> InputStream)

    data class Position(val section: Int, val anchor: String?, val updatedAt: String)
}
