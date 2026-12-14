package wordperch.plugin.host.wasm

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugins.hellolibrary.HelloLibraryUpstream
import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream
import java.util.Base64

/**
 * The contract's synthetic library as Hello Library's upstream, as the sample's own tests serve it. The JVM plugin and the
 * Wasm guest are both measured against this one stand-in.
 */
class ContractUpstream : HelloLibraryUpstream {
    @Volatile var offline = false

    private fun reach() { if (offline) throw IOException("stand-in offline") }
    private fun contract(account: HelloLibraryUpstream.Account) = ContractLibrary.accounts.first { it.id.toString() == account.id }

    override suspend fun account(credential: String) = ContractLibrary.account(credential).also { reach() }?.let {
        HelloLibraryUpstream.Account(it.id.toString(), it.name, it.created, it.administrator, it.canDownload, it.ageLimit)
    }

    override suspend fun installation() = HelloLibraryUpstream.Installation(ContractLibrary.INSTALL_ID, ContractLibrary.VERSION).also { reach() }

    override suspend fun sections(account: HelloLibraryUpstream.Account) = contract(account).sections.also { reach() }.let { ids ->
        ContractLibrary.sections.filter { it.id in ids }.map { HelloLibraryUpstream.Section(it.id.toString(), it.name) }
    }

    override suspend fun series(account: HelloLibraryUpstream.Account) = ContractLibrary.visible(contract(account)).also { reach() }.map { s ->
        HelloLibraryUpstream.Series(
            s.id.toString(), s.section.toString(), s.name, s.created, s.revision, s.ageRating,
            HelloLibraryUpstream.Person(s.author.id.toString(), s.author.name), s.genres, s.summary,
            s.books.map { b -> HelloLibraryUpstream.Book(b.id.toString(), b.title, b.number, b.pages, b.words, b.isbn, b.released, "en") },
        )
    }

    override suspend fun collections(account: HelloLibraryUpstream.Account) = ContractLibrary.collections.also { reach() }.map { c ->
        HelloLibraryUpstream.Collection(c.id.toString(), c.title, c.series.map { it.toString() }.toSet())
    }

    override suspend fun cover(account: HelloLibraryUpstream.Account, series: String) =
        ContractLibrary.visible(contract(account)).also { reach() }.firstOrNull { it.id.toString() == series }?.let { HelloLibraryUpstream.Image("image/png", it.cover) }

    override suspend fun file(account: HelloLibraryUpstream.Account, book: String): HelloLibraryUpstream.BookFile? {
        reach()
        val (series, b) = ContractLibrary.book(book.toIntOrNull() ?: return null) ?: return null
        if (series !in ContractLibrary.visible(contract(account))) return null
        return HelloLibraryUpstream.BookFile(b.content.size.toLong()) { ByteArrayInputStream(b.content) }
    }

    override suspend fun position(account: HelloLibraryUpstream.Account, book: String) = ContractLibrary.progress.also { reach() }
        .firstOrNull { it.account.toString() == account.id && it.book.toString() == book }?.let { HelloLibraryUpstream.Position(it.section, it.anchor, it.updated) }
}

/** Serves a [HelloLibraryUpstream] to the Wasm guest as JSON, in the shapes `wit/library.wit` gives. */
class JsonUpstream(private val upstream: HelloLibraryUpstream) : WasmUpstream {
    override suspend fun call(op: String, input: JsonObject): JsonElement {
        val account = (input["account"] as? JsonObject)?.let(::account)
        val text = { key: String -> input[key]!!.jsonPrimitive.content }
        return when (op) {
            "account" -> upstream.account(text("credential"))?.let(::json) ?: JsonNull
            "installation" -> upstream.installation().let { buildJsonObject { put("id", it.id); put("version", it.version) } }
            "sections" -> buildJsonArray { upstream.sections(account!!).forEach { add(buildJsonObject { put("id", it.id); put("name", it.name) }) } }
            "series" -> buildJsonArray { upstream.series(account!!).forEach { add(json(it)) } }
            "collections" -> buildJsonArray {
                upstream.collections(account!!).forEach { c ->
                    add(buildJsonObject { put("id", c.id); put("title", c.title); put("series", JsonArray(c.series.map(::JsonPrimitive))) })
                }
            }
            "cover" -> upstream.cover(account!!, text("series"))?.let {
                buildJsonObject { put("type", it.type); put("bytes", Base64.getEncoder().encodeToString(it.bytes)) }
            } ?: JsonNull
            "file" -> upstream.file(account!!, text("book"))?.let { buildJsonObject { put("size", it.size) } } ?: JsonNull
            "position" -> upstream.position(account!!, text("book"))?.let {
                buildJsonObject { put("section", it.section); put("anchor", it.anchor); put("updatedAt", it.updatedAt) }
            } ?: JsonNull
            else -> throw IllegalArgumentException("unknown upstream operation")
        }
    }

    override fun open(account: JsonObject, book: String): InputStream? =
        kotlinx.coroutines.runBlocking { upstream.file(account(account), book) }?.open?.invoke()

    override fun close() = upstream.close()

    private fun account(o: JsonObject) = HelloLibraryUpstream.Account(
        o["id"]!!.jsonPrimitive.content, o["name"]!!.jsonPrimitive.content, o["createdAt"]!!.jsonPrimitive.content,
        o["administrator"]!!.jsonPrimitive.booleanOrNull!!, o["canDownload"]!!.jsonPrimitive.booleanOrNull!!, o["ageLimit"]?.jsonPrimitive?.intOrNull,
    )

    private fun json(a: HelloLibraryUpstream.Account) = buildJsonObject {
        put("id", a.id); put("name", a.name); put("createdAt", a.createdAt); put("administrator", a.administrator)
        put("canDownload", a.canDownload); put("ageLimit", a.ageLimit)
    }

    private fun json(s: HelloLibraryUpstream.Series) = buildJsonObject {
        put("id", s.id); put("section", s.section); put("name", s.name); put("createdAt", s.createdAt); put("revision", s.revision)
        put("ageRating", s.ageRating); put("author", buildJsonObject { put("id", s.author.id); put("name", s.author.name) })
        put("genres", JsonArray(s.genres.map(::JsonPrimitive))); put("summary", s.summary)
        put("books", buildJsonArray {
            s.books.forEach { b ->
                add(buildJsonObject {
                    put("id", b.id); put("title", b.title); put("number", b.number); put("pages", b.pages); put("words", b.words)
                    put("isbn", b.isbn); put("released", b.released); put("language", b.language)
                })
            }
        })
    }
}
