package wordperch.plugin.kit

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.PluginApi
import wordperch.plugin.api.PluginManifest
import wordperch.plugin.api.SettingType
import wordperch.plugin.api.ChoiceOption
import wordperch.plugin.api.ViewLimits
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.problems
import java.io.File
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private val root = File(requireNotNull(System.getProperty("wordperch.root")) { "Run through Gradle." })

/** `tools/plugin-kit/check` accepts what the server loads and refuses, in plain words, what it wouldn't (#110). */
class ManifestCheckTest {
    private val valid = """
        {"id": "anki-export", "name": "Anki export", "version": "1.0.0", "api": 1, "apiMinor": ${PluginApi.MINOR},
         "main": "com.example.anki.AnkiPlugin", "description": "Sends your highlights to Anki on this computer.",
         "author": "A reader", "permissions": ["network:anki.example", "events:highlight.created"]}
    """.trimIndent()

    private fun problems(text: String) = ManifestCheck.check(text).problems

    private fun with(field: String, value: String): String {
        val fields = Json.parseToJsonElement(valid).jsonObject.toMutableMap()
        fields[field] = Json.parseToJsonElement(value)
        return JsonObject(fields).toString()
    }

    private fun without(field: String) = JsonObject(Json.parseToJsonElement(valid).jsonObject - field).toString()

    @Test fun aValidManifestPasses() {
        val report = ManifestCheck.check(valid)
        assertTrue(report.ok, report.toString())
        assertEquals(emptyList(), report.advice)
    }

    @Test fun eachKindOfMistakeIsNamed() {
        val cases = mapOf(
            "not json" to "not a JSON object",
            with("colour", "\"blue\"") to "unknown field 'colour'",
            without("main") to "missing 'main'",
            with("api", "\"one\"") to "wrong type",
            with("api", "2") to "built for plugin API 2",
            with("apiMinor", "${PluginApi.MINOR + 1}") to "built for plugin API 1.${PluginApi.MINOR + 1}",
            without("apiMinor") to "name the plugin API minor",
            with("id", "\"Anki_Export\"") to "id must be",
            with("version", "\"1.0\"") to "version must be semantic",
            with("main", "\"wordperch.plugin.api.Fake\"") to "main must name the plugin class",
            with("permissions", "[\"files:write\"]") to "unknown permission 'files:write'",
            with("permissions", "[\"network:http://x.example\"]") to "unknown permission",
            with("permissions", "[\"storage\", \"storage\"]") to "permissions repeat",
            with("permissions", "[\"events:book.burned\"]") to "unknown permission 'events:book.burned'",
            with("settings", "[{\"key\": \"Bad key\", \"label\": \"Key\"}]") to "setting key 'Bad key' is invalid",
        )
        for ((text, expected) in cases) {
            val found = problems(text)
            assertTrue(found.any { expected in it }, "expected '$expected' in $found for $text")
        }
    }

    @Test fun adviceDoesNotFailTheCheck() {
        val report = ManifestCheck.check(with("permissions", "[\"network:*.example.org\"]").let { JsonObject(Json.parseToJsonElement(it).jsonObject - "author").toString() })
        assertTrue(report.ok, report.toString())
        assertTrue(report.advice.any { "every subdomain" in it } && report.advice.any { "name the author" in it }, report.toString())
    }

    @Test fun aPluginFolderMustContainItsMainClass() {
        val folder = kotlin.io.path.createTempDirectory("kit").toFile()
        try {
            folder.resolve("src/main/resources/META-INF/wordperch").mkdirs()
            folder.resolve("src/main/resources/META-INF/wordperch/plugin.json").writeText(valid)
            assertTrue(ManifestCheck.check(folder).problems.any { "no such class" in it })
            folder.resolve("src/main/kotlin/com/example/anki").mkdirs()
            folder.resolve("src/main/kotlin/com/example/anki/Plugin.kt").writeText("package com.example.anki\nclass AnkiPlugin")
            assertTrue(ManifestCheck.check(folder).ok)
            assertFalse(ManifestCheck.check(folder.resolve("missing")).ok)
        } finally {
            folder.deleteRecursively()
        }
    }

