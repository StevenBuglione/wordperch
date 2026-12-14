package wordperch.ui.screens.ai

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskStatus

/**
 * Every AI run the reader has going or recently finished (#211). The activity indicator and the Activity sheet both
 * read this one list, so they can't disagree. The client's task stream (#212) provides it; [FixedAiActivity] stands in
 * for it in the Playground and in tests.
 */
interface AiActivityFeed {
    /** Running and recent tasks, newest first. */
    val tasks: StateFlow<List<AiTask>>

    /** Stops a running task or takes a waiting one out of the queue, on the server. */
    suspend fun cancel(id: String)

    /** A task's answer as it streams, all the text so far. Empty until the first words arrive. */
    fun answer(id: String): kotlinx.coroutines.flow.Flow<String> = kotlinx.coroutines.flow.flowOf("")
}

/** The server's task stream for the signed-in reader (#212). */
class StreamedAiActivity(private val activity: wordperch.client.AiActivity) : AiActivityFeed {
    override val tasks: StateFlow<List<AiTask>> = activity.tasks
    override fun answer(id: String) = activity.answer(id)

    /** A task that ended or went away meanwhile needs no Stop: the stream already says how it ended. */
    override suspend fun cancel(id: String) {
        try {
            activity.cancel(id)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (_: Exception) {
            runCatching { activity.refresh() }
        }
    }
}

/** A fixed list, for the Playground and tests. Stop marks the task stopped here; nothing reaches a server. */
class FixedAiActivity(
    tasks: List<AiTask>,
    /** Text a running task has written so far, by task id. */
    private val texts: Map<String, String> = emptyMap(),
    private val now: () -> Long = ::epochMillis,
) : AiActivityFeed {
    private val state = MutableStateFlow(tasks)
    override val tasks: StateFlow<List<AiTask>> = state.asStateFlow()
    override fun answer(id: String) = kotlinx.coroutines.flow.flowOf(texts[id].orEmpty())

    /** Adds or replaces tasks, as the stream would when one starts or changes. */
    fun put(task: AiTask) = state.update { list -> listOf(task) + list.filterNot { it.id == task.id } }

    override suspend fun cancel(id: String) = state.update { list ->
        list.map { if (it.id == id && it.running) it.copy(status = AiTaskStatus.STOPPED, finishedAt = now(), cancellable = false) else it }
    }
}

internal fun epochMillis(): Long = kotlin.time.Clock.System.now().toEpochMilliseconds()

/** What the indicator shows: the tasks running and waiting, and whether any finished since the reader last looked. */
internal data class AiTally(val running: Int, val waiting: Int, val finished: Boolean) {
    /** The number on the indicator: everything not yet ended. */
    val badge get() = running + waiting
    val visible get() = badge > 0 || finished

    /** What a screen reader says for the indicator. */
    val spoken: String get() = when {
        running > 0 && waiting > 0 -> "${tasks(running)} running, $waiting waiting"
        running > 0 -> "${tasks(running)} running"
        waiting > 0 -> "${tasks(waiting)} waiting"
        else -> "AI tasks finished"
    }

