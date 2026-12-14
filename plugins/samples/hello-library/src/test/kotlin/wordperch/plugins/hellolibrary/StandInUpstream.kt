package wordperch.plugins.hellolibrary

import wordperch.plugin.testing.library.ContractLibrary
import java.io.ByteArrayInputStream
import java.io.IOException

/**
 * A stand-in for the Hello Library service that serves the contract's synthetic library, [ContractLibrary], the way the
 * real service would: each answer only for the account whose credential it is given. Replace nothing here with real
 * data; when the real service answers differently, change this stand-in to match it and keep the contract passing.
 */
class StandInUpstream : HelloLibraryUpstream {
    /** When set, every call fails as an unreachable service does. */
    @Volatile var offline = false

    private fun reach() { if (offline) throw IOException("stand-in offline") }

    private fun contract(account: HelloLibraryUpstream.Account) = ContractLibrary.accounts.first { it.id.toString() == account.id }

    override suspend fun account(credential: String): HelloLibraryUpstream.Account? {
        reach()
        return ContractLibrary.account(credential)?.let {
            HelloLibraryUpstream.Account(it.id.toString(), it.name, it.created, it.administrator, it.canDownload, it.ageLimit)
        }
    }

    override suspend fun installation() = HelloLibraryUpstream.Installation(ContractLibrary.INSTALL_ID, ContractLibrary.VERSION).also { reach() }

    override suspend fun sections(account: HelloLibraryUpstream.Account): List<HelloLibraryUpstream.Section> {
        reach()
        val sections = contract(account).sections
        return ContractLibrary.sections.filter { it.id in sections }.map { HelloLibraryUpstream.Section(it.id.toString(), it.name) }
    }

    override suspend fun series(account: HelloLibraryUpstream.Account): List<HelloLibraryUpstream.Series> {
        reach()
        return ContractLibrary.visible(contract(account)).map { s ->
            HelloLibraryUpstream.Series(
                s.id.toString(), s.section.toString(), s.name, s.created, s.revision, s.ageRating,
                HelloLibraryUpstream.Person(s.author.id.toString(), s.author.name), s.genres, s.summary,
                s.books.map { b -> HelloLibraryUpstream.Book(b.id.toString(), b.title, b.number, b.pages, b.words, b.isbn, b.released, "en") },
            )
        }
    }

    override suspend fun collections(account: HelloLibraryUpstream.Account): List<HelloLibraryUpstream.Collection> {
        reach()
        return ContractLibrary.collections.map { c -> HelloLibraryUpstream.Collection(c.id.toString(), c.title, c.series.map { it.toString() }.toSet()) }
    }

    override suspend fun cover(account: HelloLibraryUpstream.Account, series: String): HelloLibraryUpstream.Image? {
        reach()
        return ContractLibrary.visible(contract(account)).firstOrNull { it.id.toString() == series }?.let { HelloLibraryUpstream.Image("image/png", it.cover) }
    }

    override suspend fun file(account: HelloLibraryUpstream.Account, book: String): HelloLibraryUpstream.BookFile? {
        reach()
        val (series, b) = ContractLibrary.book(book.toIntOrNull() ?: return null) ?: return null
        if (series !in ContractLibrary.visible(contract(account))) return null
        return HelloLibraryUpstream.BookFile(b.content.size.toLong()) { ByteArrayInputStream(b.content) }
    }

    override suspend fun position(account: HelloLibraryUpstream.Account, book: String): HelloLibraryUpstream.Position? {
        reach()
        return ContractLibrary.progress.firstOrNull { it.account.toString() == account.id && it.book.toString() == book }
            ?.let { HelloLibraryUpstream.Position(it.section, it.anchor, it.updated) }
    }
}
