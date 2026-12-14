package __package__

import wordperch.plugin.testing.library.ContractLibrary
import java.io.ByteArrayInputStream
import java.io.IOException

/**
 * A stand-in for the __label__ service that serves the contract's synthetic library, [ContractLibrary], the way the
 * real service would: each answer only for the account whose credential it is given. Replace nothing here with real
 * data; when the real service answers differently, change this stand-in to match it and keep the contract passing.
 */
class StandInUpstream : __Name__Upstream {
    /** When set, every call fails as an unreachable service does. */
    @Volatile var offline = false

    private fun reach() { if (offline) throw IOException("stand-in offline") }

    private fun contract(account: __Name__Upstream.Account) = ContractLibrary.accounts.first { it.id.toString() == account.id }

    override suspend fun account(credential: String): __Name__Upstream.Account? {
        reach()
        return ContractLibrary.account(credential)?.let {
            __Name__Upstream.Account(it.id.toString(), it.name, it.created, it.administrator, it.canDownload, it.ageLimit)
        }
    }

    override suspend fun installation() = __Name__Upstream.Installation(ContractLibrary.INSTALL_ID, ContractLibrary.VERSION).also { reach() }

    override suspend fun sections(account: __Name__Upstream.Account): List<__Name__Upstream.Section> {
        reach()
        val sections = contract(account).sections
        return ContractLibrary.sections.filter { it.id in sections }.map { __Name__Upstream.Section(it.id.toString(), it.name) }
    }

    override suspend fun series(account: __Name__Upstream.Account): List<__Name__Upstream.Series> {
        reach()
        return ContractLibrary.visible(contract(account)).map { s ->
            __Name__Upstream.Series(
                s.id.toString(), s.section.toString(), s.name, s.created, s.revision, s.ageRating,
                __Name__Upstream.Person(s.author.id.toString(), s.author.name), s.genres, s.summary,
                s.books.map { b -> __Name__Upstream.Book(b.id.toString(), b.title, b.number, b.pages, b.words, b.isbn, b.released, "en") },
            )
        }
    }

    override suspend fun collections(account: __Name__Upstream.Account): List<__Name__Upstream.Collection> {
        reach()
        return ContractLibrary.collections.map { c -> __Name__Upstream.Collection(c.id.toString(), c.title, c.series.map { it.toString() }.toSet()) }
    }

    override suspend fun cover(account: __Name__Upstream.Account, series: String): __Name__Upstream.Image? {
        reach()
        return ContractLibrary.visible(contract(account)).firstOrNull { it.id.toString() == series }?.let { __Name__Upstream.Image("image/png", it.cover) }
    }

    override suspend fun file(account: __Name__Upstream.Account, book: String): __Name__Upstream.BookFile? {
        reach()
        val (series, b) = ContractLibrary.book(book.toIntOrNull() ?: return null) ?: return null
        if (series !in ContractLibrary.visible(contract(account))) return null
        return __Name__Upstream.BookFile(b.content.size.toLong()) { ByteArrayInputStream(b.content) }
    }

    override suspend fun position(account: __Name__Upstream.Account, book: String): __Name__Upstream.Position? {
        reach()
        return ContractLibrary.progress.firstOrNull { it.account.toString() == account.id && it.book.toString() == book }
            ?.let { __Name__Upstream.Position(it.section, it.anchor, it.updated) }
    }
}
