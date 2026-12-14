package wordperch.server.intelligence

import wordperch.server.assistant.accountProblem
import wordperch.study.AiRefusal
import wordperch.study.AiTask
import wordperch.study.AiTaskError
import wordperch.study.AiTaskStatus

/**
 * Why an AI task didn't answer, in plain words (#211): the same words in Activity, under a conversation's answer, and in
 * the task's own `error` or `refusal`. Each says whether anything was sent.
 */
internal object AiProblems {
    fun words(code: String): String = accountProblem(code) ?: when (code) {
        "local_provider_busy" -> "The model is busy with another request. Try again in a moment."
        "local_provider_unavailable", "provider_unavailable", "upstream_unavailable" ->
            "The model didn't answer. Nothing more was sent. Try again."
        "provider_outcome_unknown" -> "The model stopped answering part-way. Check Usage in Settings before trying again."
        "ai_book_private", "intelligence_book_private" -> "This book is kept private from AI. Nothing was sent."
        "intelligence_limit_daily" -> "You've reached today's AI limit. Nothing was sent."
        "intelligence_limit_monthly" -> "You've reached this month's AI limit. Nothing was sent."
        "ai_limit_reached", "spend_limit_reached", "intelligence_limit_spend" -> "You've reached your AI spending limit. Nothing was sent."
        "intelligence_comparison_used", "intelligence_comparison_limit" -> "You've used your comparisons for now. Nothing was sent."
        "intelligence_confirmation_required" -> "Confirm what this costs before WordPerch sends it. Nothing was sent."
        "study_prompt_consent_required" -> "Allow study prompts in Settings, under Intelligence. Nothing was sent."
        "curator_grant_required", "study_schedule_grant_required" -> "Your server's owner hasn't allowed this for you. Nothing was sent."
        "invalid_question" -> "Ask in a few words, up to 300 characters."
        "invalid_word" -> "Pick one word or a short phrase."
        "book_not_found" -> "That book isn't in your library any more."
        "provider_grant_required", "provider_not_found" -> "Choose a model you've allowed in Settings, under Intelligence. Nothing was sent."
        "ai_model_required" -> "Connect an AI account in Settings, under Intelligence, to ask. Nothing was sent."
        "codex_voice_dropped" -> "The voice session dropped. Start it again."
        "server_restarted" -> "The server restarted before the answer was written. Try again."
        "ai_answer_empty" -> "The model didn't answer this time. Try again or pick another model."
        else -> "No answer this time. Nothing more will be sent."
    }

    /** What kind of refusal a reason code is: `book_private`, `quota`, `consent`, `busy` or `other`. */
    fun refusal(code: String): String = when {
        code == "intelligence_book_private" || code == "ai_book_private" -> "book_private"
        code.startsWith("intelligence_limit_") || code.startsWith("intelligence_comparison_") ||
            code in setOf("ai_limit_reached", "spend_limit_reached", "openrouter_quota", "openrouter_credit") -> "quota"
        code.endsWith("_consent_required") || code == "intelligence_confirmation_required" ||
            code == "openrouter_spend_limits_required" -> "consent"
        code == "local_provider_busy" || code == "openrouter_free_busy" -> "busy"
        else -> "other"
    }

    /** A task with its ending said in plain words: an `error` when it failed, a `refusal` when it never ran. */
    fun explained(task: AiTask): AiTask {
        val code = task.problem
        return when {
            code == null -> task
            task.status == AiTaskStatus.FAILED -> task.copy(error = AiTaskError(code, words(code)))
            task.status == AiTaskStatus.REFUSED -> {
                val reason = refusal(code)
                task.copy(refusal = AiRefusal(reason, code, words(code), book = task.book.takeIf { reason == "book_private" }))
            }
            else -> task
        }
    }
}
