package wordperch.ui.catalog.preview

import androidx.compose.runtime.*

/** Only synthetic, already available answers. No provider, score persistence or network handoff. */
internal data class Moment(
    val chapter: Int, val title: String, val detail: String, val passage: String,
)
internal val moments = listOf(
    Moment(2, "A map that tells time", "Elin shows Mara how to read the tide lines on an old harbour map.",
        "Her mother spread out the map on the kitchen table. “One hour for each line,” she said. “Count them and you’ll know when the gate will close.”"),
    Moment(6, "A promise kept", "The bell rang an hour ago. Jory could have gone home, but he’s still waiting for Mara.",
        "Jory was still at the gate. He had stayed long past his watch, though no one had asked him to."),
    Moment(7, "The handoff", "Mara leaves the gate key with Jory. With the river rising, she turns back to her mother’s map.",
        "Jory closed his hand around the key. The river was already rising. " + PASSAGE),
)

internal data class Person(
    val name: String, val mark: StoryMark, val role: String, val detail: String, val source: Int, val relation: Int, val connection: String,
)
internal val people = listOf(
    Person("Mara", StoryMark.COMPASS, "The mapmaker’s daughter", "She can read the river like a clock. Now she’s counting the hours until the gate closes.", 2, 2, "Her mother taught her to read tides."),
    Person("Jory", StoryMark.ARCH, "The gatekeeper", "He stays at the river gate long after his watch ends. That small choice earns Mara’s trust.", 1, 0, "She leaves the key in his care."),
    Person("Elin", StoryMark.MAP, "Mara’s mother", "She taught Mara how to tell time by the lines on the harbour map. Her lesson matters as the river rises.", 0, 0, "Her daughter uses the map at the gate."),
)

internal data class QuestionCard(
    val prompt: String, val options: List<String>, val correct: Int, val hint: String, val why: String, val source: Int,
)
internal val questions = listOf(
    QuestionCard(Topic.QUIZ.answer, listOf("The ferry bell", "The tide lines", "Jory’s watch"), 1,
        "What did her mother teach her to read?", "Each line on the map marks one hour.", 0),
    QuestionCard("Who said “One hour for each line”?", listOf("Mara", "Jory", "Elin"), 2,
        "Think back to the kitchen table.", "Elin showed her daughter how to read the map.", 0),
    QuestionCard("Which detail shows Jory chose to wait?", listOf("Past his watch", "The stone steps", "The rising water"), 0,
        "Look for the clue about time.", "His watch had already ended. He was free to go.", 1),
)

internal enum class StudyPage { ENCYCLOPEDIA, BIO, BOND, INQUIRY, ENTRY, RECAP, MOMENTS, PEOPLE, PERSON, CONNECTIONS, LIFE, LORE, QUIZ, HELP, RESULT, REVIEW, PASSAGE }
internal data class Stop(val page: StudyPage, val index: Int = 0)

/** One place in a conversation, independent of the device presenting it. */
internal class StudySession(scene: Scene) {
    private val path = mutableStateListOf<Stop>()
    val current get() = path.lastOrNull()
    val active get() = current != null
    val nested get() = path.size > 1
    val quizLabel get() = when {
        completed -> "Quiz results"
        step > 0 || choice >= 0 -> "Resume quiz"
        else -> "Quick quiz"
    }
    var privatePassage by mutableStateOf<Int?>(null)
    var playing by mutableStateOf(false)
    var voice by mutableStateOf(false)
    val coachDraft = androidx.compose.foundation.text.input.TextFieldState()
    var followUp by mutableStateOf("")
    var deeper by mutableStateOf(false)
    var step by mutableIntStateOf(0)
        private set
    var choice by mutableIntStateOf(-1)
        private set
    var laterEvidence by mutableStateOf(false)
    fun chooseBond(family: Boolean) {
        laterEvidence = false
        show(StudyPage.BOND,if (family) 1 else 0)
    }

    val unlocked = mutableStateListOf<Int>()
    var category by mutableIntStateOf(0)
    val lookup = androidx.compose.foundation.text.input.TextFieldState()
    val insights = mutableStateListOf<Int>()
    fun investigate(index: Int) {
        if (index !in insights) insights.add(index)
        show(StudyPage.INQUIRY,index)
    }
    private val missed = mutableStateListOf<Int>()
    val correct get() = choice == questions[step].correct
    val score get() = questions.size - missed.size
    val reviewing get() = missed.getOrNull(reviewIndex) ?: 0
    var revealed by mutableStateOf(false)
    var reviewed by mutableStateOf(false)
    private var reviewIndex by mutableIntStateOf(0)
    val moreMisses get() = reviewIndex < missed.lastIndex

    fun rememberAnswer() {
        revealed = false
        if (moreMisses) reviewIndex++ else {
            reviewed = true
            back()
        }
    }
    val source: Int? get() = current?.let {
        when (it.page) {
            StudyPage.RECAP -> 2
            StudyPage.MOMENTS, StudyPage.PASSAGE -> it.index
            StudyPage.PERSON, StudyPage.LORE -> people[it.index].source
            StudyPage.REVIEW -> if (revealed) questions[reviewing].source else null
            StudyPage.HELP -> questions[step].source
            StudyPage.QUIZ -> if (choice >= 0) questions[step].source else null
            else -> null
        }
    }

