package wordperch.ui.catalog

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/*
 * The Playground in another language (#139). WP_LOCALE=es or WP_LOCALE=en-XA renders every scene in that language,
 * into build/catalog-<locale>. A scene still finds its buttons by their English labels: each label is looked up by
 * its key in the string catalogs and matched in the language shown.
 */

/** The language the Playground renders in, or null for English. */
internal val renderLocale: String? = System.getenv("WP_LOCALE")?.trim()?.takeIf { it.isNotEmpty() && it != "en" }

private val catalogs: Map<String, String> by lazy {
    val locale = renderLocale ?: return@lazy emptyMap()
    val folder = "values-" + locale.split('-', '_').let { if (it.size > 1) "${it[0]}-r${it[1].uppercase()}" else it[0] }
    val roots = generateSequence(File("").absoluteFile) { it.parentFile }
        .map { File(it, "ui") }.firstOrNull { File(it, "screens/src/commonMain/composeResources").isDirectory } ?: return@lazy emptyMap()
    val out = HashMap<String, String>()
    for (module in listOf("screens", "kit")) {
        val base = File(roots, "$module/src/commonMain/composeResources")
        for (english in File(base, "values").listFiles { f -> f.name.endsWith(".xml") }.orEmpty()) {
            val other = File(base, "$folder/${english.name}").takeIf { it.isFile } ?: continue
            val from = strings(english)
            val to = strings(other)
            for ((key, text) in from) to[key]?.let { out.putIfAbsent(text, it) }
        }
    }
    out
}

private fun strings(file: File): Map<String, String> {
    val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(file)
    val nodes = doc.documentElement.getElementsByTagName("string")
    return (0 until nodes.length).associate { i ->
        val node = nodes.item(i)
        node.attributes.getNamedItem("name").nodeValue to node.textContent
    }
}

/** [english] as the Playground's language shows it, when a catalog has it whole; otherwise [english] itself. */
internal fun localized(english: String): String = catalogs[english] ?: english

internal fun hasTextL(text: String, substring: Boolean = false, ignoreCase: Boolean = false) =
    androidx.compose.ui.test.hasText(localized(text), substring, ignoreCase)

internal fun hasContentDescriptionL(value: String, substring: Boolean = false, ignoreCase: Boolean = false) =
    androidx.compose.ui.test.hasContentDescription(localized(value), substring, ignoreCase)

/**
 * A scene's check. In English it stops the render, as kotlin's check does; in another language it only reports,
 * since a check may name text a catalog doesn't hold whole.
 */
internal inline fun sceneCheck(value: Boolean, message: () -> Any = { "Check failed." }) {
    if (value) return
    if (renderLocale == null) throw IllegalStateException(message().toString())
    System.err.println("[${renderLocale}] check skipped: ${message()}")
}
