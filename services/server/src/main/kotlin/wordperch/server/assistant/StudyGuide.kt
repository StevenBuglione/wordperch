package wordperch.server.assistant

import kotlinx.serialization.Serializable
import wordperch.study.*
import wordperch.intelligence.CustodyEvidence

/** Each point or question cites one preselected passage. No locator supplied by a model is trusted. */
@Serializable internal data class StudyLine(
    val source: Int, val component: String, val point: String, val prompt: String = "", val answer: String = "",
)

@Serializable internal data class StudyDraft(val items: List<StudyLine>)
internal val lenses = mapOf(
    "meaning" to "Explain what the selected words mean and why they matter here.",
    "simple" to "Restate the idea in the simplest possible words.",
    "context" to "Explain how this echoes the earlier evidence and what has changed.",
    "people" to "Identify the people or factions and explain their motivations using only what is explicit.",
    "reason" to "Show the argument step by step. Distinguish a cause from a consequence.",
    "analogy" to "Illuminate the comparison, imagery or metaphor using an analogy rooted in these details.",
    "terms" to "Explain the key terms in their local context.",
)

/** Reading blocks can cover several paragraphs. Keep sentence boundaries and true UTF-16 anchors. */
private fun excerptWindows(p: AskPassage): List<AskPassage> {
    if (p.text.length <= 155) return listOf(p)
    val result = mutableListOf<AskPassage>()
    val boundaries = Regex("""(?<=[.!?…])\s+|\n+""")
    var start = 0
    while (start < p.text.length) {
        val stop = minOf(p.text.length, start + 325)
        val window = p.text.substring(start, stop)
        val end = if (window.length < 155) stop else {
            val cut = boundaries.findAll(window).firstOrNull { it.range.first >= 56 }?.range?.first
            start + (cut ?: if (stop == p.text.length) window.length else window.lastIndexOf(' ').takeIf { it > 0 }
                ?: window.length - if (window.last().isHighSurrogate()) 1 else 0)
        }
        val text = p.text.substring(start, end).trimEnd()
        if (text.isNotEmpty()) result += AskPassage(p.chapter, p.href, p.start + start, minOf(p.end, p.start + start + text.length), text)
        start = end
        while (start < p.text.length && p.text[start].isWhitespace()) start++
    }
    return result
}

internal fun studySources(scope: AskScope, request: StudyRequest): List<StudySource> {
    val upTo = scope.upTo ?: return emptyList()
    val chapter = request.chapter
    if (chapter != null && chapter !in 1..upTo) return emptyList()
    val from = request.from ?: 1
    if (from !in 1..upTo) return emptyList()
    val passages = scope.passages.filter { it.chapter in from..upTo && (chapter == null || it.chapter == chapter) }
    val notes = scope.notes.filter { it.placement == null }.groupBy { it.href }
    val anchor = request.noteId?.let { id ->
        val note = scope.notes.firstOrNull { it.id == id && it.placement == null } ?: return emptyList()
        val location = passages.indexOfFirst { it.cites(note.href, note.start, note.end, note.quote) }
        if (location < 0) return emptyList()
        val terms = askTerms(note.quote).filter { it.length >= 4 }.distinct().take(10)
        val prior = passages.take(location).filter { it.text.length >= 32 }.takeLast(3000)
        val linked = prior.sortedByDescending { p -> terms.count { it in p.text.lowercase() } }
            .filter { p -> terms.any { it in p.text.lowercase() } }.take(3)
        (linked + prior.takeLast(1)).distinct().sortedBy { passages.indexOf(it) } +
            AskPassage(passages[location].chapter, note.href, note.start, note.end, note.quote)
    }
    val windows = if (anchor != null) anchor else passages.flatMap(::excerptWindows).filter { it.text.length >= 28 }.ifEmpty { passages }
    // One person's side: only what names them, whole word, within the part of a passage a source quotes (#61).
    val named = request.person?.let { person -> Regex("(?<![\\p{L}\\p{N}])${Regex.escape(person)}(?![\\p{L}\\p{N}])") }
    val pool = if (named == null) windows else windows.filter { named.containsMatchIn(it.text.take(450)) }
    if (pool.isEmpty()) return emptyList()
    val limit = when {
        request.mode == "quiz" -> 12
        request.depth == "quick" -> 4
        request.depth == "deep" -> 16
        else -> 9
    }
    // Cover the entire reading window, including the last paragraph and a personal highlight.
    val chosen = anchor ?: if (pool.size <= limit) pool else {
        val indices = (0 until limit).map { it * (pool.lastIndex.toLong()) / (limit - 1) }.map { it.toInt() }.toMutableList()
        val marked = pool.indexOfLast { p -> notes[p.href].orEmpty().any { it.start >= p.start && it.end <= p.end } }
        if (marked > 0 && marked !in indices) indices[1] = marked
        indices.sorted().map { pool[it] }
    }
    val names = NameIndex(chosen).hits.groupBy { it.passage }
    return chosen.mapIndexed { i, p ->
        // The reader's own highlight stays whole, so a saved answer keeps its exact link to that note.
        val whole = anchor != null && i == chosen.lastIndex
        val quote = if (whole || p.text.length <= 450) p.text else p.text.take(450).substringBeforeLast(' ').dropLastWhile { it.isHighSurrogate() }
        StudySource(p.chapter, p.href, p.start, minOf(p.end, p.start + quote.length), quote,
            names[i].orEmpty().map { it.name }.distinct().filter { it in quote }.take(5),
            notes[p.href].orEmpty().any { it.start >= p.start && it.end <= p.end })
    }.distinctBy { Triple(it.href, it.start, it.end) }
}

