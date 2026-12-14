package wordperch.reader

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals

/** Every rule for carrying things between editions (#188), checked against the shared vectors in reading.json. */
class FixtureEditionMapTest {
    private val editions = Json.parseToJsonElement(readingFixture).jsonObject.getValue("editions").jsonObject

    private fun texts(key: String): Map<String, String> = editions.getValue(key).jsonArray.associate {
        it.jsonObject.getValue("file").jsonPrimitive.content to it.jsonObject.getValue("canonicalText").jsonPrimitive.content
    }

    private val old = texts("old")
    private val new = texts("new")

    private fun cases(key: String) = editions.getValue(key).jsonArray.map { it.jsonObject }
    private fun JsonObject.str(key: String) = getValue(key).jsonPrimitive.content
    private fun JsonObject.num(key: String) = getValue(key).jsonPrimitive.int
    private fun JsonObject.why() = this["why"]?.jsonPrimitive?.content ?: str("file")
    private fun JsonElement.orNull(): JsonObject? = if (this is JsonNull) null else jsonObject

    @Test
    fun notesFollowTheirPassageWordForWord() {
        for (c in cases("notes")) {
            val expected = c.getValue("expect").orNull()?.let { it.str("file") to it.num("at") }
            assertEquals(expected, EditionMap.locate(new, c.str("file"), c.num("start"), c.str("quote")), c.why())
        }
    }

    @Test
    fun aPlaceFollowsTheTextAfterIt() {
        for (c in cases("places")) {
            val expected = c.getValue("expect").orNull()?.let { it.str("file") to it.num("at") }
            assertEquals(expected, EditionMap.place(old.getValue(c.str("file")), new, c.str("file"), c.num("at")), c.why())
        }
    }

    @Test
    fun aConfirmedRangeCarriesOnlyWhenBothEndsAreFound() {
        for (c in cases("ranges")) {
            val expected = c.getValue("expect").orNull()?.let { Triple(it.str("file"), it.num("start"), it.num("end")) }
            assertEquals(expected, EditionMap.range(old.getValue(c.str("file")), new, c.str("file"), c.num("start"), c.num("end")), c.why())
        }
    }

    @Test
    fun aSectionMatchesByItsTitle() {
        for (c in cases("sections")) {
            val expected = c.getValue("expect").let { if (it is JsonNull) null else it.jsonPrimitive.content }
            assertEquals(expected, EditionMap.section(old.getValue(c.str("file")), new), c.str("file"))
        }
    }
}
