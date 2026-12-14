package wordperch.plugin.testing.library

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.time.OffsetDateTime

/**
 * The WordPerch Library Protocol's OpenAPI document (`contracts/library/v1.openapi.json`), used to check real
 * traffic. [request] and [response] return what one exchange gets wrong, empty when it conforms.
 *
 * It checks the JSON Schema keywords the document uses and fails on any other, so a schema that starts using a new
 * keyword can't pass unchecked.
 */
class LibraryProtocolSchema(private val document: JsonObject = load()) {
    /** One operation: its method, its path under the base with `{name}` placeholders, and its capability. */
    class Operation(val id: String, val method: String, val path: String, val capability: String?, internal val spec: JsonObject)

    val operations: List<Operation> = document.getValue("paths").jsonObject.flatMap { (path, methods) ->
        methods.jsonObject.map { (method, spec) ->
            Operation(spec.jsonObject.getValue("operationId").jsonPrimitive.content, method.uppercase(), path,
                spec.jsonObject["x-wordperch-capability"]?.jsonPrimitive?.content, spec.jsonObject)
        }
    }

    /** The operation [method] and [path] (relative to the base, already split from its query) name, with its path values. */
    fun match(method: String, path: String): Pair<Operation, Map<String, String>>? {
        val parts = path.split('/')
        for (operation in operations) {
            if (operation.method != method) continue
            val template = operation.path.split('/')
            if (template.size != parts.size) continue
            val values = HashMap<String, String>()
            val matches = template.indices.all { i ->
                val t = template[i]
                if (t.startsWith('{') && t.endsWith('}')) {
                    values[t.removeSurrounding("{", "}")] = java.net.URLDecoder.decode(parts[i].replace("+", "%2B"), Charsets.UTF_8)
                    parts[i].isNotEmpty()
                } else t == parts[i]
            }
            if (matches) return operation to values
        }
        return null
    }

    /** What a request to [operation] gets wrong: its query, its credential or its body. */
    fun request(operation: Operation, query: Map<String, String>, authorization: String?, body: String?): List<String> {
        val problems = ArrayList<String>()
        val at = operation.id
        for (parameter in operation.spec["parameters"]?.jsonArray.orEmpty().map { it.jsonObject }) {
            if (parameter.getValue("in").jsonPrimitive.content != "query") continue
            val name = parameter.getValue("name").jsonPrimitive.content
            val value = query[name]
            if (value == null) {
                if (parameter["required"]?.jsonPrimitive?.booleanOrNull == true) problems += "$at: query parameter $name is missing"
                continue
            }
            val schema = parameter.getValue("schema").jsonObject
            val element = if (types(schema).contains("integer")) value.toLongOrNull()?.let(::JsonPrimitive) ?: JsonPrimitive(value) else JsonPrimitive(value)
            problems += check(element, schema, "$at?$name")
        }
        val known = operation.spec["parameters"]?.jsonArray.orEmpty().map { it.jsonObject.getValue("name").jsonPrimitive.content }.toSet()
        query.keys.filter { it !in known }.forEach { problems += "$at: unknown query parameter $it" }
        val secured = operation.spec["security"]?.jsonArray?.isEmpty() != true
        if (secured && authorization?.startsWith("Bearer ") != true) problems += "$at: no bearer credential"
        if (!secured && authorization != null) problems += "$at: a credential was sent to an operation that needs none"
        val schema = operation.spec["requestBody"]?.jsonObject?.getValue("content")?.jsonObject?.get("application/json")?.jsonObject?.getValue("schema")?.jsonObject
        when {
            schema == null && !body.isNullOrEmpty() -> problems += "$at: a body was sent to an operation that takes none"
            schema != null && body.isNullOrEmpty() -> problems += "$at: the body is missing"
            schema != null -> problems += parse(body!!, at)?.let { check(it, schema, "$at request") } ?: listOf("$at: the request body is not JSON")
        }
        return problems
    }

    /** What a response from [operation] gets wrong: an unlisted status, content type or header, or its body. */
    fun response(operation: Operation, status: Int, contentType: String?, header: (String) -> String?, body: ByteArray): List<String> {
        val at = "${operation.id} $status"
        val spec = operation.spec.getValue("responses").jsonObject[status.toString()]?.jsonObject?.let(::resolve)
            ?: return listOf("${operation.id}: status $status is not listed")
        val problems = ArrayList<String>()
        spec["headers"]?.jsonObject?.forEach { (name, h) ->
            val value = header(name)
            if (value == null) {
                if (h.jsonObject["required"]?.jsonPrimitive?.booleanOrNull == true) problems += "$at: header $name is missing"
            } else {
                val schema = h.jsonObject.getValue("schema").jsonObject
                val element = if (types(schema).contains("integer")) value.toLongOrNull()?.let(::JsonPrimitive) ?: JsonPrimitive(value) else JsonPrimitive(value)
                problems += check(element, schema, "$at $name")
            }
        }
        val content = spec["content"]?.jsonObject
        if (content == null) {
            if (body.isNotEmpty()) problems += "$at: a body was sent where none is listed"
            return problems
        }
        val type = contentType?.substringBefore(';')?.trim()
        val media = content[type]?.jsonObject ?: return problems + "$at: content type $type is not listed"
        if (type == "application/json") {
            problems += parse(body.decodeToString(), at)?.let { check(it, media.getValue("schema").jsonObject, at) }
                ?: listOf("$at: the body is not JSON")
        } else if (body.isEmpty()) {
            problems += "$at: the body is empty"
        }
        return problems
    }