    private fun tasks(n: Int) = if (n == 1) "1 AI task" else "$n AI tasks"
}

/** Only the reader's own runs count; a preview build's demo runs never light the indicator. */
internal fun List<AiTask>.tally(seenAt: Long): AiTally {
    val own = filter { it.origin != AiTaskOrigin.PREVIEW }
    return AiTally(
        running = own.count { it.status == AiTaskStatus.RUNNING },
        waiting = own.count { it.status == AiTaskStatus.QUEUED },
        finished = own.any { it.status.ended && (it.finishedAt ?: 0) > seenAt },
    )
}

/** The Activity sheet's sections, in the order they show. Empty sections are left out. */
internal enum class AiSection(val title: String) { RUNNING("Running"), WAITING("Waiting"), EARLIER("Earlier") }

internal fun List<AiTask>.sections(): List<Pair<AiSection, List<AiTask>>> = listOf(
    AiSection.RUNNING to filter { it.status == AiTaskStatus.RUNNING },
    AiSection.WAITING to filter { it.status == AiTaskStatus.QUEUED },
    AiSection.EARLIER to filter { it.status.ended }.sortedByDescending { it.finishedAt ?: it.startedAt },
).filter { it.second.isNotEmpty() }

/** The sheet's opening line: how many are under way, and why something waits. */
internal fun summary(tally: AiTally, tasks: List<AiTask>): String? {
    val parts = buildList {
        if (tally.running > 0) add("${tally.running} running")
        if (tally.waiting > 0) add("${tally.waiting} waiting")
    }
    if (parts.isEmpty()) return null
    val why = if (tasks.any { it.status == AiTaskStatus.QUEUED && it.free }) " The free model answers one request at a time." else ""
    return parts.joinToString(", ").replaceFirstChar { it.uppercase() } + "." + why
}

/** The feature a task belongs to, as the chat's presets name it. */
internal fun AiTaskKind.label(): String = when (this) {
    AiTaskKind.ASK -> "Ask"
    AiTaskKind.EXPLAIN -> "Explain"
    AiTaskKind.RECAP -> "Recap"
    AiTaskKind.QUIZ, AiTaskKind.STUDY_PROMPT -> "Study"
    AiTaskKind.COMPARE -> "Compare"
    AiTaskKind.WORD -> "Words"
    AiTaskKind.DESCRIBE -> "X-Ray"
    AiTaskKind.TALK -> "Talk"
    AiTaskKind.PREPARE_BOOKS -> "Prepare books"
    AiTaskKind.HOME_EDITION -> "Home edition"
    AiTaskKind.PREVIEW -> "Preview"
    AiTaskKind.OTHER -> "AI"
}

/** The free OpenRouter route, which the sheet calls "the free model" rather than by a model's name. */
internal val AiTask.free: Boolean get() = provider?.free == true

/** The feature a task belongs to: its thread's preset where it has one, otherwise its kind. */
internal fun AiTask.feature(): String = when (mode) {
    "ask" -> "Ask"
    "explain" -> "Explain"
    "words" -> "Words"
    "xray" -> "X-Ray"
    "recap" -> "Recap"
    "study" -> "Study"
    "talk" -> "Talk"
    else -> kind.label()
}

/** Who answers, in the fewest words: the model's name, or "free model". */
internal fun AiTask.answerer(): String? = when {
    free -> "free model"
    else -> provider?.model ?: provider?.label
}

/** Elapsed time: a clock while it runs ("0:12"), seconds for a short finished run ("14 s"). */
internal fun elapsed(ms: Long, running: Boolean): String {
    val s = (ms.coerceAtLeast(0) / 1000).toInt()
    return if (!running && s < 60) "$s s" else "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
}

/** How a row's second line reads. [Tone] picks its color. */
internal enum class Tone { PLAIN, WAITING, PROBLEM }

internal fun AiTask.detail(now: Long): Pair<String, Tone> {
    val kind = feature()
    val time = elapsed((finishedAt ?: now) - startedAt, running = !status.ended)
    return when (status) {
        AiTaskStatus.QUEUED -> {
            val ahead = queue?.position?.takeIf { it > 0 }?.let { ", $it ahead" }.orEmpty()
            "$kind · waiting for ${if (free) "the free model" else "its turn"}$ahead" to Tone.WAITING
        }
        AiTaskStatus.RUNNING, AiTaskStatus.DONE -> listOfNotNull(kind, answerer(), time).joinToString(" · ") to Tone.PLAIN
        AiTaskStatus.STOPPED -> (if (problem == "server_restarted") "Stopped when your server restarted" else "Stopped by you · $time") to Tone.PLAIN
        AiTaskStatus.FAILED -> failure(problem) to Tone.PROBLEM
        AiTaskStatus.REFUSED -> "Not sent: ${refusal(problem)}" to Tone.WAITING
    }
}

/** A short reason a run failed, for one line in Activity. The chat itself shows the full explanation. */
internal fun failure(code: String?): String = when {
    code == null -> "Didn’t finish"
    code == "server_restarted" -> "Stopped when your server restarted"
    code.endsWith("_busy") -> "The model was busy. Nothing was sent"
    code.endsWith("_signed_out") -> "The account was signed out"
    code.endsWith("_outcome_unknown") -> "Didn’t finish. Check your plan before retrying"
    code.contains("timeout") || code.contains("timed_out") -> "The model didn’t answer in time"
    else -> "Didn’t finish"
}

internal fun refusal(code: String?): String = when {
    code == null -> "the request wasn’t allowed"
    code.startsWith("book_private") -> "book is private from AI"
    // Each OpenRouter step by name, so Review opens exactly that setting (#157).
    code == "openrouter_free_consent_required" -> "accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter"
    code == "openrouter_spend_limits_required" -> "set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter"
    code.endsWith("_quota") || code.endsWith("_limit") || code.endsWith("_credit") -> "a usage limit was reached"
    code.contains("consent") || code.contains("confirmation") -> "needs your approval first"
    code == "chapter_not_read" || code == "reading_place_required" -> "read a little of this book first"
    else -> "the request wasn’t allowed"
}

/** The one action a row offers, if any. */
internal enum class AiRowAction(val label: String) { STOP("Stop"), CANCEL("Cancel"), OPEN("Open"), REVIEW("Review") }

internal fun AiTask.action(canOpen: Boolean): AiRowAction? = when (status) {
    AiTaskStatus.RUNNING -> AiRowAction.STOP.takeIf { cancellable }
    AiTaskStatus.QUEUED -> AiRowAction.CANCEL.takeIf { cancellable }
    AiTaskStatus.DONE -> AiRowAction.OPEN.takeIf { canOpen && thread != null }
    AiTaskStatus.REFUSED -> AiRowAction.REVIEW
    AiTaskStatus.STOPPED, AiTaskStatus.FAILED -> AiRowAction.OPEN.takeIf { canOpen && thread != null }
}