    var completed by mutableStateOf(false)
        private set

    init {
        when (scene) {
            Scene.EXPLORE -> show(StudyPage.ENCYCLOPEDIA)
            Scene.BIO, Scene.BOND, Scene.INQUIRY, Scene.ENTRY -> {
                show(StudyPage.ENCYCLOPEDIA)
                show(StudyPage.BIO)
                when (scene) {
                    Scene.BOND -> show(StudyPage.BOND)
                    Scene.INQUIRY -> investigate(0)
                    Scene.ENTRY -> show(StudyPage.ENTRY,2)
                    else -> Unit
                }
            }
            Scene.RECAP, Scene.HANDOFF -> show(StudyPage.MOMENTS)
            Scene.SUMMARY -> show(StudyPage.RECAP)
            Scene.MOMENTS -> show(StudyPage.MOMENTS, 1)
            Scene.PEOPLE -> show(StudyPage.PEOPLE)
            Scene.PERSON -> { show(StudyPage.PEOPLE); show(StudyPage.PERSON, 1) }
            Scene.LORE -> { show(StudyPage.PEOPLE); show(StudyPage.PERSON, 1); unlock(1) }
            Scene.CONNECTIONS, Scene.LIFE -> {
                show(StudyPage.PEOPLE)
                show(StudyPage.PERSON, 0)
                show(if (scene == Scene.LIFE) StudyPage.LIFE else StudyPage.CONNECTIONS, 0)
            }
            Scene.PASSAGE -> { show(StudyPage.RECAP); show(StudyPage.PASSAGE, 2) }
            Scene.QUIZ -> show(StudyPage.QUIZ)
            Scene.HINT -> { show(StudyPage.QUIZ); answer(0) }
            Scene.FEEDBACK -> { show(StudyPage.QUIZ); answer(1) }
            Scene.HELP, Scene.COACH -> {
                show(StudyPage.QUIZ)
                answer(0)
                voice = scene == Scene.COACH
                show(StudyPage.HELP)
            }
            Scene.PORTRAITS, Scene.CLUE -> {
                show(StudyPage.QUIZ)
                repeat(if (scene == Scene.CLUE) 2 else 1) { answer(questions[step].correct); next() }
            }
            Scene.RESULT, Scene.REVIEW -> {
                show(StudyPage.QUIZ)
                answer(0)
                questions.forEach { answer(it.correct); next() }
                if (scene == Scene.REVIEW) show(StudyPage.REVIEW)
            }
            else -> Unit
        }
    }

    fun show(page: StudyPage, index: Int = 0) {
        playing = false
        if (page == StudyPage.QUIZ && completed) {
            show(StudyPage.RESULT)
            return
        }
        privatePassage = null
        // Summary and slides are two views of the same recap.
        if ((current?.page == StudyPage.MOMENTS && page == StudyPage.RECAP) ||
            (current?.page == StudyPage.RECAP && page == StudyPage.MOMENTS)) path.removeLast()
        // Stepping between moments or following a reference does not grow the Back stack.
        if (current?.page == page) path.removeLast()
        path.add(Stop(page, index))
    }

    fun browse() {
        while (current?.page in explorerPages) path.removeLast()
        show(StudyPage.ENCYCLOPEDIA)
    }

    fun unlock(person: Int) {
        if (person !in unlocked) unlocked.add(person)
        show(StudyPage.LORE, person)
    }

    fun togglePlayback() {
        if (current == Stop(StudyPage.MOMENTS, moments.lastIndex) && !playing) show(StudyPage.MOMENTS)
        playing = !playing
    }

    fun advance() {
        val moment = current ?: return
        if (moment.page != StudyPage.MOMENTS || !playing) return
        if (moment.index == moments.lastIndex) playing = false
        else path[path.lastIndex] = Stop(StudyPage.MOMENTS, moment.index + 1)
    }

    fun back() {
        playing = false
        privatePassage = null
        if (active) path.removeLast()
    }

    fun close() {
        path.clear()
        playing = false
        privatePassage = null
    }

    fun answer(index: Int) {
        if (current?.page != StudyPage.QUIZ || correct) return
        choice = index
        if (!correct && step !in missed) missed.add(step)
    }

    fun next() {
        if (current?.page != StudyPage.QUIZ || !correct) return
        privatePassage = null
        if (step == questions.lastIndex) {
            completed = true
            back()
            show(StudyPage.RESULT)
        } else {
            step++
            resetCoach()
            choice = -1
        }
    }

    private fun resetCoach() {
        deeper = false
        followUp = ""
        coachDraft.edit { replace(0, length, "") }
    }

    fun restart() {
        resetCoach()
        back()
        completed = false
        revealed = false
        reviewed = false
        reviewIndex = 0
        step = 0
        choice = -1
        missed.clear()
        show(StudyPage.QUIZ)
    }
}
