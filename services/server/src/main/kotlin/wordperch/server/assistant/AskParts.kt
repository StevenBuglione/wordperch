package wordperch.server.assistant

import kotlinx.serialization.Serializable

/*
 * Ask's built views (F-16): parts of an answer drawn from a closed catalog, built from the book up to the reader's
 * place and from their own notes. Nothing here is written by a model, so nothing can run past where they are.
 * Kinds: "table" (sortable), "glossary" (tabs), "chart" (bars), "chapters" (a chapter slider), "notes", "quiz".
 */

@Serializable internal data class AskPart(
    val id: String,
    val kind: String,
    val title: String,
    val caption: String? = null,
    val columns: List<String> = emptyList(),
    val rows: List<List<String>> = emptyList(),
    val tabs: List<AskTab> = emptyList(),
    val bars: List<AskBar> = emptyList(),
    val notes: List<AskNote> = emptyList(),
    val quiz: List<AskQuizItem> = emptyList(),
)
@Serializable internal data class AskTab(val name: String, val entries: List<AskEntry>)
@Serializable internal data class AskEntry(val term: String, val detail: String, val chapter: Int? = null)
@Serializable internal data class AskBar(val label: String, val value: Int)
@Serializable internal data class AskQuizItem(val question: String, val choices: List<String>, val answer: Int, val explain: String)

private fun times(n: Int) = if (n == 1) "once" else "$n times"

