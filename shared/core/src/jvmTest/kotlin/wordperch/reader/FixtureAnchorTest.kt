package wordperch.reader

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

class FixtureAnchorTest {
    @Test
    fun matchesTheSharedEditionVectors() {
        val fixture = requireNotNull(javaClass.getResourceAsStream("/reading.json"))
            .bufferedReader(Charsets.UTF_8).use { Json.parseToJsonElement(it.readText()).jsonObject }
        val resources = fixture.getValue("resources").jsonArray.associate {
            val resource = it.jsonObject
            resource.getValue("file").jsonPrimitive.content to
                resource.getValue("canonicalText").jsonPrimitive.content
        }
        for (item in fixture.getValue("anchors").jsonArray) {
            val anchor = item.jsonObject
            val text = resources.getValue(anchor.getValue("file").jsonPrimitive.content)
            val start = anchor.getValue("startUtf16").jsonPrimitive.int
            val end = anchor.getValue("endUtf16").jsonPrimitive.int
            assertEquals(anchor.getValue("quote").jsonPrimitive.content, anchorQuote(text, start.toDouble(), end.toDouble()))
        }
        for (item in fixture.getValue("invalidOffsets").jsonArray) {
            val offset = item.jsonObject
            val text = resources.getValue(offset.getValue("file").jsonPrimitive.content)
            val at = offset.getValue("at").jsonPrimitive.int
            assertFalse(validOffsets(text, at, at))
        }
        for (item in fixture.getValue("coverage").jsonObject.getValue("vectors").jsonArray) {
            val range = item.jsonObject
            val text = resources.getValue(range.getValue("file").jsonPrimitive.content)
            val pairs = range.getValue("pairs").jsonArray.map { it.jsonPrimitive.int }.toIntArray()
            assertEquals(range.getValue("prefix").jsonPrimitive.int, confirmedPrefixEnd(text, pairs))
        }
    }
}
