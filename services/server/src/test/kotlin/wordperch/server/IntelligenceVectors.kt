package wordperch.server

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.assertTrue

/**
 * The Intelligence vectors under `tests/fixtures/intelligence/` (#268): what Kotlin answers, for the Rust port of
 * M8 to match byte for byte. Each test fails when its committed file is not what Kotlin answers now; run it with
 * `-Pwordperch.test.writeIntelligenceVectors=true` to write the file again. Every input is synthetic, and nothing
 * depends on the clock, the JDK's patch release or a random value.
 */
internal object IntelligenceVectors {
    private val write = System.getProperty("wordperch.test.writeIntelligenceVectors") == "true"

    fun check(name: String, vectors: JsonElement) {
        val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/intelligence/$name")
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        if (write) {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/intelligence/$name is not what Kotlin answers now: run this test with " +
                "-Pwordperch.test.writeIntelligenceVectors=true")
    }

    /** Objects one key per line; arrays one compact element per line, so a diff shows the case that changed. */
    fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") { "$indent  " + compact(it) }
        else -> compact(element)
    }

    fun compact(element: JsonElement): String = Json.encodeToString(JsonElement.serializer(), element)
}