    @Test fun everySamplePasses() {
        for (sample in root.resolve("plugins/samples").listFiles().orEmpty().filter { it.isDirectory }) {
            val report = ManifestCheck.check(sample)
            assertTrue(report.ok, report.toString())
        }
    }
}

/** The kit's JSON Schema says exactly what the server checks, so an agent can validate against either. */
class PluginKitSchemaTest {
    private val schema = Json.parseToJsonElement(root.resolve("tools/plugin-kit/plugin.schema.json").readText()).jsonObject
    private val properties = schema["properties"]!!.jsonObject

    private fun pattern(property: JsonObject) = property["pattern"]!!.jsonPrimitive.content.removePrefix("^").removeSuffix("$")

    @Test fun thePatternsAreTheServers() {
        assertEquals(PluginManifest.ID_PATTERN, pattern(properties["id"]!!.jsonObject))
        assertEquals(PluginManifest.VERSION_PATTERN, pattern(properties["version"]!!.jsonObject))
        assertEquals(PluginManifest.MAIN_PATTERN, pattern(properties["main"]!!.jsonObject))
        val permissions = properties["permissions"]!!.jsonObject["items"]!!.jsonObject["anyOf"]!!.jsonArray.map { it.jsonObject }
        assertEquals(PluginManifest.KNOWN, permissions.mapNotNull { it["const"]?.jsonPrimitive?.content }.toSet())
        assertEquals("network:" + PluginManifest.HOST_PATTERN, permissions.single { "pattern" in it }.let(::pattern))
        assertEquals(PluginManifest.EVENT_PERMISSIONS, permissions.single { "enum" in it }["enum"]!!.jsonArray.map { it.jsonPrimitive.content })
        val setting = properties["settings"]!!.jsonObject["items"]!!.jsonObject["properties"]!!.jsonObject
        assertEquals(PluginManifest.SETTING_KEY_PATTERN, pattern(setting["key"]!!.jsonObject))
        assertEquals(SettingType.entries.map { it.name }, setting["type"]!!.jsonObject["enum"]!!.jsonArray.map { it.jsonPrimitive.content })
    }

    @Test fun theFieldsAreTheManifests() {
        val descriptor = PluginManifest.serializer().descriptor
        val fields = (0 until descriptor.elementsCount).map(descriptor::getElementName).toSet()
        assertEquals(fields, properties.keys)
        val required = (schema["required"] as JsonArray).map { it.jsonPrimitive.content }.toSet()
        val serverRequired = (0 until descriptor.elementsCount).filterNot(descriptor::isElementOptional).map(descriptor::getElementName).toSet()
        // The kit requires apiMinor too; the server still loads plugins that predate it.
        assertEquals(serverRequired + "apiMinor", required)
        assertEquals(PluginApi.MAJOR, properties["api"]!!.jsonObject["const"]!!.jsonPrimitive.content.toInt())
    }
}

/** The view catalog's JSON Schema (#107) names exactly the API's parts, their fields and the server's limits. */
class ViewSchemaTest {
    private val defs = Json.parseToJsonElement(root.resolve("tools/plugin-kit/view.schema.json").readText()).jsonObject["\$defs"]!!.jsonObject

    @OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)
    @Test fun thePartsAndFieldsAreTheApis() {
        val parts = ViewNode.serializer().descriptor.getElementDescriptor(1).let { d -> (0 until d.elementsCount).map(d::getElementDescriptor) }
        val listed = defs["node"]!!.jsonObject["oneOf"]!!.jsonArray.map { it.jsonObject["\$ref"]!!.jsonPrimitive.content.substringAfterLast('/') }
        assertEquals(parts.map { it.serialName }.toSet(), listed.toSet())
        for (part in parts) {
            val def = defs[part.serialName]!!.jsonObject
            val names = (0 until part.elementsCount).map(part::getElementName)
            assertEquals(names.toSet() + "type", def["properties"]!!.jsonObject.keys, part.serialName)
            val required = (0 until part.elementsCount).filterNot(part::isElementOptional).map(part::getElementName).toSet() + "type"
            assertEquals(required, def["required"]!!.jsonArray.map { it.jsonPrimitive.content }.toSet(), part.serialName)
        }
    }

    @Test fun theLimitsAreTheServers() {
        fun prop(part: String, field: String) = defs[part]!!.jsonObject["properties"]!!.jsonObject[field]!!.jsonObject
        fun int(o: JsonObject, key: String) = o[key]!!.jsonPrimitive.content.toInt()
        assertEquals(ViewLimits.CHILDREN, int(prop("section", "children"), "maxItems"))
        assertEquals(ViewLimits.LABEL, int(prop("row", "label"), "maxLength"))
        assertEquals(ViewLimits.TEXT, int(prop("text", "text"), "maxLength"))
        assertEquals(listOf(2, 12), listOf(int(prop("choice", "options"), "minItems"), int(prop("choice", "options"), "maxItems")))
        // A tree the schema can't fault but the server would: the selected value must be an option.
        val choice = ViewNode.Choice("Pace", "pace", listOf(ChoiceOption("a", "A"), ChoiceOption("b", "B")), "c")
        assertEquals(1, choice.problems(setOf("pace")).size)
        assertEquals(1, ViewNode.Toggle("Summaries", "undeclared", true).problems(setOf("pace")).size)
    }
}

