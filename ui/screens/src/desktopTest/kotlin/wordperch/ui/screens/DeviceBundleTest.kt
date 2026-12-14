package wordperch.ui.screens

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.SerialKind
import kotlinx.serialization.descriptors.StructureKind
import wordperch.client.ViewNode
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The store rule behind docs/v2.0/platform/store-compliance.md (#105): the builds that go to the App Store and Google
 * Play (Android phone, tablet and TV, iPhone and iPad) never carry plugin code, a way to load code, or a contribution
 * type that could run it. Plugins run on the reader's server and reach a device only as data.
 */
class DeviceBundleTest {
    private val root = generateSequence(File("").absoluteFile) { it.parentFile }.first { File(it, "settings.gradle.kts").isFile }

    /** The Gradle projects a store build is made from: the Android app, and the iOS framework built from ui:screens. */
    private val deviceProjects: Set<String> by lazy {
        val seen = linkedSetOf<String>()
        val queue = ArrayDeque(listOf(":apps:android", ":ui:screens"))
        while (queue.isNotEmpty()) {
            val path = queue.removeFirst()
            if (!seen.add(path)) continue
            Regex("""project\("(:[^"]+)"\)""").findAll(build(path).readText()).forEach { queue += it.groupValues[1] }
        }
        seen
    }

    private fun build(path: String) = File(root, path.removePrefix(":").replace(':', '/') + "/build.gradle.kts")

    /** Source folders that end up in a store build. The browser build (wasmJs, js) and tests are not store builds. */
    private val deviceSources: List<File> by lazy {
        deviceProjects.flatMap { path ->
            File(root, path.removePrefix(":").replace(':', '/') + "/src").listFiles().orEmpty()
                .filter { it.isDirectory && !it.name.contains("test", ignoreCase = true) && !it.name.startsWith("wasmJs") && !it.name.startsWith("js") && it.name != "desktopMain" }
        } + File(root, "apps/ios").listFiles().orEmpty().filter { it.isDirectory && !it.name.contains("Test") && !it.name.contains("Checks") }
    }

    @Test fun noStoreBuildDependsOnPluginsOrTheServer() {
        assertTrue(":apps:android" in deviceProjects && ":shared:client" in deviceProjects, "found $deviceProjects")
        val reached = deviceProjects.filter { it.startsWith(":plugins:") || it.startsWith(":services:") || it == ":shared:intelligence" }
        assertEquals(emptyList(), reached, "plugin, host and server code stays off devices")
    }

    @Test fun noStoreBuildBundlesARuntimeThatRunsDownloadedCode() {
        // Wasm runtimes, JavaScript engines, web views, script hosts and compilers: anything that could run a plugin.
        val banned = listOf(
            "com.dylibso.chicory", "io.roastedroot", "io.github.kawamuray.wasmtime", "org.wasmer", "io.github.charlietap",
            "org.mozilla:rhino", "org.graalvm", "org.openjdk.nashorn", "com.eclipsesource.j2v8", "com.caoccao.javet",
            "app.cash.quickjs", "app.cash.zipline", "wang.harlon.quickjs", "androidx.javascriptengine", "androidx.webkit",
            "org.jetbrains.kotlin:kotlin-scripting", "org.jetbrains.kotlin:kotlin-compiler", "io.github.tree-sitter",
        )
        val catalog = File(root, "gradle/libs.versions.toml").readText()
        val aliases = Regex("""(?m)^([A-Za-z0-9-]+)\s*=\s*\{\s*module\s*=\s*"([^"]+)"""").findAll(catalog)
            .associate { it.groupValues[1].replace('-', '.') to it.groupValues[2] }
        val modules = deviceProjects.flatMap { path ->
            val text = build(path).readText()
            Regex("""libs\.([A-Za-z0-9.]+)""").findAll(text).mapNotNull { aliases[it.groupValues[1]] }.toList() +
                Regex(""""([a-z0-9.\-]+:[A-Za-z0-9.\-]+)(:[^"]*)?"""").findAll(text).map { it.groupValues[1] }.toList()
        }.toSet()
        assertTrue(modules.any { it.startsWith("io.ktor:") }, "the dependency scan found the client's libraries: $modules")
        assertEquals(emptyList(), modules.filter { m -> banned.any { m.startsWith(it) } })
    }

    @Test fun noStoreBuildLoadsCodeOrOpensAWebView() {
        val forbidden = listOf(
            "DexClassLoader", "PathClassLoader", "URLClassLoader", "defineClass(", "ScriptEngine", "android.webkit",
            "addJavascriptInterface", "evaluateJavascript", "JavaScriptCore", "JSContext", "WKWebView", "import WebKit",
            "dlopen", "System.load(", "System.loadLibrary(", "wordperch.plugin.api", "REQUEST_INSTALL_PACKAGES", "PackageInstaller",
        )
        val files = deviceSources.flatMap { dir -> dir.walkTopDown().filter { it.isFile && it.extension in setOf("kt", "swift", "xml", "plist") }.toList() }
        assertTrue(files.size > 100, "found ${files.size} device source files in $deviceSources")
        val found = files.flatMap { file -> val text = file.readText(); forbidden.filter { it in text }.map { "${file.relativeTo(root)}: $it" } }
        assertEquals(emptyList(), found)
    }

    /** Plugin registries, installs and developer mode are in the server's admin, which only the web reader offers. */
    @Test fun noStoreBuildOffersTheServersAdmin() {
        val platforms = deviceSources.flatMap { dir -> dir.walkTopDown().filter { it.isFile && it.extension == "kt" }.toList() }
            .filter { Regex("""override\s+val\s+canAdminister\s*(:\s*Boolean)?\s*(=|get\(\)\s*=)\s*true""").containsMatchIn(it.readText()) }
        assertEquals(emptyList(), platforms.map { it.relativeTo(root).path })
    }

    /** Links to an AI provider go to sign-in, keys or usage, never to where its plans are sold. */
    @Test fun noStoreBuildLinksToAPurchase() {
        val purchase = Regex("""https://[^"\s]*/(pricing|checkout|billing|upgrade|plans|purchase|buy|subscribe|subscription)([/?#"]|$)""", RegexOption.IGNORE_CASE)
        val found = deviceSources.flatMap { dir -> dir.walkTopDown().filter { it.isFile && it.extension in setOf("kt", "swift") }.toList() }
            .flatMap { file -> purchase.findAll(file.readText()).map { "${file.relativeTo(root)}: ${it.value}" }.toList() }
        assertEquals(emptyList(), found)
    }

    /**
     * The parts a plugin can send. Each holds only text, numbers, switches, lists and an https link opened in the
     * browser. A new part is a store decision: add it here and to the record, never a part that carries code or markup.
     */
    @Test fun everyPluginPartIsInertData() {
        val approved = setOf("section", "text", "row", "chips", "link", "button", "progress", "action", "toggle", "choice", "unsupported")
        val parts = ViewNode.serializer().descriptor.parts()
        assertEquals(approved, parts.map { it.serialName }.toSet())
        for (part in parts) assertTrue(inert(part), "${part.serialName} may carry only data")
    }

    @Test fun theCheckFindsAPartThatCarriesCode() {
        assertTrue(inert(Harmless.serializer().descriptor))
        assertFalse(inert(Scripted.serializer().descriptor), "a field named for code")
        assertFalse(inert(Nested.serializer().descriptor), "code inside a list of objects")
    }

    @Serializable private data class Harmless(val label: String, val description: String? = null, val values: List<Int> = emptyList())
    @Serializable private data class Scripted(val label: String, val onTapScript: String)
    @Serializable private data class Inner(val htmlBody: String)
    @Serializable private data class Nested(val items: List<Inner>)

    @OptIn(ExperimentalSerializationApi::class)
    private fun SerialDescriptor.parts() = getElementDescriptor(1).let { d -> (0 until d.elementsCount).map(d::getElementDescriptor) }

    private val codeWords = setOf("script", "html", "code", "source", "wasm", "javascript", "js", "template", "expression", "eval", "markup", "css")
    private fun codeLike(name: String) = name.split(Regex("(?=[A-Z])|_")).any { it.lowercase() in codeWords }

    @OptIn(ExperimentalSerializationApi::class)
    private fun inert(d: SerialDescriptor, depth: Int = 0): Boolean = when (d.kind) {
        is PrimitiveKind, SerialKind.ENUM -> true
        StructureKind.LIST -> inert(d.getElementDescriptor(0), depth + 1)
        StructureKind.CLASS, StructureKind.OBJECT -> depth < 4 && (0 until d.elementsCount).all { i ->
            !codeLike(d.getElementName(i)) && inert(d.getElementDescriptor(i), depth + 1)
        }
        // A section's children are parts of this same catalog; a legacy button's body is JSON sent back to the server.
        else -> d.serialName.removeSuffix("?") in setOf("wordperch.client.ViewNode", "kotlinx.serialization.json.JsonElement")
    }
}