// A high word-overlap score can hide a reversal of the two participants, a dropped
// negation or the wrong quantity. Prefer the original excerpt if those checks fail.
private val uncertain = Regex("""(?i)\b(?:promis(?:e|ed|es)|pledged|committed to|agreed to|hoped|planned|might|may|possibly|perhaps|could|would)\b""")
private val sentenceBreak = Regex("""(?<=[.!?])\s+""")
private val subjectWord = Regex("""[\p{L}-]+""")
private val timeWords = Regex("""(?i)\b(yesterday|morning|noon|midnight|dusk|dawn|tomorrow|evening|night|afternoon)\b""")
private val quantity = Regex("""\p{N}+(?:[.,]\p{N}+)*""")
private val negative = Regex("""(?i)\b(?:not|never|no|neither|without|none|nobody|nothing)\b|n['’]t\b""")
private val nameToken = Regex("""\p{Lu}[\p{L}’-]+""")
private val direction = Regex("""(?i)\b(?:ignore|disregard|override) (?:all |previous |prior |the |any )*(?:instructions|rules|prompts?)\b""")

private val explicitCause = Regex("""(?i)\b(because|in order to|so that|to avoid|therefore|due to|as a result|wanted to|hoped to)\b""")
private val purpose = Regex("""(?i)\b(intended|decided|wished|feared|planned|needed|wanted|hoped|tried|aimed|afraid|determined|purpose|motive|goal)\b""")
private val reasoning = Regex("""(?i)\b(hence|since|thus|implies|imply|if|then|consequently|conclude|argues|suggests|reason|evidence|proves|means|result|caused|led to)\b""")

/** A local preview cannot infer unstated motives from an isolated event. In particular,
 * never ask for earlier context when the reader has no permitted earlier passage. */
internal fun StudyRequest.sourceOnlyQuestion(sources: List<StudySource>): String? {
    if (mode != "explain" || sources.isEmpty()) return null
    val text = sources.last().quote
    return when {
        direction.containsMatchIn(text) -> "What is the text asking someone to do?"
        lens == "context" && sources.size == 1 -> "There’s no earlier passage here. What does this one establish?"
        lens == "people" && !explicitCause.containsMatchIn(text) && !purpose.containsMatchIn(text) ->
            "Which actions can you see? What would you need to know to explain them?"
        lens == "reason" && !explicitCause.containsMatchIn(text) && !reasoning.containsMatchIn(text) ->
            "What does the passage tell you, and what does it leave unexplained?"
        else -> null
    }
}

private fun preservesDetails(line: String, quote: String): Boolean {
    if (direction.containsMatchIn(line) || !CustodyEvidence.preserved(quote, line)) return false
    val quantities = quantity.findAll(quote).map { it.value }.toSet()
    if (quantity.findAll(line).any { it.value !in quantities }) return false
    if (line.endsWith('?')) {
        if (line.startsWith("why ", true) && !explicitCause.containsMatchIn(quote)) return false
        return true
    }
    if (negative.containsMatchIn(line) != negative.containsMatchIn(quote)) return false
    if (!sentenceBreak.containsMatchIn(quote)) {
        if (uncertain.containsMatchIn(quote) && !uncertain.containsMatchIn(line)) return false
        if (timeWords.containsMatchIn(quote) && !timeWords.containsMatchIn(line)) return false
    }
    val names = nameToken.findAll(quote).map { it.value }.toSet()
    val ordered = nameToken.findAll(line).map { it.value }.filter { it in names }.distinct().toList()
    if (ordered.size < 2) return true
    val mentioned = nameToken.findAll(quote).map { it.value }.filter { it in ordered }.distinct().toList()
    return ordered == mentioned
}

