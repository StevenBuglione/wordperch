use crate::providers::codes;

use super::model::{Refusal, Status, Task, TaskError};

pub const STOPPED: &str = "ai_task_stopped";

pub const RETRYABLE: [&str; 9] = [
    "local_provider_unavailable",
    "provider_outcome_unknown",
    "server_restarted",
    "codex_voice_dropped",
    "voice_dropped",
    "server_error",
    "provider_unavailable",
    "upstream_unavailable",
    "ai_answer_empty",
];

pub const BUSY: [&str; 2] = ["local_provider_busy", "openrouter_free_busy"];

const REFUSALS: [&str; 15] = [
    "intelligence_limit_daily",
    "intelligence_limit_monthly",
    "intelligence_limit_spend",
    "intelligence_book_private",
    "intelligence_account_required",
    "intelligence_confirmation_required",
    "intelligence_comparison_used",
    "intelligence_comparison_limit",
    "provider_grant_required",
    "provider_task_unsupported",
    "remote_provider_consent_required",
    "study_prompt_consent_required",
    "local_provider_busy",
    "curator_grant_required",
    "study_schedule_grant_required",
];

pub fn outcome(reason: &str) -> Status {
    if reason == STOPPED {
        Status::Stopped
    } else if reason == "openrouter_failed" || reason == "openrouter_outcome_unknown" {
        Status::Failed
    } else if REFUSALS.contains(&reason) || reason.starts_with("openrouter_") || refused_unsent(reason) {
        Status::Refused
    } else {
        Status::Failed
    }
}

fn refused_unsent(reason: &str) -> bool {
    matches!(
        codes::neutral(reason),
        Some("signed_out" | "account" | "credit" | "quota" | "busy")
    )
}

fn any_account(reason: &str) -> Option<&'static str> {
    Some(match codes::neutral(reason)? {
        "signed_out" => "Sign in to this AI account again in Settings, under Intelligence. Nothing was sent.",
        "account" => "This AI account can't be used for this. Check it in Settings, under Intelligence.",
        "credit" => "This AI account has no credit left for this. Nothing was sent.",
        "quota" => "This AI account has reached its own limit. Try again later.",
        "busy" => "This AI account is still answering your last request. Try again in a moment.",
        "failed" | "outcome_unknown" => {
            "The AI program couldn't finish this answer. Check Usage in Settings before trying again."
        }
        _ => return None,
    })
}

pub fn account_problem(reason: &str) -> Option<&'static str> {
    Some(match reason {
        STOPPED => "Stopped. Nothing more will be sent.",
        "openrouter_free_busy" => "Free models are busy right now. Try again shortly. Nothing was sent.",
        "openrouter_free_consent_required" => {
            "Accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter, or turn off Free models only. Nothing was sent."
        }
        "openrouter_spend_limits_required" => {
            "Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter. With Free models only off, it can use paid models. Nothing was sent."
        }
        "intelligence_account_required" => {
            "The AI account you chose for this isn’t offered by your server any more. Choose another in Settings, under Intelligence. Nothing was sent."
        }
        "remote_provider_consent_required" => {
            "Allow your AI key in Settings, under Intelligence, before WordPerch sends it any text. Nothing was sent."
        }
        "openrouter_signed_out" => {
            "OpenRouter stopped accepting your key. Add a new one in Settings, under Intelligence. Nothing was sent."
        }
        "openrouter_credit" => {
            "Your OpenRouter key’s credit limit is used up, or too low for this. Raise it at openrouter.ai. Nothing was sent."
        }
        "openrouter_account" => {
            "OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai. Nothing was sent."
        }
        "openrouter_quota" => {
            "This could cost more than your limit for one request. You can raise it in Settings, under Intelligence. Nothing was sent."
        }
        "openrouter_unavailable" => "OpenRouter isn’t answering right now. Try again in a moment. Nothing was sent.",
        "openrouter_failed" | "openrouter_outcome_unknown" => {
            "OpenRouter couldn’t finish this answer. Check Usage in Settings before trying again."
        }
        _ => return any_account(reason),
    })
}

