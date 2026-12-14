package wordperch.server.assistant

import kotlinx.serialization.json.Json
import wordperch.server.intelligence.AiAnswer
import wordperch.server.intelligence.AiAnswerer
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.LocalReadingProvider
import wordperch.study.AiMessage
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiScope
import wordperch.study.AiThread

private val cards = Json { encodeDefaults = false }

/**
 * How a conversation's modes answer (#211): each runs the feature its screen already runs, for the reader the token
 * belongs to, and gives its answer as message parts. Ask carries the previous question for a follow-up. Explain asks
 * about the passage the reader selected, from its quote, and its follow-ups lean on that question. Words looks up the
 * message as a word. A TV answers Ask and Explain.
 */
internal fun Library.threadAnswers(token: String?, display: Boolean, locals: List<LocalReadingProvider>): AiAnswerer =
    { thread, question, earlier, choice, operation ->
        val book = thread.book ?: throw ReaderFailure("book_not_found")
        val text = question.text()
        when (thread.mode) {
            "ask", "explain" -> {
                val previous = earlier.lastOrNull { it.role == AiRole.READER }?.text()
                val input = AskRequest(explained(text, question), previous = previous?.take(300), choice = choice, operationId = operation)
                askParts(if (display) askForDisplay(token, book, input, locals) else askForReader(token, book, input, locals))
            }
            "words" -> {
                if (display) throw ReaderFailure("ai_thread_mode_unsupported")
                val input = wordperch.reader.WordRequest(word = text, choice = choice, operationId = operation)
                wordParts(wordForReader(token, book, input, locals, LocalDictionary.at(System.getenv("WORDPERCH_DICTIONARY"))))
            }
            else -> throw ReaderFailure("ai_thread_mode_unsupported")
        }
    }

private fun AiMessage.text(): String = parts.firstNotNullOfOrNull { (it as? AiPart.Text)?.text }.orEmpty()

/**
 * The question with the passage it is about: a selection's quote, when the reader attached one and didn't already quote
 * it, follows their words, as the reader's Explain asks it.
 */
internal fun explained(text: String, question: AiMessage): String {
    val quote = question.context.firstNotNullOfOrNull { c -> c.quote?.trim()?.takeIf(String::isNotEmpty) } ?: return text
    if (text.contains(quote.take(60))) return text
    return "${text.trimEnd(':', ' ')}: “${quote.take(400)}”"
}

/** An Ask answer as parts: its words, its OpenUI view, the moments it cites, the whole card and what to ask next. */
internal fun askParts(answer: AskAnswer): AiAnswer {
    val words = answer.empty ?: buildString {
        append(answer.title)
        answer.subtitle?.let { append("\n").append(it) }
        for (fact in answer.facts) append("\n• ").append(fact)
        answer.because?.let { append("\n\n").append(it) }
    }
    val parts = buildList {
        add(AiPart.Text(words))
        answer.openUi?.let { add(AiPart.OpenUi(it, answer.components)) }
        for (m in answer.moments) add(AiPart.Citation(m.label, m.chapter, m.quote, m.href, m.start, m.end))
        add(AiPart.Card("ask", cards.encodeToJsonElement(AskAnswer.serializer(), answer)))
        if (answer.followUps.isNotEmpty()) add(AiPart.FollowUps(answer.followUps))
    }
    return AiAnswer(parts, AiScope(answer.upTo), answer.empty ?: answer.title)
}

/** A word lookup as parts: the definition and translation in words, the places it comes up, and the whole card. */
internal fun wordParts(word: WordLookup): AiAnswer {
    val words = buildString {
        append(word.word)
        word.partOfSpeech?.takeIf(String::isNotBlank)?.let { append(" (").append(it).append(")") }
        append("\n").append(word.definition ?: word.defineReason ?: "No definition this time.")
        word.translation?.let { append("\n").append(word.translateTo ?: "Translation").append(": ").append(it) }
    }
    val parts = buildList {
        add(AiPart.Text(words))
        for (m in word.moments.take(10)) add(AiPart.Citation("Chapter ${m.chapter}", m.chapter, m.quote, m.href, m.start, m.end))
        add(AiPart.Card("word", cards.encodeToJsonElement(WordLookup.serializer(), word)))
    }
    return AiAnswer(parts, AiScope(word.upTo), word.definition ?: word.word)
}
