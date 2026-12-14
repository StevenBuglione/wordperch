package wordperch.ui.screens.setup

import wordperch.client.ServerJob

/*
 * How a server job (#150) reads, in Admin → Jobs and on a reader's device: its state, how far it is and how long is
 * left, and what each control is called for it.
 */

internal fun jobState(job: ServerJob): String = when (job.state) {
    "queued" -> "Waiting"
    "running" -> "Running"
    "paused" -> "Paused"
    "failed" -> "Failed"
    "done" -> "Done"
    "cancelled" -> "Cancelled"
    else -> job.state.replaceFirstChar(Char::uppercaseChar)
}

/** How far the job is, when it has a total: 0 to 1. */
internal fun jobFraction(job: ServerJob): Float? = job.total?.takeIf { it > 0 }?.let { (job.done.toFloat() / it).coerceIn(0f, 1f) }

/** "12 of 340 · About 4 minutes left", or what there is of it; null when nothing is known yet. */
internal fun jobProgress(job: ServerJob): String? {
    val amount = job.total?.takeIf { it > 0 }?.let { "${job.done} of $it" }
    val left = job.etaSeconds?.let(::timeLeft)
    return listOfNotNull(amount, left).joinToString(" · ").ifEmpty { null }
}

internal fun timeLeft(seconds: Long): String = when {
    seconds < 60 -> "Less than a minute left"
    seconds < 3_600 -> ((seconds + 59) / 60).let { "About $it minute${if (it == 1L) "" else "s"} left" }
    else -> {
        val minutes = (seconds + 59) / 60
        val hours = minutes / 60
        val rest = minutes % 60
        "About $hours hour${if (hours == 1L) "" else "s"}" + (if (rest > 0) " $rest min" else "") + " left"
    }
}

/** The button for [action] on [job]: a failed job is tried again or dismissed, not resumed or cancelled. */
internal fun jobActionLabel(action: String, job: ServerJob): String = when (action) {
    "pause" -> "Pause"
    "resume" -> if (job.state == "failed") "Try again" else "Resume"
    "cancel" -> if (job.state == "failed") "Dismiss" else "Cancel"
    "up" -> "Move up"
    "down" -> "Move down"
    else -> action
}

/** Whether the job is still to finish: waiting, running or paused. */
internal fun jobOpen(job: ServerJob): Boolean = job.state == "queued" || job.state == "running" || job.state == "paused"
