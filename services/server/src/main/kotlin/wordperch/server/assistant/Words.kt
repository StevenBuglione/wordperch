package wordperch.server.assistant

import wordperch.reader.WordRequest
import kotlinx.serialization.Serializable
import java.nio.file.Files
import java.nio.file.Path

/**
 * Define and Translate (F-10): a word the reader picked, what it means, how it reads in another
 * language, and where it comes up in what they've read so far.
 *
 * A definition comes from the server's own dictionary file when the owner has added one, otherwise
 * from the server's local model. A translation needs the local model. Only the word and the sentence
 * it sits in are given to the model. "In this book so far" reads only the reader's confirmed range.
 */
@Serializable internal data class WordMoment(val chapter: Int, val quote: String, val href: String, val start: Int, val end: Int)

@Serializable internal data class WordLookup(
    val word: String,
    val partOfSpeech: String? = null,
    val definition: String? = null,
    /** "dictionary" or "model": where the definition came from. */
    val definedBy: String? = null,
    /** Why there is no definition, in plain words. */
    val defineReason: String? = null,
    val translateTo: String? = null,
    val translation: String? = null,
    val sentenceTranslation: String? = null,
    val translateReason: String? = null,
    /** No dictionary and no AI account answers for this reader: the sheet offers to connect one (#207). */
    val needsAccount: Boolean = false,
    /** The chapter the reader is up to; null before they start. */
    val upTo: Int? = null,
    /** How many times the word comes up in what they've read. */
    val count: Int = 0,
    val firstChapter: Int? = null,
    val moments: List<WordMoment> = emptyList(),
)

@Serializable internal data class WordDraft(
    val partOfSpeech: String = "",
    val definition: String = "",
    val translation: String = "",
    val sentence: String = "",
)

internal val translationLanguages = linkedMapOf(
    "es" to "Spanish", "fr" to "French", "de" to "German", "it" to "Italian", "pt" to "Portuguese", "nl" to "Dutch",
    "sv" to "Swedish", "pl" to "Polish", "ru" to "Russian", "ja" to "Japanese", "zh" to "Chinese", "ko" to "Korean",
    "ar" to "Arabic", "hi" to "Hindi", "en" to "English",
)

private val wordShape = Regex("[\\p{L}][\\p{L}\\p{M}'’-]{0,47}")

/** The word as the reader picked it, without quotes or punctuation; null when it isn't a word. */
internal fun cleanWord(raw: String): String? {
    val w = raw.trim().trim { !it.isLetter() }
    return w.takeIf { it.length in 1..48 && wordShape.matches(it) }
}

/**
 * A dictionary file the server's owner can add (`WORDPERCH_DICTIONARY`): one entry a line,
 * `word<TAB>part of speech<TAB>definition`. Lines starting with `#` are skipped.
 */
internal class LocalDictionary(private val entries: Map<String, Pair<String, String>>) {
    fun lookUp(word: String): Pair<String, String>? {
        val w = word.lowercase().replace('’', '\'')
        return forms(w).firstNotNullOfOrNull { entries[it] }
    }

    companion object {
        private val loaded = HashMap<String, LocalDictionary?>()

        fun at(path: String?): LocalDictionary? {
            if (path.isNullOrBlank()) return null
            return synchronized(loaded) { loaded.getOrPut(path) { read(Path.of(path)) } }
        }

        fun read(path: Path): LocalDictionary? {
            if (!Files.isRegularFile(path)) return null
            val map = HashMap<String, Pair<String, String>>()
            Files.newBufferedReader(path).useLines { lines ->
                lines.forEach { line ->
                    if (line.isBlank() || line.startsWith("#")) return@forEach
                    val parts = line.split('\t', limit = 3)
                    if (parts.size == 3 && parts[0].isNotBlank() && parts[2].isNotBlank())
                        map.putIfAbsent(parts[0].trim().lowercase(), parts[1].trim() to parts[2].trim().take(400))
                }
            }
            return LocalDictionary(map)
        }

        /** The word and the plainer forms it may be listed under: "lanterns" → "lantern", "glowed" → "glow". */
        fun forms(w: String): List<String> = buildList {
            add(w)
            if (w.endsWith("'s")) add(w.dropLast(2))
            if (w.endsWith("ies") && w.length > 4) add(w.dropLast(3) + "y")
            if (w.endsWith("es") && w.length > 3) add(w.dropLast(2))
            if (w.endsWith("s") && w.length > 3) add(w.dropLast(1))
            if (w.endsWith("ied") && w.length > 4) add(w.dropLast(3) + "y")
            if (w.endsWith("ed") && w.length > 3) { add(w.dropLast(2)); add(w.dropLast(1)) }
            if (w.endsWith("ing") && w.length > 5) { add(w.dropLast(3)); add(w.dropLast(3) + "e") }
            if (w.endsWith("ly") && w.length > 4) add(w.dropLast(2))
        }.distinct()
    }
}