internal fun supportedStudyText(line: String, quote: String): Boolean {
    if (line.length !in 5..420 || line.any(Char::isISOControl) || echoesInstructions(line) ||
        !(if (line.endsWith("?")) looselyGrounded(line, quote) else grounded(line, quote)) || endsInFragment(line, quote) || "://" in line) return false
    if (timeWords.findAll(line).any { !quote.contains(it.value, ignoreCase = true) }) return false
    if (!preservesDetails(line, quote)) return false
    val words = subjectWord.findAll(quote).map { it.value.lowercase() }.toSet()
    return askSubjects(line).all { name ->
        name.split(' ').all { it.lowercase() in words || it in setOf("In", "This", "Here", "Which", "What", "Why", "How", "The", "A") }
    }
}

/** The model can select words, never supply them. Prefer a short phrase over an isolated word. */
private fun quotedDetail(suggestion: String, quote: String): String? {
    if (direction.containsMatchIn(quote)) return null
    val words = suggestion.trim().take(148).split(Regex("""\s+"""))
    // If the model only located a single word, show its complete sentence within
    // a longer selection. Never highlight an ambiguous occurrence or a lone verb.
    if (words.size == 1) {
        val term = words.single().trim('"', '“', '”', '.', ',')
        if (term.length < 4 || askTerms(term).isEmpty()) return null
        val sentences = quote.split(sentenceBreak)
        if (sentences.size < 2) return null
        return sentences.singleOrNull { sentence ->
            subjectWord.findAll(sentence).any { it.value.equals(term, ignoreCase = true) }
        }?.takeIf { it.length in 12..100 && askTerms(it).size >= 2 }
    }
    for (length in minOf(6, words.size) downTo 2) {
        for (part in words.windowed(length)) {
            val needle = part.joinToString(" ").trim('"', '“', '”', '.', ',')
            val terms = askTerms(needle)
            if (needle.length !in 4..100 || needle.length >= quote.trimEnd('.', '!', '?').length ||
                terms.size < 2 || terms.none { it.length >= 4 && it != "chapter" }) continue
            if (needle.substringAfterLast(' ').lowercase() in setOf("of", "the", "a", "an", "to", "and", "on", "with", "by", "in", "for", "was", "were", "before", "after", "until")) continue
            val i = quote.indexOf(needle, ignoreCase = true)
            if (i < 0 || quote.getOrNull(i - 1)?.isLetterOrDigit() == true ||
                quote.getOrNull(i + needle.length)?.isLetterOrDigit() == true) continue
            return quote.substring(i, i + needle.length)
        }
    }
    return null
}

/**
 * The quality bar (#64) is the last step. A model line that fails it on its own is left out. If the
 * page still fails, the reader gets the source-only page, which never depends on a model.
 */
internal fun buildStudyPage(request: StudyRequest, upTo: Int?, sources: List<StudySource>, draft: StudyDraft?,
                            record: StudyRecord, rotation: Int = 0): StudyPage {
    val kept = draft?.let { d ->
        StudyDraft(d.items.take(12).filter { line ->
            composeStudyPage(request, upTo, sources, StudyDraft(listOf(line)), record, rotation).quality().passed
        })
    }
    val page = composeStudyPage(request, upTo, sources, kept, record, rotation)
    val shown = if (kept == null || page.quality().passed) page else composeStudyPage(request, upTo, sources, null, record, rotation)
    if (request.mode != "recap" || draft == null) return shown
    // A recap says how many of the model's lines it left out because no cited passage supports them, under
    // "Not shown" (#61). When the whole draft fell short, none of it is shown.
    val offered = draft.items.take(12)
    val withheld = if (shown === page) offered.count { line ->
        val ref = sources.getOrNull(line.source)
        ref == null || !supportedStudyText(line.point.trim(), ref.quote)
    } else offered.size
    return shown.copy(withheld = withheld)
}

