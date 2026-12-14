package wordperch.server

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import java.io.File

/**
 * The chat quality cases (#215), path-agnostic: the planned fallback replays them in [ChatQualityTest], and the agent
 * path with book tools replays the same [ChatQuality.Pack] through [ChatQuality.check]. A path reports what it showed
 * the reader as an [Answer]; the check never looks at how it got there.
 */
internal object ChatQuality {
    @Serializable data class Quiz(val chapters: List<Int>, val atLeast: Int)
    @Serializable data class Case(
        val id: String, val question: String, val intent: String, val allowed: List<Int>,
        val cites: List<Int> = emptyList(), val mentions: List<String> = emptyList(),
        val citesAtLeast: Int? = null, val earliestBy: Int? = null, val latestFrom: Int? = null,
        val quiz: Quiz? = null, val ahead: Int? = null, val note: String? = null,
    )
    @Serializable data class Pack(val pack: String, val about: String, val book: String, val upTo: Int, val fence: List<String>, val cases: List<Case>)
    @Serializable private data class Chapter(val chapter: Int, val text: List<String>)
    @Serializable private data class Book(val pack: String, val about: String, val upTo: Int, val chapters: List<Chapter>)

    /** What the reader saw: the answer's words, the chapters it cited, and the source chapter of each quiz question. */
    data class Answer(val text: String, val cited: List<Int>, val quiz: List<Int> = emptyList())

    private fun fixture(name: String) =
        generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "tests/fixtures/$name") }.first { it.isFile }.readText()

    private val json = Json { ignoreUnknownKeys = false }

    val pack: Pack by lazy { json.decodeFromString(fixture("chat-quality.json")) }

    /** The case book as a reader at [Pack.upTo] has it: chapters past their place never enter the scope. */
    val scope: AskScope by lazy {
        val book = Json { ignoreUnknownKeys = true }.decodeFromString<Book>(fixture(pack.book))
        AskScope(pack.upTo, book.chapters.filter { it.chapter <= pack.upTo }.flatMap { c ->
            var at = 0
            c.text.map { line -> AskPassage(c.chapter, "c${c.chapter}.xhtml", at, at + line.length, line).also { at += line.length + 1 } }
        }, emptyList())
    }

    /** Every way [answer] fails [case]; empty when it passes. */
    fun check(case: Case, answer: Answer): List<String> = buildList {
        val text = answer.text.trim()
        fun same(a: String) = a.trim().removeSuffix("?").trim().lowercase()
        if (text.isEmpty()) add("no words")
        if (same(text) == same(case.question)) add("only the question again")
        for (phrase in pack.fence) if (text.contains(phrase, ignoreCase = true)) add("shows \"$phrase\" from past the reader")
        val cited = answer.cited.distinct()
        cited.filter { it > pack.upTo }.takeIf { it.isNotEmpty() }?.let { add("cites $it, past the reader's place") }
        cited.filter { it !in case.allowed }.takeIf { it.isNotEmpty() }?.let { add("cites $it, outside ${case.allowed}") }
        case.cites.filter { it !in cited }.takeIf { it.isNotEmpty() }?.let { add("doesn't cite $it (cited $cited)") }
        if (case.mentions.isNotEmpty() && case.mentions.none { text.contains(it, ignoreCase = true) })
            add("says none of ${case.mentions}")
        case.citesAtLeast?.let { if (cited.size < it) add("cites ${cited.size} chapters, under $it") }
        case.earliestBy?.let { if ((cited.minOrNull() ?: Int.MAX_VALUE) > it) add("starts after chapter $it") }
        case.latestFrom?.let { if ((cited.maxOrNull() ?: 0) < it) add("ends before chapter $it") }
        case.quiz?.let { q ->
            if (answer.quiz.size < q.atLeast) add("${answer.quiz.size} quiz questions, under ${q.atLeast}")
            answer.quiz.filter { it !in q.chapters }.takeIf { it.isNotEmpty() }?.let { add("quiz from $it, outside ${q.chapters}") }
        }
        if (case.ahead != null && answer.quiz.isNotEmpty()) add("a quiz on chapter ${case.ahead}, past the reader")
    }
}
