package wordperch.reader

import kotlin.js.ExperimentalJsExport
import kotlin.js.JsExport

/** Validates resource-local half-open UTF-16 offsets before a seek or annotation. */
fun validOffsets(text: String, start: Int, end: Int): Boolean =
    start in 0..text.length && end in start..text.length &&
        isBoundary(text, start) && isBoundary(text, end)

private fun isBoundary(text: String, at: Int): Boolean =
    at == 0 || at == text.length || !(
        text[at - 1] in '\uD800'..'\uDBFF' && text[at] in '\uDC00'..'\uDFFF'
    )

/**
 * Returns the exact source text or null for invalid coordinates.
 * The JS host must resolve the authorized edition and resource before using this.
 */
@OptIn(ExperimentalJsExport::class)
@JsExport
fun anchorQuote(text: String, start: Double, end: Double): String? {
    if (start != start.toInt().toDouble() || end != end.toInt().toDouble()) return null
    val from = start.toInt()
    val to = end.toInt()
    return if (validOffsets(text, from, to)) text.substring(from, to) else null
}
