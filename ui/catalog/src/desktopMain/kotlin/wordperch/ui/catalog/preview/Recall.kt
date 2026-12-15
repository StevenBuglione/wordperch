package wordperch.ui.catalog.preview

/** Local evidence for the review library. Nothing is inferred about a real reader. */
private val filler = setOf("a", "an", "the", "about", "that", "book", "books", "on", "i", "me", "my",
    "was", "am", "with", "one", "where", "is", "of", "by", "find", "what", "who", "show", "in", "from",
    "at", "to", "for", "which", "did", "have", "it", "there", "reading", "read", "describe", "please")

private fun String.words() = lowercase().split(' ', '-', '’', '.', ',', '&', '?', '!', '“', '”', '"', ':')
    .filter(String::isNotBlank)

private fun containsWords(text: String, terms: List<String>): Boolean {
    val words = text.words()
    return terms.isNotEmpty() && terms.all { term -> words.any { it.startsWith(term) } }
}

private fun readingOrder(j: Journey, words: List<String>): List<LibraryMatch>? {
    val after = words.indexOf("after")
    val asking = words.any { it == "next" || it == "follows" } || (after >= 0 && words.size > after + 1)
    if (!asking) return null
    val titles = words.drop(if (after >= 0) after + 1 else 0)
        .filterNot { it in filler || it in setOf("next", "comes", "follows", "series", "up", "should") }
    val match = sampleBooks.indexOfFirst { it.series != null && it.title.words().filterNot { w -> w == "the" } == titles }
    val series = if (match >= 0) sampleBooks[match].series else sampleBooks.mapNotNull { it.series }.distinct()
        .firstOrNull { containsWords(it, titles) } ?: return null
    val ids = volumesIn(checkNotNull(series))
    val current = if (match >= 0) match else ids.firstOrNull(j::started)
    val id = if (current != null) ids.getOrNull(ids.indexOf(current) + 1) else ids.firstOrNull { !j.finished(it) }
    if (id == null) return emptyList()
    val book = sampleBooks[id]
    val reason = current?.let { "After ${sampleBooks[it].title}" } ?: series
    return listOf(LibraryMatch(ResultKind.BOOK, id, book.title, "$reason · Book ${book.volume}"))
}

internal fun lookup(j: Journey, text: String, seriesOnly: Boolean = false, notes: Boolean = false): List<LibraryMatch> {
    val query = text.trim()
    if (seriesOnly || query.isEmpty()) return searchCatalog(query, seriesOnly)
    val words = query.words()
    val direct = searchCatalog(query)
    val exact = direct.any { it.name.equals(query, true) }
    if (!exact) readingOrder(j, words)?.let { return it }
    val lastWinter = !exact && query.contains("last winter", true)
    val unfinished = !exact && words.any { it in listOf("started", "unfinished", "continue", "resume") }
    val audio = !exact && words.any { it in listOf("audio", "audiobook", "audiobooks", "listen", "listened") }
    val podcast = !exact && words.any { it == "podcast" || it == "podcasts" }
    val terms = words.filterNot { it in filler || (lastWinter && it in listOf("last", "winter")) ||
        (unfinished && it in listOf("started", "unfinished", "continue", "resume")) ||
        (audio && it in listOf("audio", "audiobook", "audiobooks", "listen", "listened")) ||
        (podcast && it in listOf("podcast", "podcasts")) }
    val output = mutableListOf<LibraryMatch>()
    if (!lastWinter && !unfinished && !audio && !podcast) {
        output += direct.map { item ->
            when (item.kind) {
                ResultKind.SERIES -> {
                    val active = volumesIn(item.name).firstOrNull(j::started)
                    if (active == null) item else item.copy(subtitle = "Series · Book ${sampleBooks[active].volume} of ${volumesIn(item.name).size}")
                }
                ResultKind.BOOK -> if (j.started(item.id) && j.progress(item.id) > 0)
                    item.copy(subtitle = "${j.progress(item.id)}% read · ${item.subtitle}") else item
                else -> item
            }
        }
    }
    // Search known names and passage text only through the last completed chapter.
    if (terms.isNotEmpty() && !lastWinter && !unfinished && !audio && !podcast && !exact) {
        val through = if (j.finished(0)) chapters.size else j.chapterOf(0) - 1
        for ((index, person) in people.withIndex()) {
            if (through >= (if (index == 1) 6 else 2) && containsWords(person.name + " " + person.role, terms)) {
                output += LibraryMatch(ResultKind.PERSON, index, person.name, "Character · $BOOK")
            }
        }
        if (query.length >= 3) for ((index, moment) in moments.withIndex()) {
            if (moment.chapter <= through && containsWords(moment.title + " " + moment.passage, terms))
                output += LibraryMatch(ResultKind.PASSAGE, index, moment.title, "$BOOK · Ch. ${moment.chapter}")
        }
        if (notes && j.pick("reader") == 0) {
            j.journal.pages.forEachIndexed { i, page ->
                if (containsWords(listOf(page.name, page.text.text, page.tag, page.folder).joinToString(" "), terms))
                    output += LibraryMatch(ResultKind.NOTE, i, page.name, "My notes · " + titles[page.book])
            }
        }
    }
    // Explanations are actual matching fields or fixture events. Never fabricate an answer on a miss.
    if (query.length >= 3 && !exact && (terms.isNotEmpty() || lastWinter || unfinished || audio || podcast)) {
        if (!audio && !podcast) for (id in libraryBooks) {
            val b = sampleBooks[id]
            if (lastWinter && (id != 1 || !j.started(id) && !j.finished(id))) continue
            if (unfinished && !j.started(id)) continue
            if (terms.isNotEmpty() && !containsWords("${b.title} ${b.series.orEmpty()} ${b.genre} ${b.author} ${b.summary}", terms)) continue
            val evidence = when {
                lastWinter -> "Read last winter · ${b.author}"
                unfinished -> "Chapter ${j.chapterOf(id)} · ${b.author}"
                else -> {
                    val evidence = b.summary.words().firstOrNull { w -> terms.any(w::startsWith) }
                    if (evidence != null) "Description · “$evidence”" else b.author
                }
            }
            output += LibraryMatch(ResultKind.BOOK, id, b.title, evidence)
        }
        if (!lastWinter && !unfinished) for (id in names.indices) {
            if ((audio && id >= 3) || (podcast && id < 3)) continue
            if (terms.isNotEmpty() && !containsWords(names[id] + " " + audioSummaries[id] + " " + bylines[id], terms)) continue
            val kind = if (id < 3) ResultKind.AUDIOBOOK else ResultKind.SHOW
            output += LibraryMatch(kind, id, names[id], kind.label + " · " + bylines[id].substringBefore("   "))
        }
    }
    return output.distinctBy { it.key }
}

internal fun completions(text: String, results: List<LibraryMatch>): List<String> {
    val query = text.trim()
    if (query.isBlank()) return emptyList()
    return results.asSequence().filter { it.kind != ResultKind.NOTE && it.kind != ResultKind.PASSAGE }
        .map { it.name }.filter { it.contains(query, true) && !it.equals(query, true) }
        .distinct().take(3).toList()
}
