package wordperch.server

import io.ktor.server.application.plugin
import io.ktor.server.routing.HttpMethodRouteSelector
import io.ktor.server.routing.RoutingNode
import io.ktor.server.routing.RoutingRoot
import io.ktor.server.routing.getAllRoutes
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Every /api/v2 route the server answers is in contracts/v2/setup.openapi.json, and the contract names no route
 * the server doesn't have, so the contract the clients are written against can't drift from the server.
 */
class ContractCoverageTest {
    @get:Rule
    val directory = TemporaryFolder()

    private fun contract(): Set<String> {
        val file = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "contracts/v2/setup.openapi.json") }.first { it.isFile }
        val paths = Json.parseToJsonElement(file.readText()).jsonObject["paths"] as JsonObject
        return paths.flatMap { (path, ops) ->
            ops.jsonObject.keys.filter { it in setOf("get", "post", "put", "patch", "delete") }.map { "${it.uppercase()} ${shape(path)}" }
        }.toSet()
    }

    /** "/api/v2/notes/{note}" and "/api/v2/notes/{id}" are the same route. */
    private fun shape(path: String) = path.replace(Regex("\\{[^}]+\\}"), "{}").trimEnd('/')

    private fun path(node: RoutingNode): String =
        generateSequence(node) { it.parent }.toList().reversed().joinToString("") { n ->
            when (val s = n.selector) {
                is HttpMethodRouteSelector -> ""
                else -> s.toString().let { t -> if (t.isEmpty() || t == "<slash>" || t.startsWith("(") || t.startsWith("[")) "" else "/$t" }
            }
        }.replace(Regex("/+"), "/")

    @Test fun theContractListsEveryRouteAndNoOthers() = testApplication {
        val root = directory.root.toPath()
        var app: io.ktor.server.application.Application? = null
        application {
            // With plugins on, so the plugin admin and view routes are served too.
            val store = Store(root.resolve("state"), root.resolve("assets"))
            val host = wordperch.plugin.host.PluginHost(java.nio.file.Files.createDirectories(root.resolve("plugins")), wordperch.server.plugins.SqlitePluginStateStore(store))
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", java.nio.file.Files.createDirectories(root.resolve("web"))), plugins = host)
            app = this
        }
        startApplication()
        val all = app!!.plugin(RoutingRoot).getAllRoutes()
        val served = all.mapNotNull { r ->
            val method = (r.selector as? HttpMethodRouteSelector)?.method?.value ?: return@mapNotNull null
            val p = path(r)
            if (p.startsWith("/api/v2/")) "$method ${shape(p)}" else null
        }.toSet()
        assertTrue(served.size > 100, "found only ${served.size} of ${all.size} routes")
        val written = contract()
        val missing = (served - written).sorted()
        val gone = (written - served).sorted()
        assertTrue(missing.isEmpty() && gone.isEmpty(),
            "Not in the contract:\n" + missing.joinToString("\n") + "\nIn the contract but not served:\n" + gone.joinToString("\n"))
    }

    /**
     * Each contract schema named after a server type lists exactly the fields that type sends, and requires exactly
     * the ones that have no default, so a field added on the server can't go missing from the contract.
     */
    @OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
    @Test fun eachSchemaMatchesTheServerTypeOfTheSameName() {
        val file = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "contracts/v2/setup.openapi.json") }.first { it.isFile }
        val schemas = (Json.parseToJsonElement(file.readText()).jsonObject["components"] as JsonObject)["schemas"] as JsonObject
        val sources = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "services/server/src/main/kotlin") }.first { it.isDirectory }
        val packages = sources.walk().filter { it.isDirectory }.map { it.relativeTo(sources).path.replace(File.separatorChar, '.') }
            .filter { it.startsWith("wordperch") }.toList() + "wordperch.plugin.host" + "wordperch.plugin.api" + "wordperch.study" + "wordperch.intelligence"
        val problems = ArrayList<String>()
        var checked = 0
        for ((name, schema) in schemas) {
            val props = (schema as? JsonObject)?.get("properties") as? JsonObject ?: continue
            val type = packages.firstNotNullOfOrNull { runCatching { Class.forName("$it.$name") }.getOrNull() } ?: continue
            val descriptor = runCatching { kotlinx.serialization.serializer(type).descriptor }.getOrNull() ?: continue
            if (descriptor.kind != kotlinx.serialization.descriptors.StructureKind.CLASS) continue
            checked++
            val fields = (0 until descriptor.elementsCount).associate { descriptor.getElementName(it) to !descriptor.isElementOptional(it) }
            val written = props.keys
            val required = (schema["required"] as? kotlinx.serialization.json.JsonArray)?.map { it.toString().trim('"') }.orEmpty().toSet()
            (fields.keys - written).takeIf { it.isNotEmpty() }?.let { problems += "$name is missing ${it.sorted()}" }
            (written - fields.keys).takeIf { it.isNotEmpty() }?.let { problems += "$name names ${it.sorted()}, which the server doesn't send" }
            val needed = fields.filterValues { it }.keys
            if (needed != required) problems += "$name requires ${required.sorted()}, the server ${needed.sorted()}"
        }
        assertTrue(checked > 100, "checked only $checked schemas")
        assertTrue(problems.isEmpty(), "${problems.size} schemas differ from the server:\n" + problems.joinToString("\n"))
    }
}