/** The parts a question asks for, if any; each says how far it reads. */
internal fun builtParts(question: String, scope: AskScope): List<AskPart> {
    val upTo = scope.upTo ?: return emptyList()
    val q = question.lowercase()
    fun has(vararg words: String) = words.any { q.contains(it) }
    // Refinements a part's Refine sends: one chapter, the top few, or one kind of name.
    val only = Regex("""\b(?:in|from|for|only|just) chapter (\d+)""").find(q)?.groupValues?.get(1)?.toIntOrNull()?.takeIf { it in 1..upTo }
    val top = Regex("""\btop (\d+)\b""").find(q)?.groupValues?.get(1)?.toIntOrNull()?.coerceIn(1, 40)
    val onlyKind = when { has("only people", "just people") -> "person"; has("only places", "just places") -> "place"; else -> null }
    val so = listOfNotNull(if (only != null) "Chapter $only only" else "Up to Chapter $upTo", top?.let { "top $it" }).joinToString(", ")
    val stats by lazy {
        val all = nameStats(scope)
        if (only == null) all else all.mapNotNull { s -> s.perChapter[only]?.takeIf { it > 0 }?.let { n -> NameStat(s.name, s.kind, n, s.firstChapter, s.perChapter) } }
            .sortedByDescending { it.total }
    }
    val people by lazy { stats.filter { it.kind == "person" } }
    val places by lazy { stats.filter { it.kind == "place" } }
    val parts = ArrayList<AskPart>()
    // A part narrowed to one chapter still comes back when that chapter names no one yet, and says so.
    // Only what's been read counts, so the chapter being read may name no one yet.
    fun caption(found: Boolean) = when {
        only == null || found -> so
        only == upTo -> "No one is named yet in the part of Chapter $only you've read."
        else -> "No one is named in Chapter $only."
    }

    if (has("character", "who's who", "whos who", "cast", "people", "table") && (people.isNotEmpty() || only != null)) {
        parts += AskPart("people", "table", "People so far", caption(people.isNotEmpty()), listOf("Name", "First seen", "Mentions"),
            people.take(top ?: 30).map { listOf(it.name, "Chapter ${it.firstChapter}", it.total.toString()) })
    }
    if (has("places", "locations", "settings", "where does it take place") && !has("glossary") && (places.isNotEmpty() || only != null)) {
        parts += AskPart("places", "table", "Places so far", caption(places.isNotEmpty()), listOf("Place", "First seen", "Mentions"),
            places.take(top ?: 30).map { listOf(it.name, "Chapter ${it.firstChapter}", it.total.toString()) })
    }
    if (has("glossary", "terms", "names", "who and where") && (stats.isNotEmpty() || only != null)) {
        fun entries(list: List<NameStat>) = list.take(top ?: 40).map { AskEntry(it.name, "First in Chapter ${it.firstChapter}. Mentioned ${times(it.total)}.", it.firstChapter) }
        parts += AskPart("glossary", "glossary", "Glossary", caption(stats.isNotEmpty()), tabs = listOfNotNull(
            AskTab("People", entries(people)).takeIf { people.isNotEmpty() && onlyKind != "place" },
            AskTab("Places", entries(places)).takeIf { places.isNotEmpty() && onlyKind != "person" },
        ))
    }
    if (has("chart", "graph", "how often", "how many times", "mentions", "most")) {
        val named = askSubjects(question).firstNotNullOfOrNull { s -> stats.firstOrNull { it.name.equals(s, true) || it.name.split(' ').any { w -> w.equals(s, true) } } }
        if (named != null) parts += AskPart("chart-${named.name}", "chart", "${named.name}, chapter by chapter", so,
            bars = (1..upTo).map { AskBar("Ch $it", named.perChapter[it] ?: 0) })
        else if (stats.isNotEmpty() || only != null) parts += AskPart("chart", "chart", "Most mentioned so far", caption(stats.isNotEmpty()), bars = stats.take(top ?: 8).map { AskBar(it.name, it.total) })
    }
    if (has("chapter by chapter", "timeline", "slider", "each chapter", "recap")) {
        val chapters = (1..upTo).map { ch ->
            val met = stats.filter { it.firstChapter == ch }.map { it.name }
            val busiest = stats.filter { (it.perChapter[ch] ?: 0) > 0 }.sortedByDescending { it.perChapter[ch] }.take(3).map { it.name }
            AskEntry("Chapter $ch", listOfNotNull(
                met.takeIf { it.isNotEmpty() }?.let { "You first met ${it.joinToString(", ")} here." },
                busiest.filterNot { it in met }.takeIf { it.isNotEmpty() }?.let {
                    "${it.joinToString(", ")} ${if (it.size == 1) "appears" else "appear"} again."
                },
            ).joinToString(" ").ifEmpty { "No names found on the pages you’ve read here." }, ch)
        }
        parts += AskPart("chapters", "chapters", "Chapter by chapter", so, tabs = listOf(AskTab("Chapters", chapters)))
    }
    if (has("my notes", "my highlights", "highlights", "notes")) {
        val notes = scope.notes.sortedWith(compareBy({ it.chapter ?: 0 }, { it.start })).take(20).map { AskNote(it.chapter, it.body, it.quote) }
        parts += AskPart("notes", "notes", "Your notes", if (notes.isEmpty()) "You haven't written any notes in this book yet." else so, notes = notes)
    }
    val plan = if (has("quiz", "test me", "test my")) planReading(scope, question) else null
    // "Quiz me on chapter 5" (#215): questions from those chapters' own words. A chapter past the reader gets no quiz.
    val planned = plan?.takeIf { it.ahead == null }?.let { planQuiz(scope, it) }
    if (planned != null) {
        val where = if (planned.chapters.size == 1) "Chapter ${planned.chapters[0]}" else "Chapters ${planned.chapters.first()}–${planned.chapters.last()}"
        parts += AskPart("quiz", "quiz", "A quiz on $where", "From the book's own words, as far as you've read", quiz = planned.questions)
    } else if (plan != null && plan.ahead == null) {
        // Questions whose answers are counts and first chapters, checked against the text so far.
        val pool = stats.filter { it.total >= 3 }.take(12)
        val items = pool.take(4).mapIndexedNotNull { i, s ->
            val right = "Chapter ${s.firstChapter}"
            val others = (1..upTo).map { "Chapter $it" }.filter { it != right }.shuffled(kotlin.random.Random(s.name.hashCode())).take(2)
            if (others.isEmpty()) return@mapIndexedNotNull null
            val choices = (others + right).shuffled(kotlin.random.Random(i + upTo))
            AskQuizItem("Where does ${s.name} first appear?", choices, choices.indexOf(right), "${s.name} first appears in $right.")
        }
        if (items.isNotEmpty()) parts += AskPart("quiz", "quiz", "A quick quiz", so, quiz = items)
    }
    return parts
}
