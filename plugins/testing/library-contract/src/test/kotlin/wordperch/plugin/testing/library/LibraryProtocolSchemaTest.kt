package wordperch.plugin.testing.library

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The schema checker the reference server runs on its traffic finds what it should, so a clean run means something. */
class LibraryProtocolSchemaTest {
    private val schema = LibraryProtocolSchema()
    private val document = LibraryProtocolSchema.load()

    private fun component(name: String): JsonObject =
        document.getValue("components").jsonObject.getValue("schemas").jsonObject.getValue(name).jsonObject

    private fun problems(name: String, json: String) = schema.check(Json.parseToJsonElement(json), component(name))

    private fun op(id: String) = schema.operations.single { it.id == id }

    private val account = """{"id":"2","name":"ada","createdAt":"2026-02-03T04:05:06Z","canDownload":true,"ageLimit":null}"""

    @Test fun aConformingBodyPasses() {
        assertEquals(emptyList(), problems("Account", account))
        assertEquals(emptyList(), problems("Change", """{"type":"removed","series":"10"}"""))
    }

    @Test fun shapesAreChecked() {
        assertTrue(problems("Account", account.replace(""","ageLimit":null""", "")).any { "ageLimit is missing" in it })
        assertTrue(problems("Account", account.replace("}", ""","extra":1}""")).any { "extra is not allowed" in it })
        assertTrue(problems("Account", account.replace("true", "\"yes\"")).any { "canDownload" in it })
        assertTrue(problems("Account", account.replace("2026-02-03T04:05:06Z", "yesterday")).any { "date-time" in it })
        assertTrue(problems("Failure", """{"code":"teapot"}""").any { "not one of" in it })
        assertTrue(problems("Discovery", """{"protocol":"2","kind":"x","capabilities":[]}""").any { "does not match" in it })
        assertTrue(problems("Progress", """{"book":"1","fraction":1.5}""").any { "above" in it })
        assertTrue(problems("Change", """{"type":"changed","series":"10"}""").any { "oneOf" in it })
        assertTrue(problems("SeriesPage", """{"rows":[{"id":1,"section":"1","name":"x"}],"hasMore":false,"total":null}""").any { "rows[0].id" in it })
    }

    @Test fun anUnknownKeywordIsAProblemNotAPass() {
        val strict = Json.parseToJsonElement("""{"type":"string","maxLength":3}""").jsonObject
        assertTrue(schema.check(Json.parseToJsonElement("\"abcdef\""), strict).any { "maxLength" in it })
    }

    @Test fun requestsAreChecked() {
        assertEquals(emptyList(), schema.request(op("catalog"), mapOf("page" to "1", "size" to "10"), "Bearer k", ""))
        assertTrue(schema.request(op("catalog"), mapOf("page" to "1"), "Bearer k", "").any { "size is missing" in it })
        assertTrue(schema.request(op("catalog"), mapOf("page" to "one", "size" to "1"), "Bearer k", "").any { "catalog?page" in it })
        assertTrue(schema.request(op("catalog"), mapOf("page" to "1", "size" to "1", "sort" to "x"), "Bearer k", "").any { "unknown query" in it })
        assertTrue(schema.request(op("account"), emptyMap(), null, "").any { "no bearer" in it })
        assertTrue(schema.request(op("exchange"), emptyMap(), "Bearer k", """{"username":"a","password":"b"}""").any { "needs none" in it })
        assertTrue(schema.request(op("createReadingList"), emptyMap(), "Bearer k", """{"name":"x"}""").any { "title is missing" in it })
    }

    @Test fun responsesAreChecked() {
        val none: (String) -> String? = { null }
        assertEquals(emptyList(), schema.response(op("account"), 200, "application/json", none, account.encodeToByteArray()))
        assertTrue(schema.response(op("account"), 404, "application/json", none, """{"code":"upstream_not_found"}""".encodeToByteArray()).any { "not listed" in it })
        assertTrue(schema.response(op("account"), 200, "text/html", none, "<p>".encodeToByteArray()).any { "content type" in it })
        assertTrue(schema.response(op("content"), 200, "application/epub+zip", none, byteArrayOf(1)).any { "Repr-Digest is missing" in it })
        assertTrue(schema.response(op("writeProgress"), 409, null, none, """{"code":"upstream_contract"}""".encodeToByteArray()).any { "none is listed" in it })
        assertEquals(emptyList(), schema.response(op("readingLists"), 501, "application/json", none, """{"code":"upstream_unsupported"}""".encodeToByteArray()))
    }

    @Test fun pathsMatchTheirOperation() {
        val (operation, values) = checkNotNull(schema.match("DELETE", "/v1/reading-lists/5/items/a%2Fb"))
        assertEquals("removeFromReadingList", operation.id)
        assertEquals(mapOf("list" to "5", "item" to "a/b"), values)
        assertEquals(null, schema.match("PATCH", "/v1/account"))
    }
}
