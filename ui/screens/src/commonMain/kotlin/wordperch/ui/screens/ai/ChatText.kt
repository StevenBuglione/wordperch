package wordperch.ui.screens.ai

import wordperch.study.AiMessage
import wordperch.study.AiModelAccount
import wordperch.study.AiTaskProvider
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiSent
import wordperch.study.AiTask
import wordperch.study.AiTaskStatus
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_book_scope
import wordperch.ui.screens.resources.ai_book_scope_tv
import wordperch.ui.screens.resources.ai_choose_model
import wordperch.ui.screens.resources.ai_count_notes
import wordperch.ui.screens.resources.ai_count_passages
import wordperch.ui.screens.resources.ai_feature_ask
import wordperch.ui.screens.resources.ai_feature_explain
import wordperch.ui.screens.resources.ai_feature_notes
import wordperch.ui.screens.resources.ai_feature_recap
import wordperch.ui.screens.resources.ai_feature_study
import wordperch.ui.screens.resources.ai_feature_talk
import wordperch.ui.screens.resources.ai_feature_words
import wordperch.ui.screens.resources.ai_feature_xray
import wordperch.ui.screens.resources.ai_free_model
import wordperch.ui.screens.resources.ai_sent_items
import wordperch.ui.screens.resources.ai_sent_notes
import wordperch.ui.screens.resources.ai_sent_passages
import wordperch.ui.screens.resources.ai_sent_passages_and_notes
import wordperch.ui.screens.resources.ai_sent_question
import wordperch.ui.screens.resources.ai_starting_elapsed
import wordperch.ui.screens.resources.ai_steps_waiting_free
import wordperch.ui.screens.resources.ai_steps_waiting_free_ahead
import wordperch.ui.screens.resources.ai_steps_waiting_turn
import wordperch.ui.screens.resources.ai_steps_waiting_turn_ahead
import wordperch.ui.screens.resources.ai_thread_waiting
import wordperch.ui.screens.resources.ai_thread_writing

/**
 * The model chip's words (#211): the account and model, as "Claude · Opus 5.5"; the free route is just
 * "Free · OpenRouter", since which free model answers changes from request to request.
 */
internal fun AiModels.chipLabel(choice: AiModelChoice?): String {
    val (account, model) = resolve(choice) ?: return tr(Res.string.ai_choose_model)
    if (account.free || model == null) return account.label
    return "${account.label} · ${model.label}"
}

/** The account and model a choice names, or the first account's first model when there's no choice yet. */
internal fun AiModels.resolve(choice: AiModelChoice?): Pair<AiModelAccount, wordperch.study.AiModel?>? {
    val account = accounts.firstOrNull { it.id == choice?.account } ?: accounts.firstOrNull() ?: return null
    val model = account.models.firstOrNull { it.id == choice?.model } ?: account.models.firstOrNull()
    return account to model
}

/**
 * The line under an answer: which model, whose account, how long, and what left the server for where.
 * "Opus 5.5 · your Claude plan · 14 s · 6 passages sent to Anthropic". Every provider names its destination.
 */
internal fun AiTask.answerLine(short: Boolean = false): String =
    answerLine(provider, finishedAt?.let { it - startedAt }, sent, short)

/**
 * An answer's line from the message itself, which keeps who answered, how long it took and what was sent after the
 * task's own record is gone; the task fills in what an older message lacks.
 */
internal fun AiMessage.answerLine(task: AiTask?, short: Boolean = false): String =
    answerLine(provider ?: task?.provider, elapsedMs ?: task?.finishedAt?.let { it - task.startedAt }, sent ?: task?.sent, short)

private fun answerLine(p: AiTaskProvider?, ms: Long?, sent: AiSent?, short: Boolean): String {
    val who = p?.let { if (it.free) tr(Res.string.ai_free_model) else it.model ?: it.label }
    val time = ms?.let { elapsed(it, running = false) }
    return listOfNotNull(who, p?.account?.takeUnless { p.free }, time, sent?.line(short)).joinToString(" · ")
}

