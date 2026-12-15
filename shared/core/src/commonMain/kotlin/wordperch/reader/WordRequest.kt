package wordperch.reader

import kotlinx.serialization.Serializable

/** Half-open UTF-16 offsets in the original resource, independent of pagination. */
@Serializable data class WordLocation(val edition: String, val href: String, val start: Int, val end: Int)

@Serializable data class WordRequest(
    val word: String,
    /** Legacy clients included a sentence. It is only a hint to match against confirmed text. */
    val sentence: String? = null,
    val translateTo: String? = null,
    val define: Boolean = true,
    val choice: String? = null,
    val location: WordLocation? = null,
    val operationId: String? = null,
    /** The model picked in the chat for this lookup (#241), on an account that lets the reader pick one. */
    val model: String? = null,
)

/** The word under [at] in [text], with the sentence around it; null when [at] isn't on a word. */
fun wordAt(text: String, at: Int): Pair<IntRange, IntRange>? {
    if (text.isEmpty()) return null
    val i = at.coerceIn(0, text.length - 1)
    fun inWord(ch: Char) = ch.isLetterOrDigit() || ch == '\'' || ch == '’' || ch == '-'
    if (!text[i].isLetter()) return null
    var a = i; var b = i
    while (a > 0 && inWord(text[a - 1])) a--
    while (b < text.length - 1 && inWord(text[b + 1])) b++
    // Quotes and dashes around a word aren't part of it.
    while (a < b && !text[a].isLetter()) a++
    while (b > a && !text[b].isLetter()) b--
    val s = text.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'), (a - 1).coerceAtLeast(0)).let { if (it < 0 || it >= a) 0 else it + 1 }
    val e = text.indexOfAny(charArrayOf('.', '!', '?', '\n'), b).let { if (it < 0) text.length - 1 else it }
    return (a..b) to (s..e)
}
