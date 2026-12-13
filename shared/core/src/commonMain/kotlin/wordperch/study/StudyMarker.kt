package wordperch.study

/** Portable study entries end in a standalone tag. Inline hashtags remain ordinary prose.
 * A marker describes presentation only. It proves neither provenance nor permission. */
enum class StudyMarker(val tag: String) {
    Explanation("explanation"), Recap("recap"), Flashcard("flashcard"), Reflection("reflection");

    val suffix = "\n\n#$tag"

    companion object {
        fun of(body: String): StudyMarker? = entries.firstOrNull { body.endsWith(it.suffix) }
    }
}
