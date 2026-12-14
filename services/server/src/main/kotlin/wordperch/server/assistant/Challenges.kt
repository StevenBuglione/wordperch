package wordperch.server.assistant

import kotlin.random.Random
import wordperch.study.*

/** Generate unambiguous checks from the text. Interpretation is self-assessed against a cited explanation. */
internal fun challenges(sources: List<StudySource>, lines: List<StudyLine>, count: Int, record: StudyRecord, rotation: Int): List<Challenge> {
    val seed = sources.first().quote.hashCode() + rotation
    val rng = Random(seed)
    val pool = mutableListOf<Challenge>()
    val chapters = sources.map { it.chapter }.distinct()
    val names = sources.flatMap { it.names }.distinct()
    fun add(kind: String, prompt: String, choices: List<String>, right: String, i: Int, why: String) {
        val options = choices.distinct().shuffled(rng)
        if (options.size >= 2 && right in options) pool += Challenge(kind, prompt, options, listOf(options.indexOf(right)), i, why)
    }
    for (line in lines) {
        val source = sources[line.source]
        val question = line.prompt.trim()
        if (question.length !in 8..190 || !question.endsWith("?") || !supportedStudyText(question, source.quote)) continue
        val quote = source.quote
        val support = line.answer.trim().trim('“', '”', '"', '.', ' ')
        if (support.length < 2 || !quote.contains(support, ignoreCase = true)) continue
        val why = question.startsWith("why ", ignoreCase = true)
        if (question.contains(support, ignoreCase = true)) continue
        val kind = when {
            !why -> "Recall"
            line.component == "Motivation" -> "Motivation"
            else -> "Cause"
        }
        // The answer a reader grades against must be visible verbatim in the cited excerpt.
        val answer = quote.substring(quote.indexOf(support, ignoreCase = true)).take(support.length)
        pool += Challenge(kind, question, listOf(answer), listOf(0), line.source, source.quote, true)
    }
    val fillers = setOf("before", "after", "until", "while", "because", "again", "upon", "very", "behind", "even",
        "into", "that", "only", "more", "through", "them", "then", "from", "with", "first", "there", "this", "when", "what", "would")
    val words = sources.map { s ->
        val terms = askTerms(s.quote).toSet()
        Regex("[\\p{L}’'-]{4,}").findAll(s.quote).map { it.value }.filter { it.lowercase() in terms && it.lowercase() !in fillers }
            .distinctBy { it.lowercase() }.toList()
    }
    val frequency = words.flatten().groupingBy { it.lowercase() }.eachCount()
    val indices = sources.indices.shuffled(rng)
    for (i in indices) {
        val s = sources[i]
        val quote = s.quote
        if (quote.length < 15) continue
        val key = words[i].shuffled(rng).maxByOrNull { word ->
            (if (word in s.names) 6 else 0) + (frequency[word.lowercase()] ?: 0).coerceAtMost(4)
        }
        if (key != null) {
            val gap = Regex("""(?i)(?<![\p{L}’'-])${Regex.escape(key)}(?![\p{L}’'-])""").replace(quote, "_____")
            val distractors = words.flatten().filterNot { quote.contains(it, true) }.distinctBy { it.lowercase() }.shuffled(rng).take(3)
            // A word bank is answered with taps. The typed gap remains only when the passage offers too few other words.
            if (distractors.size >= 2) add("Choice", "Which word belongs here?\n“$gap”", distractors + key, key, i, quote)
            else pool += Challenge("Cloze", "Complete the passage\n“$gap”", listOf(key), listOf(0), i, quote)
        }
        if (chapters.size > 1) {
            val test = if (rng.nextBoolean()) s.chapter else chapters.filter { it != s.chapter }.random(rng)
            pool += Challenge("TrueFalse", "Is this excerpt from Chapter $test?\n“$quote”", listOf("Yes", "No"),
                listOf(if (test == s.chapter) 0 else 1), i, "This passage comes from Chapter ${s.chapter}.")
        }
        val speaker = s.names.firstOrNull { name ->
            Regex("""[“"][^”"]+[”"]\s*,?\s*(?:${Regex.escape(name)} (?:said|asked)|(?:said|asked) ${Regex.escape(name)})\b""").containsMatchIn(quote)
        }
        if (speaker != null) add("Attribution", "Who says this?\n“" + quote.substringAfter('“',quote.substringAfter('"')).substringBefore('”').substringBefore('"') + "”",
            names.filter { it != speaker }.shuffled(rng).take(3) + speaker, speaker, i, quote)
    }
    val unique = sources.indices.distinctBy { sources[it].quote.take(100) }
    fun order(kind: String, refs: List<Int>) {
        if (refs.size < 2) return
        val shuffled = refs.shuffled(rng).let { if (it == refs) it.reversed() else it }
        val task = if (kind == "Match") "Match each line to its chapter, in this order\n" +
            refs.joinToString("   ·   ") { "Ch. ${sources[it].chapter}" } else "Choose the passages in reading order."
        pool += Challenge(kind, task, shuffled.map { sources[it].quote.take(100) }, refs.map { shuffled.indexOf(it) },
            refs.first(), refs.joinToString("  →  ") { "Ch. ${sources[it].chapter}  " + sources[it].quote.take(38) })
    }
    order("Sequence", unique.shuffled(rng).take(3).sorted())
    order("Match", unique.distinctBy { sources[it].chapter }.take(3))
    // Give a previously missed skill priority, then alternate tasks and passages.
    val ranked = pool.distinctBy { it.prompt }.toMutableList()
    val out = mutableListOf<Challenge>()
    while (out.size < count && ranked.isNotEmpty()) {
        val pick = ranked.maxBy { candidate ->
            val first = out.none { it.kind == candidate.kind }
            (if (candidate.ai) 12 else 0) + (if (candidate.kind in record.weak && first) 18 else 0) +
                (if (first) 11 else 0) + (if (out.none { it.source == candidate.source }) 7 else 0) -
                (if (candidate.source == out.lastOrNull()?.source) 7 else 0) +
                (if (record.attempts > 3 && record.correct * 4 >= record.attempts * 3 && candidate.kind in setOf("Sequence","Match","Recall")) 6 else 0)
        }
        out += pick
        ranked.removeAll { it === pick || it.source == pick.source && it.kind in setOf("Choice", "Cloze") && pick.kind in setOf("Choice", "Cloze") }
    }
    return out
}