    /** What [element] gets wrong against [schema], each problem prefixed by where it is. */
    fun check(element: JsonElement, schema: JsonObject, at: String = "$"): List<String> {
        val s = resolve(schema)
        val problems = ArrayList<String>()
        for (keyword in s.keys) if (keyword !in KEYWORDS) problems += "$at: the checker does not know the keyword $keyword"
        s["oneOf"]?.jsonArray?.let { options ->
            val passing = options.count { check(element, it.jsonObject, at).isEmpty() }
            if (passing != 1) problems += "$at: matches $passing of the oneOf options, not exactly one"
        }
        val types = types(s)
        if (types.isNotEmpty() && types.none { matches(element, it) }) {
            return problems + "$at: expected ${types.joinToString(" or ")}, got ${describe(element)}"
        }
        s["const"]?.let { if (it != element) problems += "$at: expected $it" }
        s["enum"]?.jsonArray?.let { if (element !in it) problems += "$at: ${describe(element)} is not one of $it" }
        if (element is JsonPrimitive && element.isString) {
            s["pattern"]?.jsonPrimitive?.content?.let { if (!Regex(it).containsMatchIn(element.content)) problems += "$at: does not match $it" }
            if (s["format"]?.jsonPrimitive?.content == "date-time" &&
                runCatching { OffsetDateTime.parse(element.content) }.isFailure) problems += "$at: not an RFC 3339 date-time"
        }
        if (element is JsonPrimitive && !element.isString) element.doubleOrNull?.let { n ->
            s["minimum"]?.jsonPrimitive?.doubleOrNull?.let { if (n < it) problems += "$at: below $it" }
            s["maximum"]?.jsonPrimitive?.doubleOrNull?.let { if (n > it) problems += "$at: above $it" }
        }
        if (element is JsonObject) {
            val properties = s["properties"]?.jsonObject ?: JsonObject(emptyMap())
            s["required"]?.jsonArray?.map { it.jsonPrimitive.content }?.forEach { if (it !in element) problems += "$at: $it is missing" }
            for ((name, value) in element) {
                val property = properties[name]?.jsonObject
                when {
                    property != null -> problems += check(value, property, "$at.$name")
                    s["additionalProperties"]?.jsonPrimitive?.booleanOrNull == false -> problems += "$at: $name is not allowed"
                }
            }
        }
        if (element is JsonArray) s["items"]?.jsonObject?.let { items ->
            element.forEachIndexed { i, item -> problems += check(item, items, "$at[$i]") }
        }
        return problems
    }

    private fun resolve(schema: JsonObject): JsonObject {
        val ref = schema["\$ref"]?.jsonPrimitive?.content ?: return schema
        require(ref.startsWith("#/")) { "only local references are supported: $ref" }
        val target = ref.removePrefix("#/").split('/').fold(document as JsonElement) { node, key -> node.jsonObject.getValue(key) }.jsonObject
        return resolve(JsonObject(target + (schema - "\$ref")))
    }

    private fun types(schema: JsonObject): List<String> = when (val type = schema["type"]) {
        null -> emptyList()
        is JsonArray -> type.map { it.jsonPrimitive.content }
        else -> listOf(type.jsonPrimitive.content)
    }

    private fun matches(element: JsonElement, type: String): Boolean = when (type) {
        "null" -> element is JsonNull
        "object" -> element is JsonObject
        "array" -> element is JsonArray
        "string" -> element is JsonPrimitive && element.isString
        "boolean" -> element is JsonPrimitive && !element.isString && element.booleanOrNull != null
        "integer" -> element is JsonPrimitive && !element.isString && element.longOrNull != null
        "number" -> element is JsonPrimitive && !element.isString && element !is JsonNull && element.doubleOrNull != null
        else -> false
    }

    private fun describe(element: JsonElement) = when {
        element is JsonNull -> "null"
        element is JsonObject -> "an object"
        element is JsonArray -> "an array"
        element is JsonPrimitive && element.isString -> "the string \"${element.content.take(40)}\""
        else -> element.toString()
    }

    private fun parse(text: String, at: String): JsonElement? = try {
        Json.parseToJsonElement(text)
    } catch (_: Exception) {
        null
    }

    companion object {
        /** Where the kit carries the document, copied from `contracts/library` at build time. */
        const val RESOURCE = "/wordperch/library/v1.openapi.json"

        private val KEYWORDS = setOf(
            "\$ref", "type", "properties", "required", "additionalProperties", "items", "enum", "const", "oneOf",
            "pattern", "minimum", "maximum", "format", "description", "contentMediaType",
        )

        fun load(): JsonObject = Json.parseToJsonElement(
            checkNotNull(LibraryProtocolSchema::class.java.getResource(RESOURCE)) { "the kit is missing $RESOURCE" }.readText(),
        ).jsonObject
    }
}