/**
 * The samples are what `tools/plugin-kit/new` makes today, byte for byte, so a template can't drift from the plugin
 * that proves it. Regenerate a sample after changing its template: delete it and run the kit again.
 */
class TemplatesTest {
    @get:Rule val temp = TemporaryFolder()

    private fun python() = runCatching { ProcessBuilder("python3", "--version").start().waitFor(10, TimeUnit.SECONDS) }.getOrDefault(false)

    private fun scaffold(kind: String, name: String, into: File): String {
        val process = ProcessBuilder("python3", root.resolve("tools/plugin-kit/new").path, kind, name,
            "--into", "plugins/samples", "--root", into.path, "--no-register").redirectErrorStream(true).start()
        val output = process.inputStream.bufferedReader().readText()
        assertTrue(process.waitFor(60, TimeUnit.SECONDS) && process.exitValue() == 0, output)
        return output
    }

    @Test fun eachSampleIsAFreshScaffold() {
        assumeTrue("python3 runs the kit", python())
        val scratch = temp.newFolder()
        for ((kind, name) in listOf("library" to "hello-library", "provider" to "hello-provider", "assistant" to "hello-assistant")) {
            scaffold(kind, name, scratch)
            val made = scratch.resolve("plugins/samples/$name")
            val kept = root.resolve("plugins/samples/$name")
            fun files(dir: File) = dir.walkTopDown().filter { it.isFile && "/build/" !in it.path }.map { it.relativeTo(dir).path }.sorted().toList()
            assertEquals(files(made), files(kept), name)
            for (file in files(made)) assertEquals(made.resolve(file).readText(), kept.resolve(file).readText(), "$name/$file")
        }
    }

    @Test fun theKitRefusesWhatWouldBreakTheBuild() {
        assumeTrue("python3 runs the kit", python())
        val scratch = temp.newFolder()
        scaffold("library", "my-library", scratch)
        for (args in listOf(listOf("library", "my-library"), listOf("library", "My_Library"), listOf("widget", "my-widget"),
                listOf("library", "ok-name", "--package", "wordperch.plugin.api.mine"), listOf("library", "ok-name", "--into", "../elsewhere"))) {
            val process = ProcessBuilder(listOf("python3", root.resolve("tools/plugin-kit/new").path, "--into", "plugins/samples") + args +
                listOf("--root", scratch.path, "--no-register"))
                .redirectErrorStream(true).start()
            process.inputStream.readAllBytes()
            assertTrue(process.waitFor(60, TimeUnit.SECONDS) && process.exitValue() != 0, args.toString())
        }
        assertFalse(scratch.resolve("plugins/samples/ok-name").exists())
    }

    @Test fun everyKindHasAGuideForAgents() {
        for (kind in listOf("library", "provider", "assistant")) {
            val guide = root.resolve("tools/plugin-kit/templates/$kind/AGENTS.md")
            assertTrue(guide.isFile, "$kind has an AGENTS.md")
            val text = guide.readText()
            for (section in listOf("## The contract", "## Forbidden", "## Sign and install", "## Checklist")) assertTrue(section in text, "$kind: $section")
        }
    }
}