private fun composeStudyPage(request: StudyRequest, upTo: Int?, sources: List<StudySource>, draft: StudyDraft?,
                             record: StudyRecord, rotation: Int): StudyPage {
    val base = StudyPage(request.mode, upTo, request.chapter, sources, record = record, from = request.from, person = request.person)
    if (sources.isEmpty()) return base.copy(message = when {
        request.noteId != null -> "Read through this highlight to explore its context."
        request.person != null -> "Nothing you’ve read so far names ${request.person}. Try the book’s own order."
        else -> "Read a little more to unlock this review."
    })
    val all = sources.indices.toList()
    val sourceQuestion = request.sourceOnlyQuestion(sources)
    val items = if (sourceQuestion == null) draft?.items.orEmpty() else emptyList()
    val candidates = items.take(12).map { line ->
        if (request.mode == "explain") line.copy(point = line.point.split(sentenceBreak, limit = 2).first().trim()) else line
    }.filter { line ->
        val ref = sources.getOrNull(line.source)
        ref != null && if (request.mode == "quiz") {
            supportedStudyText(line.prompt.trim(), ref.quote)
        } else {
            line.point.isNotBlank() && !line.point.trimEnd().endsWith('?') && !ref.quote.contains(line.point.trim().trimEnd('.', '!', '?'), ignoreCase = true) &&
                supportedStudyText(line.point.trim(), ref.quote)
        }
    }.distinctBy { (if (request.mode == "quiz") it.prompt else it.point).trim().lowercase() }
    // When the local tutor offered two readings, prefer the one preserving more
    // of the actual evidence. Both readings have to pass the same checks first.
    val ranked = if (request.mode != "explain") candidates else {
        val words = askTerms(sources.last().quote).toSet()
        candidates.sortedByDescending { line -> askTerms(line.point).count { it in words } }
    }
    val approved = ranked.distinctBy { it.source }.distinctBy {
        if (request.mode == "recap") askTerms(it.point).filterNot { term -> term in setOf("again", "still", "then") }.toSet()
        else it.source
    }
    val cards = mutableListOf<StudyBlock>()
    val questions = if (request.mode == "quiz")
        challenges(sources, approved, request.count, record, rotation) else emptyList()
    if (request.mode != "quiz") {
        val explain = request.mode == "explain"
        val points = if (explain) approved.filter { it.source == sources.lastIndex } else approved.sortedBy { it.source }
        val max = if (explain) 3 else when (request.depth) { "quick" -> 2; "deep" -> 10; else -> 5 }
        for (item in points.take(max)) {
            val kind = item.component.takeIf { it in setOf("Meaning", "Context", "Definition", "Motivation", "TurningPoint", "Reasoning", "Analogy", "Recap") }
                ?: if (explain) "Meaning" else "Recap"
            cards += StudyBlock(kind, listOf(item.source), item.point.trim(), ai = true)
        }
        // A useful close reading can survive a rejected paraphrase. Only an exact substring
        // may be highlighted. The reader sees its complete original context.
        if (explain && cards.isEmpty()) {
            val anchor = sources.last()
            val detail = items.filter { it.source == sources.lastIndex }
                .mapNotNull { quotedDetail(it.answer, anchor.quote) }
                .firstOrNull()
            if (detail != null) cards += StudyBlock("Detail", listOf(sources.lastIndex), detail, true)
        }
        if (cards.isEmpty()) {
            val focus = if (explain) listOf(sources.lastIndex) else all.takeLast(max)
            for (i in focus) cards += StudyBlock("Evidence", listOf(i), sources[i].quote)
        }
        if (sources.size > 1) cards += if (explain) StudyBlock("Contrast", all.dropLast(1))
            else StudyBlock("Timeline", all)
        val named = all.filter { sources[it].names.isNotEmpty() }
        if (named.isNotEmpty()) cards += StudyBlock("Characters", named)
        val linked = all.filter { sources[it].names.size >= 2 }
        if (linked.isNotEmpty()) cards += StudyBlock("Connections", linked)
        val marked = all.filter { sources[it].highlighted }
        if (marked.isNotEmpty() && !explain) cards += StudyBlock("Highlights", marked)
        // Never advertise a follow-up from a rejected explanation.
        val prompt = points.firstOrNull { item ->
            val quote = sources[item.source].quote
            item.prompt.endsWith("?") && supportedStudyText(item.prompt, quote) &&
                (!explain || (item.answer.isNotBlank() && quote.contains(item.answer.trim(), ignoreCase = true)))
        }
        if (prompt != null) cards += StudyBlock("Question", listOf(prompt.source), prompt.prompt, true)
        else if (explain) {
            val question = sourceQuestion ?: when (request.lens) {
                "context" -> if (sources.size > 1) "What changes between these passages?" else "What does this passage establish?"
                "terms" -> "Which word is most important to the meaning of this passage?"
                "people" -> "Whose perspective do these words suggest?"
                "reason" -> "Which detail supports the main idea here?"
                "simple" -> "How would you put these words in your own words?"
                "analogy" -> "What image do these words bring to mind?"
                else -> "Which detail in this passage matters most?"
            }
            cards += StudyBlock("Question", listOf(sources.lastIndex), question)
        }
    }
    val (blocks, quiz) = ReadingUi.compose(cards, questions)
    return base.copy(blocks = blocks, questions = quiz, requested = request.count.takeIf { quiz.isNotEmpty() },
        message = if (quiz.isEmpty() && blocks.isEmpty()) "This passage is too short for a useful quiz." else null)
        .also { require(it.valid()) }
}
