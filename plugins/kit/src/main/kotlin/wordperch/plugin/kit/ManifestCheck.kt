package wordperch.plugin.kit

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import wordperch.plugin.api.Permission
import wordperch.plugin.api.PluginApi
import wordperch.plugin.api.PluginManifest
import java.io.File

/**
 * What the kit found in one plugin's manifest. [problems] stop the server loading the plugin, or the kit accepting
 * it; [advice] is what a reviewer or registry would ask about, and doesn't fail the check.
 */
data class ManifestReport(val path: String, val problems: List<String>, val advice: List<String>) {
    val ok get() = problems.isEmpty()

    override fun toString() = buildString {
        append(if (ok) "ok: " else "refused: ").append(path)
        problems.forEach { append("\n  problem: ").append(it) }
        advice.forEach { append("\n  advice: ").append(it) }
    }
}

/**
 * Checks a plugin's `plugin.json` with the server's own rules ([PluginManifest.problems]), and with the kit's: no
 * unknown fields, a named plugin API minor, and a `main` class that exists when the plugin's sources are at hand.
 */
object ManifestCheck {
    private val strict = Json { ignoreUnknownKeys = false }

    /** Checks [target]: a plugin folder (its `src/main/resources/META-INF/wordperch/plugin.json`) or the file itself. */
    fun check(target: File): ManifestReport {
        val plugin = if (target.isDirectory) target else null
        val file = plugin?.resolve("src/main/resources/${PluginManifest.PATH}") ?: target
        if (!file.isFile) return ManifestReport(file.path, listOf("no plugin.json here; a plugin keeps it at src/main/resources/${PluginManifest.PATH}"), emptyList())
        return check(file.readText(), file.path, plugin)
    }

    /** Checks the manifest [text]. With [plugin], also looks for the `main` class in its sources. */
    fun check(text: String, path: String = PluginManifest.PATH, plugin: File? = null): ManifestReport {
        val fields = try {
            Json.parseToJsonElement(text).jsonObject
        } catch (_: SerializationException) {
            return ManifestReport(path, listOf("plugin.json is not a JSON object"), emptyList())
        } catch (_: IllegalArgumentException) {
            return ManifestReport(path, listOf("plugin.json is not a JSON object"), emptyList())
        }
        val manifest = try {
            strict.decodeFromJsonElement(PluginManifest.serializer(), fields)
        } catch (failure: SerializationException) {
            return ManifestReport(path, listOf(plain(failure, fields)), emptyList())
        } catch (failure: IllegalArgumentException) {
            return ManifestReport(path, listOf(plain(failure, fields)), emptyList())
        }
        val problems = manifest.problems().toMutableList()
        val advice = mutableListOf<String>()
        if ("apiMinor" !in fields) problems += "name the plugin API minor you built against, as \"apiMinor\": ${PluginApi.MINOR}"
        if (plugin != null && !hasClass(plugin, manifest.main)) problems += "main names ${manifest.main}, but src/main/kotlin has no such class"
        if (manifest.description.isBlank()) advice += "describe what the plugin does and what it sends where; owners read it before granting permissions"
        if (manifest.author.isBlank()) advice += "name the author; owners see it next to the permissions"
        for (permission in manifest.permissions) {
            if (permission.startsWith(Permission.NETWORK_PREFIX + "*.")) advice += "'$permission' allows every subdomain; name the exact hosts if you can"
        }
        if (manifest.permissions.none { it.startsWith(Permission.NETWORK_PREFIX) } && manifest.description.contains("sends", true))
            advice += "the description says the plugin sends something, but it asks for no network: permission"
        return ManifestReport(path, problems, advice)
    }

    /** A serialization failure in plain words: which field is missing, unknown or of the wrong type. */
    private fun plain(failure: Exception, fields: JsonObject): String {
        val known = PluginManifest.serializer().descriptor.let { d -> (0 until d.elementsCount).map(d::getElementName) }
        val unknown = fields.keys - known.toSet()
        if (unknown.isNotEmpty()) return "unknown field${if (unknown.size > 1) "s" else ""} ${unknown.sorted().joinToString { "'$it'" }}; the fields are ${known.joinToString()}"
        val required = listOf("id", "name", "version", "api", "main").filter { it !in fields }
        if (required.isNotEmpty()) return "missing ${required.joinToString { "'$it'" }}"
        return "a field has the wrong type: ${failure.message?.lineSequence()?.firstOrNull()?.take(160)}"
    }

    private fun hasClass(plugin: File, main: String): Boolean {
        val simple = main.substringAfterLast('.')
        val folder = main.substringBeforeLast('.').replace('.', '/')
        val declaration = Regex("""\bclass\s+$simple\b""")
        return listOf("src/main/kotlin", "src/main/java").any { root ->
            plugin.resolve(root).resolve(folder).listFiles().orEmpty().any { it.isFile && declaration.containsMatchIn(it.readText()) }
        }
    }
}

/** The kit's checks for a plugin's own tests. */
object PluginKit {
    /** Fails with every problem when the plugin in [folder] has a manifest the server or the kit would refuse. */
    fun assertValid(folder: File) {
        val report = ManifestCheck.check(folder)
        if (!report.ok) throw AssertionError(report.toString())
    }
}
