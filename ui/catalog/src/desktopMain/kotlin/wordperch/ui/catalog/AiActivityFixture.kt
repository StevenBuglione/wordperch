package wordperch.ui.catalog

import wordperch.study.AiQueue
import wordperch.study.AiStep
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.ai.FixedAiActivity

/**
 * The Activity scenes' tasks (#211), as the design's second moment has them: one answer just finished, a recap still
 * being written on the free model, and an X-Ray waiting behind it. Synthetic questions about the fixture book only.
 */
internal fun aiActivityFixture(now: Long = System.currentTimeMillis()): List<AiTask> {
    val claude = AiTaskProvider("claude", "Claude", "C", "your Claude plan", "Opus 5.5")
    val free = AiTaskProvider("openrouter-free", "Free · OpenRouter", "O", "free · may keep text", "a free model", "OpenCode", free = true)
    fun ago(s: Int) = now - s * 1000L
    return listOf(
        AiTask("recap", AiTaskKind.RECAP, AiTaskStatus.RUNNING, title = "Recap before Chapter 8", book = "75", provider = free,
            steps = listOf(AiStep(AiStepKind.READING, "Reading Chapters 1 to 7", ago(21), ago(9)), AiStep(AiStepKind.WRITING, "Writing the recap", ago(9))),
            startedAt = ago(21), thread = "t-recap", cancellable = true),
        AiTask("jory", AiTaskKind.DESCRIBE, AiTaskStatus.QUEUED, title = "Jory", book = "75", provider = free,
            steps = listOf(AiStep(AiStepKind.WAITING, "Waiting for the free model", ago(6))), startedAt = ago(6), cancellable = true,
            mode = "xray", queue = AiQueue(1, "model_busy", "recap")),
        AiTask("key", AiTaskKind.ASK, AiTaskStatus.DONE, title = "Why Mara left her key", book = "75", provider = claude,
            startedAt = ago(40), finishedAt = ago(26), thread = "t-key"),
        AiTask("loyal", AiTaskKind.DESCRIBE, AiTaskStatus.DONE, title = "Who answers to whom", book = "75", provider = free,
            startedAt = ago(3600), finishedAt = ago(3408), thread = "t-loyal"),
        AiTask("harbour", AiTaskKind.ASK, AiTaskStatus.FAILED, title = "The harbour map", book = "75", provider = free,
            startedAt = ago(4000), finishedAt = ago(3970), problem = "openrouter_free_busy", thread = "t-harbour"),
        AiTask("private", AiTaskKind.ASK, AiTaskStatus.REFUSED, title = "A question about a private book", provider = claude,
            startedAt = ago(5000), finishedAt = ago(5000), problem = "book_private_from_ai"),
    )
}

/** Connects the Activity fixture, with Open going nowhere but offered, as it will be once conversations exist. */
internal fun AppModel.withAiActivity(open: Boolean = false) {
    aiActivity = FixedAiActivity(aiActivityFixture())
    openAiThread = { }
    aiActivityOpen = open
}
