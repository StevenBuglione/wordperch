package wordperch.ui.screens.ai

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskStatus
import org.jetbrains.compose.resources.PluralStringResource
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_elapsed_seconds
import wordperch.ui.screens.resources.ai_failed
import wordperch.ui.screens.resources.ai_failed_busy
import wordperch.ui.screens.resources.ai_failed_outcome_unknown
import wordperch.ui.screens.resources.ai_failed_signed_out
import wordperch.ui.screens.resources.ai_failed_timeout
import wordperch.ui.screens.resources.ai_feature_ask
import wordperch.ui.screens.resources.ai_feature_compare
import wordperch.ui.screens.resources.ai_feature_explain
import wordperch.ui.screens.resources.ai_feature_home_edition
import wordperch.ui.screens.resources.ai_feature_other
import wordperch.ui.screens.resources.ai_feature_prepare_books
import wordperch.ui.screens.resources.ai_feature_preview
import wordperch.ui.screens.resources.ai_feature_recap
import wordperch.ui.screens.resources.ai_feature_study
import wordperch.ui.screens.resources.ai_feature_talk
import wordperch.ui.screens.resources.ai_feature_words
import wordperch.ui.screens.resources.ai_feature_xray
import wordperch.ui.screens.resources.ai_free_model
import wordperch.ui.screens.resources.ai_open
import wordperch.ui.screens.resources.ai_path_account
import wordperch.ui.screens.resources.ai_path_intelligence
import wordperch.ui.screens.resources.ai_path_openrouter
import wordperch.ui.screens.resources.ai_refused_account_required
import wordperch.ui.screens.resources.ai_refused_book_private
import wordperch.ui.screens.resources.ai_refused_book_private_titled
import wordperch.ui.screens.resources.ai_refused_busy
import wordperch.ui.screens.resources.ai_refused_comparisons
import wordperch.ui.screens.resources.ai_refused_confirmation
import wordperch.ui.screens.resources.ai_refused_consent
import wordperch.ui.screens.resources.ai_refused_credit
import wordperch.ui.screens.resources.ai_refused_free_terms
import wordperch.ui.screens.resources.ai_refused_grant
import wordperch.ui.screens.resources.ai_refused_limit_daily
import wordperch.ui.screens.resources.ai_refused_limit_monthly
import wordperch.ui.screens.resources.ai_refused_limit_spend
import wordperch.ui.screens.resources.ai_refused_not_sent
import wordperch.ui.screens.resources.ai_refused_other
import wordperch.ui.screens.resources.ai_refused_owner
import wordperch.ui.screens.resources.ai_refused_quota
import wordperch.ui.screens.resources.ai_refused_read_first
import wordperch.ui.screens.resources.ai_refused_router_account
import wordperch.ui.screens.resources.ai_refused_signed_out
import wordperch.ui.screens.resources.ai_refused_spend_limits
import wordperch.ui.screens.resources.ai_refused_study_consent
import wordperch.ui.screens.resources.ai_review
import wordperch.ui.screens.resources.ai_row_waiting_free
import wordperch.ui.screens.resources.ai_row_waiting_free_ahead
import wordperch.ui.screens.resources.ai_row_waiting_turn
import wordperch.ui.screens.resources.ai_row_waiting_turn_ahead
import wordperch.ui.screens.resources.ai_section_earlier
import wordperch.ui.screens.resources.ai_section_running
import wordperch.ui.screens.resources.ai_section_waiting
import wordperch.ui.screens.resources.ai_service_fallback
import wordperch.ui.screens.resources.ai_stop
import wordperch.ui.screens.resources.ai_stopped_by_owner
import wordperch.ui.screens.resources.ai_stopped_by_you
import wordperch.ui.screens.resources.ai_stopped_restart
import wordperch.ui.screens.resources.ai_summary_free_queue
import wordperch.ui.screens.resources.ai_summary_running
import wordperch.ui.screens.resources.ai_summary_running_waiting
import wordperch.ui.screens.resources.ai_summary_waiting
import wordperch.ui.screens.resources.ai_tally_finished
import wordperch.ui.screens.resources.ai_tally_running
import wordperch.ui.screens.resources.ai_tally_running_waiting
import wordperch.ui.screens.resources.ai_tally_waiting
import wordperch.ui.screens.resources.common_cancel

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
        running > 0 && waiting > 0 -> counted(Res.plurals.ai_tally_running_waiting, running, running, waiting)
        running > 0 -> counted(Res.plurals.ai_tally_running, running, running)
        waiting > 0 -> counted(Res.plurals.ai_tally_waiting, waiting, waiting)
        else -> tr(Res.string.ai_tally_finished)
    }
}

/**
 * [resource] for [count] outside composition and outside a coroutine, from the strings already loaded for the
 * language shown, as tr reads them: a screen reader's label, a line a plain function returns.
 */
