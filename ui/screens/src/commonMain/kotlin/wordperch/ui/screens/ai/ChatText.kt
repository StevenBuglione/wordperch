package wordperch.ui.screens.ai

import wordperch.study.AiMessage
import wordperch.study.AiModelAccount
import wordperch.study.AiTaskProvider
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiSent
import wordperch.study.AiTask
import wordperch.study.AiTaskStatus

/**
 * The model chip's words (#211): the account and model, as "Claude · Opus 5.5"; the free route is just
 * "Free · OpenRouter", since which free model answers changes from request to request.
 */
internal fun AiModels.chipLabel(choice: AiModelChoice?): String {
    val (account, model) = resolve(choice) ?: return "Choose a model"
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
    val who = p?.let { if (it.free) "free model" else it.model ?: it.label }
    val time = ms?.let { elapsed(it, running = false) }
    return listOfNotNull(who, p?.account?.takeUnless { p.free }, time, sent?.line(short)).joinToString(" · ")
}

/** "6 passages sent to Anthropic", "6 passages and 3 notes sent to OpenRouter", "Your question sent to OpenAI". */
internal fun AiSent.line(short: Boolean = false): String {
    val count = passages + notes
    // On a TV the line stays on one line: passages and notes together, the detail kept for the screen reader.
    if (short && passages > 0 && notes > 0) return "$count items sent to $destination"
    val what = listOfNotNull(
        passages.takeIf { it > 0 }?.let { if (it == 1) "1 passage" else "$it passages" },
        notes.takeIf { it > 0 }?.let { if (it == 1) "1 note" else "$it notes" },
    ).joinToString(" and ").ifEmpty { "Your question" }
    return "$what sent to $destination"
}

/**
 * The steps line above an answer. While it runs, the step under way and a clock ("Writing the answer · 0:04");
 * once it ends, the server's summary and the time it took ("Read 6 passages and 3 notes · 14 s").
 */
internal fun AiTask.stepsLine(now: Long): String? = when {
    status == AiTaskStatus.QUEUED -> queue?.position?.takeIf { it > 0 }
        ?.let { "Waiting for ${if (free) "the free model" else "its turn"}, $it ahead" }
        ?: "Waiting for ${if (free) "the free model" else "its turn"}"
    !status.ended -> (steps.lastOrNull { it.endedAt == null } ?: steps.lastOrNull())?.label
        ?.let { "$it · ${elapsed(now - startedAt, running = true)}" } ?: "Starting · ${elapsed(now - startedAt, running = true)}"
    status == AiTaskStatus.DONE -> (summary ?: steps.lastOrNull { it.endedAt != null }?.label)
        ?.let { "$it · ${elapsed((finishedAt ?: now) - startedAt, running = false)}" }
    else -> null
}

/** Where the composer's book chip says the answer may read: "The Lamp Keeper · up to Chapter 7". */
internal fun bookScope(title: String, upToChapter: Int?, tv: Boolean): String =
    if (upToChapter == null) title else "$title · up to ${if (tv) "Ch." else "Chapter"} $upToChapter"

/**
 * A Chats row's second line: the feature, then how it stands or how it ended. The server's [preview] already reads
 * "Ask · writing" or "Ask · the answer's first line"; a live task here adds its clock.
 */
internal fun threadLine(mode: String, live: AiTask?, preview: String?, now: Long): Pair<String, Tone> {
    val feature = modeLabel(mode)
    return when {
        live?.status == AiTaskStatus.QUEUED -> "$feature · waiting" to Tone.WAITING
        live != null && !live.status.ended -> "$feature · writing ${elapsed(now - live.startedAt, running = true)}" to Tone.PLAIN
        preview != null -> preview to Tone.PLAIN
        else -> feature to Tone.PLAIN
    }
}

internal fun modeLabel(mode: String): String = when (mode) {
    "ask" -> "Ask"
    "explain" -> "Explain"
    "words" -> "Words"
    "xray" -> "X-Ray"
    "recap" -> "Recap"
    "study" -> "Study"
    "notes" -> "Notes"
    "talk" -> "Talk"
    else -> mode.replaceFirstChar { it.uppercase() }
}
