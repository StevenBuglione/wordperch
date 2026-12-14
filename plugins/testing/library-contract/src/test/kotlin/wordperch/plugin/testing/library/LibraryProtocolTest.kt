package wordperch.plugin.testing.library

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.library.LibraryCapability
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The native protocol (`contracts/library/v1.openapi.json`) and the Kotlin contract describe the same thing: one
 * operation per method, the same optional capabilities, the same failure codes. A change to one fails here until
 * the other follows.
 */
class LibraryProtocolTest {
    private val protocol: JsonObject = generateSequence(File("").absoluteFile) { it.parentFile }
        .map { File(it, "contracts/library/v1.openapi.json") }.first { it.isFile }
        .let { Json.parseToJsonElement(it.readText()).jsonObject }

    private val operations: Map<String, String?> = protocol.getValue("paths").jsonObject.values.flatMap { path ->
        path.jsonObject.values.map { op ->
            op.jsonObject.getValue("operationId").jsonPrimitive.content to op.jsonObject["x-wordperch-capability"]?.jsonPrimitive?.content
        }
    }.toMap() - "discover"

    /** The contract's own methods: public, not static, no compiler bridges (`$default`, `$suspendImpl`, `access$`). */
    private val declared = LibraryProvider::class.java.declaredMethods.filter {
        java.lang.reflect.Modifier.isPublic(it.modifiers) && !java.lang.reflect.Modifier.isStatic(it.modifiers) && !it.isSynthetic && '$' !in it.name
    }

    /** The contract's operations: every method but the properties and [LibraryProvider.close]. */
    private val methods = declared.map { it.name }.toSet() - setOf("getKind", "getCapabilities", "close")

    /** Methods with a default body, which only optional operations have. */
    private val defaulted = declared.filter { it.isDefault }.map { it.name }.toSet() - "close"

    @Test fun everyMethodIsOneOperation() {
        assertEquals(methods.sorted(), operations.keys.sorted())
    }

    @Test fun optionalOperationsNameTheirCapability() {
        assertEquals(defaulted.sorted(), operations.filterValues { it != null }.keys.sorted(), "only methods with a default are optional")
        val expected = mapOf(
            "exchange" to LibraryCapability.PASSWORD_EXCHANGE, "writeProgress" to LibraryCapability.PROGRESS_WRITE,
            "changes" to LibraryCapability.CHANGE_FEED,
        ) + listOf("readingLists", "readingListItems", "createReadingList", "addToReadingList", "removeFromReadingList")
            .associateWith { LibraryCapability.READING_LISTS }
        assertEquals(expected.mapValues { it.value.name }, operations.filterValues { it != null })
    }

    @Test fun capabilitiesAndFailureCodesMatch() {
        val schemas = protocol.getValue("components").jsonObject.getValue("schemas").jsonObject
        fun enum(name: String, field: String? = null): Set<String> {
            var schema = schemas.getValue(name).jsonObject
            if (field != null) schema = schema.getValue("properties").jsonObject.getValue(field).jsonObject
            return schema.getValue("enum").jsonArray.map { it.jsonPrimitive.content }.toSet()
        }
        assertEquals(LibraryCapability.entries.map { it.name }.toSet(), enum("Capability"))
        assertEquals(LibraryFailure.CODES, enum("Failure", "code"))
    }
}