internal fun counted(resource: PluralStringResource, count: Int, vararg args: Any): String = Words.plural(resource, count, args)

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
internal enum class AiSection(val title: StringResource) {
    RUNNING(Res.string.ai_section_running), WAITING(Res.string.ai_section_waiting), EARLIER(Res.string.ai_section_earlier)
}

internal fun List<AiTask>.sections(): List<Pair<AiSection, List<AiTask>>> = listOf(
    AiSection.RUNNING to filter { it.status == AiTaskStatus.RUNNING },
    AiSection.WAITING to filter { it.status == AiTaskStatus.QUEUED },
    AiSection.EARLIER to filter { it.status.ended }.sortedByDescending { it.finishedAt ?: it.startedAt },
).filter { it.second.isNotEmpty() }

/** The sheet's opening line: how many are under way, and why something waits. */
internal fun summary(tally: AiTally, tasks: List<AiTask>): String? {
    val (running, waiting) = tally.running to tally.waiting
    val count = when {
        running > 0 && waiting > 0 -> counted(Res.plurals.ai_summary_running_waiting, running, running, waiting)
        running > 0 -> counted(Res.plurals.ai_summary_running, running, running)
        waiting > 0 -> counted(Res.plurals.ai_summary_waiting, waiting, waiting)
        else -> return null
    }
    // Two sentences: how many, then why something waits.
    return if (tasks.any { it.status == AiTaskStatus.QUEUED && it.free }) "$count ${tr(Res.string.ai_summary_free_queue)}" else count
}

/** The feature a task belongs to, as the chat's presets name it. */
internal fun AiTaskKind.label(): String = tr(when (this) {
    AiTaskKind.ASK -> Res.string.ai_feature_ask
    AiTaskKind.EXPLAIN -> Res.string.ai_feature_explain
    AiTaskKind.RECAP -> Res.string.ai_feature_recap
    AiTaskKind.QUIZ, AiTaskKind.STUDY_PROMPT -> Res.string.ai_feature_study
    AiTaskKind.COMPARE -> Res.string.ai_feature_compare
    AiTaskKind.WORD -> Res.string.ai_feature_words
    AiTaskKind.DESCRIBE -> Res.string.ai_feature_xray
    AiTaskKind.TALK -> Res.string.ai_feature_talk
    AiTaskKind.PREPARE_BOOKS -> Res.string.ai_feature_prepare_books
    AiTaskKind.HOME_EDITION -> Res.string.ai_feature_home_edition
    AiTaskKind.PREVIEW -> Res.string.ai_feature_preview
    AiTaskKind.OTHER -> Res.string.ai_feature_other
})

/** The free OpenRouter route, which the sheet calls "the free model" rather than by a model's name. */
internal val AiTask.free: Boolean get() = provider?.free == true

/** The feature a task belongs to: its thread's preset where it has one, otherwise its kind. */
internal fun AiTask.feature(): String =
    mode?.takeIf { it in setOf("ask", "explain", "words", "xray", "recap", "study", "talk") }?.let(::modeLabel) ?: kind.label()

/** Who answers, in the fewest words: the model's name, or "free model". */
internal fun AiTask.answerer(): String? = when {
    free -> tr(Res.string.ai_free_model)
    else -> provider?.model ?: provider?.label
}

/** Elapsed time: a clock while it runs ("0:12"), seconds for a short finished run ("14 s"). */
internal fun elapsed(ms: Long, running: Boolean): String {
    val s = (ms.coerceAtLeast(0) / 1000).toInt()
    return if (!running && s < 60) tr(Res.string.ai_elapsed_seconds, s) else "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
}

/** How a row's second line reads. [Tone] picks its color. */
internal enum class Tone { PLAIN, WAITING, PROBLEM }

internal fun AiTask.detail(now: Long): Pair<String, Tone> {
    val kind = feature()
    val time = elapsed((finishedAt ?: now) - startedAt, running = !status.ended)
    return when (status) {
        AiTaskStatus.QUEUED -> when (val ahead = queue?.position?.takeIf { it > 0 }) {
            null -> tr(if (free) Res.string.ai_row_waiting_free else Res.string.ai_row_waiting_turn, kind)
            else -> counted(if (free) Res.plurals.ai_row_waiting_free_ahead else Res.plurals.ai_row_waiting_turn_ahead, ahead, kind, ahead)
        } to Tone.WAITING
        AiTaskStatus.RUNNING, AiTaskStatus.DONE -> listOfNotNull(kind, answerer(), time).joinToString(" · ") to Tone.PLAIN
        AiTaskStatus.STOPPED -> when {
            problem == "server_restarted" -> tr(Res.string.ai_stopped_restart)
            stoppedBy == "owner" -> tr(Res.string.ai_stopped_by_owner, time)
            else -> tr(Res.string.ai_stopped_by_you, time)
        } to Tone.PLAIN
        AiTaskStatus.FAILED -> failure(problem) to Tone.PROBLEM
        AiTaskStatus.REFUSED -> refused().line to Tone.WAITING
    }
}