/** "6 passages sent to Anthropic", "6 passages and 3 notes sent to OpenRouter", "Your question sent to OpenAI". */
internal fun AiSent.line(short: Boolean = false): String {
    val count = passages + notes
    return when {
        // On a TV the line stays on one line: passages and notes together, the detail kept for the screen reader.
        short && passages > 0 && notes > 0 -> counted(Res.plurals.ai_sent_items, count, count, destination)
        passages > 0 && notes > 0 -> tr(Res.string.ai_sent_passages_and_notes, counted(Res.plurals.ai_count_passages, passages, passages),
            counted(Res.plurals.ai_count_notes, notes, notes), destination)
        passages > 0 -> counted(Res.plurals.ai_sent_passages, passages, passages, destination)
        notes > 0 -> counted(Res.plurals.ai_sent_notes, notes, notes, destination)
        else -> tr(Res.string.ai_sent_question, destination)
    }
}

/**
 * The steps line above an answer. While it runs, the step under way and a clock ("Writing the answer · 0:04");
 * once it ends, the server's summary and the time it took ("Read 6 passages and 3 notes · 14 s").
 */
internal fun AiTask.stepsLine(now: Long): String? = when {
    status == AiTaskStatus.QUEUED -> queue?.position?.takeIf { it > 0 }
        ?.let { counted(if (free) Res.plurals.ai_steps_waiting_free_ahead else Res.plurals.ai_steps_waiting_turn_ahead, it, it) }
        ?: tr(if (free) Res.string.ai_steps_waiting_free else Res.string.ai_steps_waiting_turn)
    !status.ended -> (steps.lastOrNull { it.endedAt == null } ?: steps.lastOrNull())?.label
        ?.let { "$it · ${elapsed(now - startedAt, running = true)}" } ?: tr(Res.string.ai_starting_elapsed, elapsed(now - startedAt, running = true))
    status == AiTaskStatus.DONE -> (summary ?: steps.lastOrNull { it.endedAt != null }?.label)
        ?.let { "$it · ${elapsed((finishedAt ?: now) - startedAt, running = false)}" }
    else -> null
}

/** Where the composer's book chip says the answer may read: "The Lamp Keeper · up to Chapter 7". */
internal fun bookScope(title: String, upToChapter: Int?, tv: Boolean): String =
    if (upToChapter == null) title else tr(if (tv) Res.string.ai_book_scope_tv else Res.string.ai_book_scope, title, upToChapter)

/**
 * A Chats row's second line: the feature, then how it stands or how it ended. The server's [preview] already reads
 * "Ask · writing" or "Ask · the answer's first line"; a live task here adds its clock.
 */
internal fun threadLine(mode: String, live: AiTask?, preview: String?, now: Long): Pair<String, Tone> {
    val feature = modeLabel(mode)
    return when {
        live?.status == AiTaskStatus.QUEUED -> tr(Res.string.ai_thread_waiting, feature) to Tone.WAITING
        live != null && !live.status.ended -> tr(Res.string.ai_thread_writing, feature, elapsed(now - live.startedAt, running = true)) to Tone.PLAIN
        preview != null -> preview to Tone.PLAIN
        else -> feature to Tone.PLAIN
    }
}

internal fun modeLabel(mode: String): String = when (mode) {
    "ask" -> tr(Res.string.ai_feature_ask)
    "explain" -> tr(Res.string.ai_feature_explain)
    "words" -> tr(Res.string.ai_feature_words)
    "xray" -> tr(Res.string.ai_feature_xray)
    "recap" -> tr(Res.string.ai_feature_recap)
    "study" -> tr(Res.string.ai_feature_study)
    "notes" -> tr(Res.string.ai_feature_notes)
    "talk" -> tr(Res.string.ai_feature_talk)
    // A preset this build doesn't know yet: the server's own name for it.
    else -> mode.replaceFirstChar { it.uppercase() }
}
