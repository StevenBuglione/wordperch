package wordperch.server.assistant

import wordperch.study.RecapBoundary
import wordperch.study.RecapScopes

/*
 * What a personal recap can cover (#61), worked out from the reader's own history before anything is sent to a model:
 * the chapter they're in, what they read in their latest sitting, and the people named so far. Nothing here looks
 * past the confirmed position in [AskScope.upTo].
 */

/** A pause longer than this between two completed chapters starts a new sitting. */
internal const val SITTING_GAP_SECONDS = 6L * 60 * 60

/**
 * The first chapter of the reader's latest sitting: the chapters completed within [SITTING_GAP_SECONDS] of each other,
 * counted back from the latest. Completion times can be out of chapter order (a chapter listened to before the one
 * before it), so the sitting starts at its lowest chapter. Null when no completion has a time.
 */
internal fun latestSitting(completions: List<Pair<Int, Long>>, upTo: Int): Int? {
    val timed = completions.filter { (chapter, at) -> at > 0 && chapter in 1..upTo }.sortedBy { it.second }
    if (timed.isEmpty()) return null
    var first = timed.lastIndex
    while (first > 0 && timed[first].second - timed[first - 1].second <= SITTING_GAP_SECONDS) first--
    return timed.subList(first, timed.size).minOf { it.first }
}

/** A chapter's own name from its opening line, as in "Chapter 12: The Crossing"; null when it opens with prose. */
internal fun chapterTitle(scope: AskScope, chapter: Int): String? {
    val opening = scope.passages.firstOrNull { it.chapter == chapter }?.text?.trim() ?: return null
    if (opening.length > 80 || opening.endsWith('.') && !opening.endsWith("..")) return null
    // "Chapter Twelve", "12" or "XII", when a stop or the line's end follows: never the start of a word like "Mild".
    val name = opening.replace(Regex("""^(?:(?i:chapter)\s+[\p{L}\p{N}]+|(?:\p{N}+|[IVXLCDM]+)(?=$|\s*[.:—–-]))[\s.:—–-]*"""), "").trim()
    return name.takeIf { it.isNotEmpty() && it.length <= 60 }
}

internal fun recapScopes(scope: AskScope, completions: List<Pair<String, Long>>): RecapScopes {
    val upTo = scope.upTo ?: return RecapScopes()
    val chapterOf = scope.passages.associate { it.href to it.chapter }
    val sitting = latestSitting(completions.mapNotNull { (href, at) -> chapterOf[href]?.let { it to at } }, upTo)
    val people = NameIndex(scope.passages).let { index ->
        index.hits.filter { index.kinds[it.name] != "place" }.groupingBy { it.name }.eachCount()
            .entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
            .filter { it.value >= 2 }.take(8).map { it.key }
    }
    return RecapScopes(
        upTo = upTo,
        current = RecapBoundary(upTo, upTo, chapterTitle(scope, upTo)),
        since = sitting?.let { RecapBoundary(it, upTo, chapterTitle(scope, upTo)) },
        people = people,
    )
}
