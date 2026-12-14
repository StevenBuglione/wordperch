package wordperch.plugins.protocol

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import wordperch.plugin.api.library.BookListing
import wordperch.plugin.api.library.Person
import wordperch.plugin.api.library.ProgressLocator
import wordperch.plugin.api.library.ReadingList
import wordperch.plugin.api.library.SeriesListing
import wordperch.plugin.api.library.SeriesRef

// The protocol's JSON bodies, as `contracts/library/v1.openapi.json` names them. A field the schema requires has no
// default, so a server that leaves one out fails as `upstream_contract`; fields a later minor may add are ignored.

@Serializable internal class Discovery(val protocol: String, val kind: String, val capabilities: List<String>)

@Serializable internal class Installation(val installId: String?, val version: String, val administrator: Boolean)

@Serializable internal class Link(val secret: String)

@Serializable internal class AgeLimitBody(val rating: Int, val includeUnrated: Boolean)

@Serializable internal class Account(val id: String, val name: String, val createdAt: String, val canDownload: Boolean, val ageLimit: AgeLimitBody?)

@Serializable internal class Section(val id: String, val name: String)

@Serializable internal class SeriesListingBody(
    val id: String, val section: String, val name: String, val sortName: String?, val createdAt: String, val revision: String,
    val wordCount: Long, val pages: Int, val pagesRead: Int, val lastReadAt: String?,
) {
    fun toListing() = SeriesListing(id, section, name, sortName, createdAt, revision, wordCount, pages, pagesRead, lastReadAt)
}

@Serializable internal class CatalogPageBody(val rows: List<SeriesListingBody>, val hasMore: Boolean)

@Serializable internal class SeriesRefBody(val id: String, val section: String, val name: String) {
    fun toRef() = SeriesRef(id, section, name)
}

@Serializable internal class SeriesPageBody(val rows: List<SeriesRefBody>, val hasMore: Boolean, val total: Int?)

@Serializable internal class SeriesMetadataBody(val summary: String?, val genres: List<String>, val releaseYear: Int?, val writers: List<String>, val totalCount: Int? = null)

@Serializable internal class PersonBody(val id: String, val name: String?) {
    fun toPerson() = Person(id, name)
}

@Serializable internal class CollectionBody(val id: String, val title: String?, val itemCount: Int?)

@Serializable internal class BookRefBody(val id: String, val title: String?)

@Serializable internal class BookListingBody(
    val id: String, val number: Double?, val volumeName: String?, val title: String?, val titleName: String?, val range: String?,
    val special: Boolean, val pages: Int, val pagesRead: Int, val lastReadAt: String?, val summary: String?, val writers: List<PersonBody>,
    val genres: List<String>, val ageRating: Int, val releaseDate: String?, val language: String?, val isbn: String?, val wordCount: Long,
    val formats: List<String>, val createdAt: String?, val tags: List<String> = emptyList(),
) {
    fun toListing() = BookListing(id, number, volumeName, title, titleName, range, special, pages, pagesRead, lastReadAt, summary,
        writers.map(PersonBody::toPerson), genres, ageRating, releaseDate, language, isbn, wordCount, formats, createdAt, tags)
}

@Serializable internal class ProgressBody(
    val book: String, val section: Int? = null, val anchor: String? = null, val fraction: Double? = null,
    val locator: String? = null, val updatedAt: String? = null,
) {
    fun toLocator() = ProgressLocator(book, section, anchor, fraction, locator, updatedAt)

    companion object {
        fun of(p: ProgressLocator) = ProgressBody(p.book, p.section, p.anchor, p.fraction, p.locator, p.updatedAt)
    }
}

/** Changes stay raw here: each is one of two shapes, told apart by its `type`. */
@Serializable internal class ChangePageBody(val changes: List<JsonElement>, val cursor: String, val hasMore: Boolean)

@Serializable internal class ReadingListBody(val id: String, val title: String, val itemCount: Int, val promoted: Boolean, val owner: String?) {
    fun toList() = ReadingList(id, title, itemCount, promoted, owner)
}

@Serializable internal class ReadingListItemBody(val id: String, val order: Int, val series: String, val book: String)