/** Where [word] comes up in [scope]: how often, the chapter it first appears in, and up to five moments, one a chapter. */
internal fun wordInBook(scope: AskScope, word: String): Triple<Int, Int?, List<WordMoment>> {
    val pattern = Regex("(?<![\\p{L}\\p{N}])${Regex.escape(word)}(?![\\p{L}\\p{N}])", RegexOption.IGNORE_CASE)
    var count = 0
    val hits = ArrayList<WordMoment>()
    for (p in scope.passages) {
        val found = pattern.findAll(p.text).toList()
        if (found.isEmpty()) continue
        count += found.size
        if (hits.none { it.chapter == p.chapter }) {
            val at = found.first().range.first
            val start = p.text.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'), (at - 1).coerceAtLeast(0)).let { if (it < 0 || it >= at) 0 else it + 1 }
            val stop = p.text.indexOfAny(charArrayOf('.', '!', '?', '\n'), at).let { if (it < 0) p.text.length else it + 1 }
            var from = start
            while (from < stop && p.text[from].isWhitespace()) from++
            val line = p.text.substring(from, stop).trim()
            val shown = if (line.length <= 160) line else line.take(157).trimEnd() + "…"
            hits.add(WordMoment(p.chapter, shown, p.href, p.start + from, p.start + from + line.length.coerceAtMost(stop - from)))
        }
    }
    // The first time it comes up, then spread across the chapters it appears in.
    val moments = if (hits.size <= 5) hits else {
        val step = (hits.size - 1) / 4.0
        (0 until 5).map { hits[(it * step).toInt()] }.distinct()
    }
    return Triple(count, hits.firstOrNull()?.chapter, moments)
}

private fun tidy(s: String, max: Int): String? =
    s.replace(Regex("\\s+"), " ").trim().trim('"').takeIf { it.isNotEmpty() && it.none(Char::isISOControl) }?.let {
        if (it.length <= max) it else it.take(max - 1).trimEnd() + "…"
    }

private const val missingContext = "This word isn’t in the synced passage yet. Reopen it after your reading position syncs."

/** Only server text inside confirmed reading progress can become model input. */
private fun confirmedSentence(scope: AskScope, input: WordRequest, word: String): String? {
    if (scope.upTo == null) return null
    val at = input.location
    if (at == null) {
        // Older readers sent the sentence. Match it exactly, never forward the supplied text.
        val hint = input.sentence?.trim()?.ifEmpty { null } ?: return word
        if (hint.length > 400) return null
        val index = Regex("(?<![\\p{L}\\p{N}])" + Regex.escape(word) + "(?![\\p{L}\\p{N}])").find(hint)?.range?.first ?: return null
        for (p in scope.passages) {
            val pos = p.text.indexOf(hint)
            if (pos < 0) continue
            val (token, sentence) = wordperch.reader.wordAt(p.text, pos + index) ?: continue
            val resolved = p.text.substring(sentence).trim()
            if (p.text.substring(token) == word && resolved == hint) return resolved
        }
        return null
    }
    if (at.edition != scope.edition || at.start < 0 || at.end <= at.start) return null
    val p = scope.passages.singleOrNull { it.href == at.href && it.start <= at.start && at.end <= it.end } ?: return null
    val from = at.start - p.start
    val to = at.end - p.start
    if (!wordperch.reader.validOffsets(p.text, from, to)) return null
    val (token, sentence) = wordperch.reader.wordAt(p.text, from) ?: return null
    if (token != from until to || p.text.substring(token) != word) return null
    val text = p.text.substring(sentence).trim().replace(Regex("\\s+"), " ")
    return if (text.length <= 400) text else word
}

/** The whole lookup. [model] is the server's local model, when it has one. */
internal suspend fun lookUpWord(
    scope: AskScope,
    input: WordRequest,
    dictionary: LocalDictionary?,
    model: (suspend (word: String, sentence: String, language: String?) -> WordDraft)?,
): WordLookup {
    val word = cleanWord(input.word) ?: throw wordperch.server.library.ReaderFailure("invalid_word")

    val language = input.translateTo?.let { translationLanguages[it] ?: throw wordperch.server.library.ReaderFailure("invalid_word") }
    val (count, first, moments) = if (scope.upTo == null) Triple(0, null, emptyList()) else wordInBook(scope, word)
    val sentence = if (count == 0 || model == null) null else confirmedSentence(scope, input, word)
    var out = WordLookup(word, upTo = scope.upTo, count = count, firstChapter = first, moments = moments, translateTo = input.translateTo)

    val listed = dictionary?.lookUp(word)
    if (input.define) out = if (listed != null) out.copy(partOfSpeech = listed.first.ifBlank { null }, definition = listed.second, definedBy = "dictionary")
    else if (model == null) out.copy(defineReason = "Defining words needs an AI account. Connect one and choose it for Word.", needsAccount = true)
    else if (sentence == null) out.copy(defineReason = missingContext)
    else try {
        val d = model(word, sentence, null)
        val definition = tidy(d.definition, 240)
        if (definition == null) out.copy(defineReason = "Your server's AI couldn't define this word.")
        else out.copy(partOfSpeech = tidy(d.partOfSpeech, 20)?.lowercase(), definition = definition, definedBy = "model")
    } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: wordperch.server.library.ReaderFailure) {
        if (e.reason in setOf("intelligence_conflict", "provider_grant_required", "sign_in_required", "invalid_question", "ai_task_stopped")) throw e
        out.copy(defineReason = if (e.reason == "local_provider_busy") "Your server's AI is busy. Try again in a moment."
            else "Your server's AI isn't answering right now, so it can't define words.")
    }

    if (language != null) out = if (model == null) out.copy(translateReason = "Translating needs an AI account. Connect one and choose it for Word.", needsAccount = true)
    else if (sentence == null) out.copy(translateReason = missingContext)
    else try {
        val t = model(word, sentence, language)
        val translation = tidy(t.translation, 80)
        if (translation == null) out.copy(translateReason = "Your server's AI couldn't translate this word.")
        else out.copy(translation = translation, sentenceTranslation = tidy(t.sentence, 480)?.takeIf { sentence != word })
    } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: wordperch.server.library.ReaderFailure) {
        if (e.reason in setOf("intelligence_conflict", "provider_grant_required", "sign_in_required", "invalid_question", "ai_task_stopped")) throw e
        out.copy(translateReason = if (e.reason == "local_provider_busy") "Your server's AI is busy. Try again in a moment."
            else "Your server's AI isn't answering right now, so it can't translate.")
    }
    return out
}
