package wordperch.intelligence

/** Disposable, independently signed Notes enrollment. A household cannot turn
 * a practice pairing into a plan request, or choose the text sent to OpenAI. */
object NoteTrial {
    const val fixture = "notes-fixture"
    const val live = "notes-chatgpt-lab"
    const val recipe = "notes-explain-v1"

    fun supported(kind: String) = kind == live || kind == fixture
    fun accepts(task: PendingTask, kind: String, revision: String, models: Set<String>): Boolean =
        supported(kind) && task.recipe == recipe && task.initiator == "Reader" &&
            task.passage == Qualification.fixtureText && task.model in models && task.revision == revision &&
            task.destination == (if (kind == live) "openai" else "notes-sample") &&
            task.billing == (if (kind == live) "chatgpt-plan" else "none") && HighlightPractice.validIdentity(task)
}
