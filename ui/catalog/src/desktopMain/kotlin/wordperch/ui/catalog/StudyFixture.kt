package wordperch.ui.catalog

import wordperch.study.*

internal const val STUDY_DOOR_QUOTE = "Behind him the door opened. Paul knew Duncan by his stride."
/** Generated text that fails the quality bar (#64). None of it may appear on screen. */
internal const val UNCHECKED_TEXT = "Behind him the door opened. Paul knew Duncan by his long stride."
internal const val UNCHECKED_LINK = "Read more at www.example.invalid."
internal const val UNCHECKED_ANSWER = "His heavy boots."

/** Deterministic study interactions for the offline catalog. No reader text or real sessions. */
/** [quizFirst] starts the quiz on that kind of question, for the tap-first quiz scenes (#112). */
internal class StudyFixture(private val quizFirst: String? = null) {
    private var quiz: StudyPage? = null
    private var history = StudyRecord(recent = listOf("3/5", "2/5", "4/5"))

    @Synchronized
    fun reply(input: StudyRequest): StudyPage {
        val previous = quiz
        when (input.mode) {
            "progress" -> return StudyPage("progress", record = history.copy(
                pending = previous?.results?.size ?: 0, total = previous?.questions?.size ?: 0))
            "grade" -> {
                val q = checkNotNull(previous)
                val right = q.questions[input.index].correct == input.picks
                val answers = q.results + right
                val done = answers.size == q.questions.size
                history = history.copy(attempts = history.attempts + 1, correct = history.correct + if (right) 1 else 0,
                    recent = if (done) listOf("${answers.count { it }}/${answers.size}") + history.recent else history.recent)
                val updated = q.copy(results = answers, record = history)
                quiz = updated.takeUnless { done }
                return updated
            }
        }
        fun passage(number: Int, text: String, who: List<String>) = StudySource(input.chapter ?: number,
            "c${input.chapter ?: number}.xhtml", 0, text.length, text, who, number == 7)
        val people = listOf("Paul", "Duncan")
        val road = passage(4, "Duncan came in from the road, leaving a trail of dust across the floor.", listOf("Duncan"))
        val door = passage(7, STUDY_DOOR_QUOTE, people)
        val sources = listOf(road, door)
        if (input.mode == "quiz") {
            if (!input.restart && previous != null) return previous
            val questions = listOf(
                Challenge("Choice", "How does Paul recognize Duncan?", listOf("His voice", "His stride", "His clothes"), listOf(1), 1, door.quote),
                Challenge("Recall", "What trace does Duncan leave behind?", listOf("A trail of dust."), listOf(0), 0, road.quote, true),
                Challenge("Sequence", "Choose the passages in reading order.", listOf(door.quote, road.quote), listOf(1, 0), 0, "From the road to the doorway."),
            ).let { all ->
                val truth = Challenge("TrueFalse", "Is this excerpt from Chapter 4?\n“${door.quote}”", listOf("Yes", "No"), listOf(1), 1,
                    "This passage comes from Chapter 7.")
                val pool = if (quizFirst == "TrueFalse") listOf(truth) + all else all
                pool.sortedBy { if (it.kind == quizFirst) 0 else 1 }
            }
            return StudyPage("quiz", 7, input.chapter, sources, questions = questions.filterNot { input.choice == "source" && it.ai }.take(input.count),
                session = "catalog", record = history, requested = input.count).also { quiz = it }
        }
        if (input.choice == "source") {
            val indices = if (input.mode == "explain") listOf(1) else listOf(0, 1)
            val passages = indices.map { i -> StudyBlock("Evidence", listOf(i), sources[i].quote) }
            return StudyPage(input.mode, 7, input.chapter, sources, passages + listOf(
                StudyBlock(if (input.mode == "explain") "Contrast" else "Timeline", indices),
                StudyBlock("Characters", listOf(0, 1))), record = history)
        }
        val explanation = if (input.compareTo != null)
            "Paul knows Duncan by his stride. Even with his back to the door, he can tell who has entered."
        else when (input.lens) {
            "simple" -> "Paul knows who’s there just by listening."
            "context" -> "On the road, dust marked Duncan’s arrival. Here, footsteps do the same."
            "people" -> "Paul doesn’t need to turn around. He is already familiar with Duncan’s stride."
            "reason" -> "The door opens behind Paul. He identifies Duncan by sound before he can see him."
            "analogy" -> "Duncan’s footsteps work like a signature."
            else -> "Paul recognizes Duncan before he sees him. A familiar sound tells us how well he knows him."
        }
        val blocks = buildList {
            if (input.mode == "explain") {
                if (input.lens == "terms") add(StudyBlock("Detail", listOf(1), "by his stride", true))
                else add(StudyBlock("Meaning", listOf(1), explanation, true))
                add(StudyBlock("Contrast", listOf(0)))
            } else {
                if (input.depth != "quick") add(StudyBlock("Recap", listOf(0),
                    if (input.compareTo == null) "Duncan returns from the road, still carrying its dust."
                    else "The dust on Duncan’s clothes tells us he’s just come in from the road.", true))
                add(StudyBlock("TurningPoint", listOf(1), "A door opens behind Paul. He knows it’s Duncan by the sound of his steps.", true))
                add(StudyBlock("Timeline", listOf(0, 1)))
            }
            add(StudyBlock("Characters", listOf(0, 1)))
            add(StudyBlock("Connections", listOf(1)))
            add(StudyBlock("Highlights", listOf(1)))
            add(StudyBlock("Question", listOf(1), "What does Paul notice about Duncan?", true))
        }
        return StudyPage(input.mode, 7, input.chapter, sources, blocks, record = history)
    }
}
