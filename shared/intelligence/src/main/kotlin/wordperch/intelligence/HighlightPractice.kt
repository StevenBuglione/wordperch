package wordperch.intelligence

/**
 * A network-free rehearsal for the reader's Explain recipe. Distinct enrollment,
 * task and model namespace. No provider SDK, account or live adapter accepts it.
 */
object HighlightPractice {
    const val kind = "highlight-practice"
    const val recipe = "highlight-meaning-v1"
    const val destination = "companion-practice"
    const val prefix = "practice:"
    const val label = "Practice reader"

    fun validPassage(text: String): Boolean =
        text.length in 12..450 && text.isNotBlank() && text.toByteArray().decodeToString() == text &&
            text.none { it.isISOControl() || it.category == CharCategory.FORMAT }

    fun accepts(task: PendingTask): Boolean =
        task.recipe == recipe && task.initiator == "Reader" && task.destination == destination &&
            task.billing == "none" && validPassage(task.passage) && validIdentity(task)

    internal fun validIdentity(task: PendingTask): Boolean =
            task.id.matches(Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")) &&
            listOf(task.binding, task.session, task.model, task.revision, task.context, task.nonce).all {
                it.matches(Regex("[A-Za-z0-9_-]{43}"))
            }

    /** A deterministic tutor for the disposable book. Other passages can only
     * produce an exact supporting detail, never a made-up explanation. */
    fun answer(text: String): String {
        require(validPassage(text))
        return when (text) {
            "Mara left the old iron key with Jory by the river. Jory promised Mara he would keep the lantern lit until morning." ->
                "Mara left the iron key with Jory."
            else -> text.trim().split(Regex("\\s+")).take(6).joinToString(" ").take(90).trimEnd()
                .dropLastWhile { it.isHighSurrogate() }
        }
    }
}
