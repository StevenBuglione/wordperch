package wordperch.ui.screens.setup

import androidx.compose.runtime.Composable
import org.jetbrains.compose.resources.PluralStringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.client.ServerJob
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.admin_dismiss
import wordperch.ui.screens.resources.admin_job_amount
import wordperch.ui.screens.resources.admin_job_cancelled
import wordperch.ui.screens.resources.admin_job_done
import wordperch.ui.screens.resources.admin_job_failed
import wordperch.ui.screens.resources.admin_job_hours_left
import wordperch.ui.screens.resources.admin_job_hours_minutes_left
import wordperch.ui.screens.resources.admin_job_minutes_left
import wordperch.ui.screens.resources.admin_job_running
import wordperch.ui.screens.resources.admin_job_under_a_minute
import wordperch.ui.screens.resources.admin_job_waiting
import wordperch.ui.screens.resources.admin_move_down
import wordperch.ui.screens.resources.admin_move_up
import wordperch.ui.screens.resources.admin_pause
import wordperch.ui.screens.resources.admin_paused
import wordperch.ui.screens.resources.admin_resume
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_try_again

/*
 * How a server job (#150) reads, in Admin → Jobs and on a reader's device: its state, how far it is and how long is
 * left, and what each control is called for it.
 */

/**
 * Words a count with a plural resource: pluralStringResource in composition, or the suspend plural() in a test. The
 * functions that take one are inline, so either can be passed.
 */
internal typealias Counted = (PluralStringResource, Int, Array<out Any>) -> String

/** A count in the interface's language, outside composition. */
internal fun shownNumber(n: Long): String = (Words.locale ?: UiLocale("en")).number(n)

internal fun jobState(job: ServerJob): String = when (job.state) {
    "queued" -> tr(Res.string.admin_job_waiting)
    "running" -> tr(Res.string.admin_job_running)
    "paused" -> tr(Res.string.admin_paused)
    "failed" -> tr(Res.string.admin_job_failed)
    "done" -> tr(Res.string.admin_job_done)
    "cancelled" -> tr(Res.string.admin_job_cancelled)
    else -> job.state.replaceFirstChar(Char::uppercaseChar)
}

/** How far the job is, when it has a total: 0 to 1. */
internal fun jobFraction(job: ServerJob): Float? = job.total?.takeIf { it > 0 }?.let { (job.done.toFloat() / it).coerceIn(0f, 1f) }

/** "12 of 340 · About 4 minutes left", or what there is of it; null when nothing is known yet. */
@Composable
internal fun jobProgress(job: ServerJob): String? = jobProgress(job) { resource, n, args -> pluralStringResource(resource, n, *args) }

/** [jobProgress], with the time left counted by [count]. */
internal inline fun jobProgress(job: ServerJob, count: Counted): String? {
    val amount = job.total?.takeIf { it > 0 }?.let { tr(Res.string.admin_job_amount, shownNumber(job.done), shownNumber(it)) }
    val left = job.etaSeconds?.let { timeLeft(it, count) }
    return listOfNotNull(amount, left).joinToString(" · ").ifEmpty { null }
}

/** "About 4 minutes left", rounded up. */
@Composable
internal fun timeLeft(seconds: Long): String = timeLeft(seconds) { resource, n, args -> pluralStringResource(resource, n, *args) }

/** [timeLeft], counted by [count]. */
internal inline fun timeLeft(seconds: Long, count: Counted): String = when {
    seconds < 60 -> tr(Res.string.admin_job_under_a_minute)
    seconds < 3_600 -> ((seconds + 59) / 60).toInt().let { count(Res.plurals.admin_job_minutes_left, it, arrayOf(it)) }
    else -> {
        val minutes = (seconds + 59) / 60
        val hours = (minutes / 60).toInt()
        val rest = (minutes % 60).toInt()
        if (rest > 0) count(Res.plurals.admin_job_hours_minutes_left, hours, arrayOf(hours, rest))
        else count(Res.plurals.admin_job_hours_left, hours, arrayOf(hours))
    }
}

/** The button for [action] on [job]: a failed job is tried again or dismissed, not resumed or cancelled. */
internal fun jobActionLabel(action: String, job: ServerJob): String = when (action) {
    "pause" -> tr(Res.string.admin_pause)
    "resume" -> tr(if (job.state == "failed") Res.string.common_try_again else Res.string.admin_resume)
    "cancel" -> tr(if (job.state == "failed") Res.string.admin_dismiss else Res.string.common_cancel)
    "up" -> tr(Res.string.admin_move_up)
    "down" -> tr(Res.string.admin_move_down)
    else -> action
}

/** Whether the job is still to finish: waiting, running or paused. */
internal fun jobOpen(job: ServerJob): Boolean = job.state == "queued" || job.state == "running" || job.state == "paused"