/** A short reason a run failed, for one line in Activity. The chat itself shows the full explanation. */
internal fun failure(code: String?): String = tr(when {
    code == null -> Res.string.ai_failed
    code == "server_restarted" -> Res.string.ai_stopped_restart
    code.endsWith("_busy") -> Res.string.ai_failed_busy
    code.endsWith("_signed_out") -> Res.string.ai_failed_signed_out
    code.endsWith("_outcome_unknown") -> Res.string.ai_failed_outcome_unknown
    code.contains("timeout") || code.contains("timed_out") -> Res.string.ai_failed_timeout
    else -> Res.string.ai_failed
})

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

internal fun AiTask.refused(): AiRefusalLine {
    // The account the run would have used: `account:openrouter` is the OpenRouter key's page.
    val account = provider?.id?.takeIf { it.startsWith("account:") }?.removePrefix("account:")
    // The free route's label is "Free · OpenRouter"; the service is what follows.
    val service = provider?.label?.removePrefix("Free · ") ?: tr(Res.string.ai_service_fallback) // i18n-ignore: the server's label for the free route
    val intelligence = tr(Res.string.ai_path_intelligence)
    val router = tr(Res.string.ai_path_openrouter)
    val page = account?.let { tr(Res.string.ai_path_account, service) } ?: intelligence
    fun approval(line: String) = AiRefusalLine(line, account?.let { AiFix.Approval(it) } ?: AiFix.Intelligence)
    fun line(resource: StringResource, vararg args: Any) = AiRefusalLine(tr(resource, *args), null)
    return when (val code = problem) {
        "openrouter_free_consent_required" -> AiRefusalLine(tr(Res.string.ai_refused_free_terms, router), AiFix.FreeTerms)
        // Readers' OpenCode route with Free models only off: the key needs their spending limits (#157).
        "openrouter_spend_limits_required" -> AiRefusalLine(tr(Res.string.ai_refused_spend_limits, router), AiFix.Approval("openrouter"))
        "remote_provider_consent_required" -> approval(tr(Res.string.ai_refused_consent, service, page))
        "intelligence_limit_spend" -> approval(tr(Res.string.ai_refused_limit_spend, service, page))
        "openrouter_quota" -> approval(tr(Res.string.ai_refused_quota, page))
        "openrouter_signed_out" -> AiRefusalLine(tr(Res.string.ai_refused_signed_out, service, page),
            account?.let { AiFix.Account(it) } ?: AiFix.Intelligence)
        "intelligence_book_private", "ai_book_private", "book_private_from_ai" -> AiRefusalLine(
            bookTitle?.let { tr(Res.string.ai_refused_book_private_titled, it) } ?: tr(Res.string.ai_refused_book_private),
            book?.let { AiFix.Book(it) })
        "intelligence_limit_daily" -> AiRefusalLine(tr(Res.string.ai_refused_limit_daily, intelligence), AiFix.Intelligence)
        "intelligence_limit_monthly" -> AiRefusalLine(tr(Res.string.ai_refused_limit_monthly, intelligence), AiFix.Intelligence)
        "intelligence_account_required" -> AiRefusalLine(tr(Res.string.ai_refused_account_required, intelligence), AiFix.Intelligence)
        "provider_grant_required", "provider_not_found" -> AiRefusalLine(tr(Res.string.ai_refused_grant, intelligence), AiFix.Intelligence)
        "intelligence_confirmation_required" -> line(Res.string.ai_refused_confirmation)
        "study_prompt_consent_required" -> line(Res.string.ai_refused_study_consent)
        "intelligence_comparison_used", "intelligence_comparison_limit" -> line(Res.string.ai_refused_comparisons)
        "openrouter_credit" -> line(Res.string.ai_refused_credit)
        "openrouter_account" -> line(Res.string.ai_refused_router_account)
        "openrouter_free_busy", "local_provider_busy" -> line(Res.string.ai_refused_busy)
        "curator_grant_required", "study_schedule_grant_required" -> line(Res.string.ai_refused_owner)
        "chapter_not_read", "reading_place_required" -> line(Res.string.ai_refused_read_first)
        else -> line(if (code == null) Res.string.ai_refused_not_sent else Res.string.ai_refused_other)
    }
}

/** The one action a row offers, if any. */
internal enum class AiRowAction(val label: StringResource) {
    STOP(Res.string.ai_stop), CANCEL(Res.string.common_cancel), OPEN(Res.string.ai_open), REVIEW(Res.string.ai_review)
}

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
