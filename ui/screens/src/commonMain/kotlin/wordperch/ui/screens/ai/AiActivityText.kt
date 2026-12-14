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
        AiTaskStatus.STOPPED -> when {
            problem == "server_restarted" -> "Stopped when your server restarted"
            stoppedBy == "owner" -> "Stopped by your server’s owner · $time"
            else -> "Stopped by you · $time"
        } to Tone.PLAIN
        AiTaskStatus.FAILED -> failure(problem) to Tone.PROBLEM
        AiTaskStatus.REFUSED -> refused().line to Tone.WAITING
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

/** Where a refused task's Review goes: the one setting that lets it run. */
internal sealed interface AiFix {
    /** Settings → Intelligence → OpenCode → OpenRouter, with the free models' terms open to accept. */
    data object FreeTerms : AiFix
    /** Settings → Intelligence → that key's page, with its approval and limits open. */
    data class Approval(val provider: String) : AiFix
    /** Settings → Intelligence → that account's page, to add a new key or sign in again. */
    data class Account(val provider: String) : AiFix
    /** The book's menu, where Private from AI is. */
    data class Book(val book: String) : AiFix
    /** Settings → Intelligence, where each feature's model and the usage are. */
    data object Intelligence : AiFix
}

/** Why a task never ran, as one sentence that names what to do and where, and the setting Review opens. */
internal data class AiRefusalLine(val line: String, val fix: AiFix?)

private const val INTELLIGENCE = "Settings → Intelligence"

internal fun AiTask.refused(): AiRefusalLine {
    // The account the run would have used: `account:openrouter` is the OpenRouter key's page.
    val account = provider?.id?.takeIf { it.startsWith("account:") }?.removePrefix("account:")
    val service = provider?.label?.removePrefix("Free · ") ?: "AI"
    val page = account?.let { "$INTELLIGENCE → $service" } ?: INTELLIGENCE
    fun approval(line: String) = AiRefusalLine(line, account?.let { AiFix.Approval(it) } ?: AiFix.Intelligence)
    return when (val code = problem) {
        "openrouter_free_consent_required" ->
            AiRefusalLine("Accept the free-models notice in $INTELLIGENCE → OpenCode → OpenRouter", AiFix.FreeTerms)
        // Readers' OpenCode route with Free models only off: the key needs their spending limits (#157).
        "openrouter_spend_limits_required" -> AiRefusalLine(
            "Set a spending limit for your OpenRouter key in $INTELLIGENCE → OpenCode → OpenRouter", AiFix.Approval("openrouter"))
        "remote_provider_consent_required" -> approval("Approve sending your text with your $service key in $page")
        "intelligence_limit_spend" -> approval("This could pass today’s spending limit for your $service key. Raise it in $page")
        "openrouter_quota" -> approval("This could cost more than your limit for one request. Raise it in $page")
        "openrouter_signed_out" -> AiRefusalLine("Add a new $service key in $page",
            account?.let { AiFix.Account(it) } ?: AiFix.Intelligence)
        "intelligence_book_private", "ai_book_private", "book_private_from_ai" ->
            AiRefusalLine("${bookTitle?.let { "“$it”" } ?: "This book"} is private from AI. Change it in the book’s menu",
                book?.let { AiFix.Book(it) })
        "intelligence_limit_daily" -> AiRefusalLine("You’ve reached today’s AI limit. See your usage in $INTELLIGENCE", AiFix.Intelligence)
        "intelligence_limit_monthly" -> AiRefusalLine("You’ve reached this month’s AI limit. See your usage in $INTELLIGENCE", AiFix.Intelligence)
        "intelligence_account_required" -> AiRefusalLine("Choose another AI account for this in $INTELLIGENCE", AiFix.Intelligence)
        "provider_grant_required", "provider_not_found" ->
            AiRefusalLine("Choose a model you’re allowed to use in $INTELLIGENCE", AiFix.Intelligence)
        "intelligence_confirmation_required" -> AiRefusalLine("Confirm what this costs, then ask again", null)
        "study_prompt_consent_required" -> AiRefusalLine("Allow study prompts for this book when you start the quiz", null)
        "intelligence_comparison_used", "intelligence_comparison_limit" -> AiRefusalLine("You’ve used your comparisons for now", null)
        "openrouter_credit" -> AiRefusalLine("Your OpenRouter key’s credit is used up. Raise it at openrouter.ai", null)
        "openrouter_account" -> AiRefusalLine("OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai", null)
        "openrouter_free_busy", "local_provider_busy" -> AiRefusalLine("The model was busy. Try again shortly", null)
        "curator_grant_required", "study_schedule_grant_required" -> AiRefusalLine("Your server’s owner hasn’t allowed this for you", null)
        "chapter_not_read", "reading_place_required" -> AiRefusalLine("Read a little of this book first", null)
        else -> AiRefusalLine(if (code == null) "Not sent" else "Your server didn’t allow this. Nothing was sent", null)
    }
}

/** The one action a row offers, if any. */
internal enum class AiRowAction(val label: String) { STOP("Stop"), CANCEL("Cancel"), OPEN("Open"), REVIEW("Review") }

/**
 * [canReview] is false where Settings can't change it, as on a TV. A refusal with nothing to change opens its
 * conversation instead, if it has one.
 */
internal fun AiTask.action(canOpen: Boolean, canReview: Boolean = true): AiRowAction? = when (status) {
    AiTaskStatus.RUNNING -> AiRowAction.STOP.takeIf { cancellable }
    AiTaskStatus.QUEUED -> AiRowAction.CANCEL.takeIf { cancellable }
    AiTaskStatus.DONE -> AiRowAction.OPEN.takeIf { canOpen && thread != null }
    AiTaskStatus.REFUSED -> AiRowAction.REVIEW.takeIf { canReview && refused().fix != null }
        ?: AiRowAction.OPEN.takeIf { canOpen && thread != null }
    AiTaskStatus.STOPPED, AiTaskStatus.FAILED -> AiRowAction.OPEN.takeIf { canOpen && thread != null }
}