pub fn words(code: &str) -> &'static str {
    if let Some(words) = account_problem(code) {
        return words;
    }
    match code {
        "local_provider_busy" => "The model is busy with another request. Try again in a moment.",
        "local_provider_unavailable" | "provider_unavailable" | "upstream_unavailable" => {
            "The model didn't answer. Nothing more was sent. Try again."
        }
        "provider_outcome_unknown" => {
            "The model stopped answering part-way. Check Usage in Settings before trying again."
        }
        "ai_book_private" | "intelligence_book_private" => "This book is kept private from AI. Nothing was sent.",
        "intelligence_limit_daily" => "You've reached today's AI limit. Nothing was sent.",
        "intelligence_limit_monthly" => "You've reached this month's AI limit. Nothing was sent.",
        "ai_limit_reached" | "spend_limit_reached" | "intelligence_limit_spend" => {
            "You've reached your AI spending limit. Nothing was sent."
        }
        "intelligence_comparison_used" | "intelligence_comparison_limit" => {
            "You've used your comparisons for now. Nothing was sent."
        }
        "intelligence_confirmation_required" => "Confirm what this costs before WordPerch sends it. Nothing was sent.",
        "study_prompt_consent_required" => "Allow study prompts in Settings, under Intelligence. Nothing was sent.",
        "curator_grant_required" | "study_schedule_grant_required" => {
            "Your server's owner hasn't allowed this for you. Nothing was sent."
        }
        "invalid_question" => "Ask in a few words, up to 300 characters.",
        "invalid_word" => "Pick one word or a short phrase.",
        "book_not_found" => "That book isn't in your library any more.",
        "provider_task_unsupported" => {
            "This model can't do that in WordPerch. Choose another model for this chat. Nothing was sent."
        }
        "provider_grant_required" => "Your AI settings changed while this was being answered. Send it again.",
        "provider_not_found" => "That AI account isn't connected any more. Choose another model. Nothing was sent.",
        "ai_model_required" => "Connect an AI account in Settings, under Intelligence, to ask. Nothing was sent.",
        "voice_dropped" | "codex_voice_dropped" => "The voice session dropped. Start it again.",
        "server_restarted" => "The server restarted before the answer was written. Try again.",
        "ai_answer_empty" => "The model didn't answer this time. Try again or pick another model.",
        _ => "No answer this time. Nothing more will be sent.",
    }
}

pub fn refusal(code: &str) -> &'static str {
    if code == "intelligence_book_private" || code == "ai_book_private" {
        "book_private"
    } else if code.starts_with("intelligence_limit_")
        || code.starts_with("intelligence_comparison_")
        || [
            "ai_limit_reached",
            "spend_limit_reached",
            "openrouter_quota",
            "openrouter_credit",
        ]
        .contains(&code)
    {
        "quota"
    } else if code.ends_with("_consent_required")
        || code == "intelligence_confirmation_required"
        || code == "openrouter_spend_limits_required"
    {
        "consent"
    } else if BUSY.contains(&code) {
        "busy"
    } else {
        "other"
    }
}

pub fn explained(mut task: Task) -> Task {
    let Some(code) = task.problem.clone() else {
        return task;
    };
    match task.status {
        Status::Failed => {
            task.error = Some(TaskError {
                message: words(&code).to_owned(),
                code,
            });
        }
        Status::Refused => {
            let reason = refusal(&code);
            task.refusal = Some(Refusal {
                reason: reason.to_owned(),
                message: words(&code).to_owned(),
                book: task.book.clone().filter(|_| reason == "book_private"),
                code,
                used: None,
                limit: None,
            });
        }
        Status::Queued | Status::Running | Status::Done | Status::Stopped => {}
    }
    task
}
