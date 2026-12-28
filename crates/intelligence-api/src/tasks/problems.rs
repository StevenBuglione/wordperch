use wordperch_providers_api::codes;

use super::model::{Refusal, Status, Task, TaskError};

pub const TV_OFF: &str = "tv_ai_off";
pub const TV_BY_USE_OFF: &str = "tv_ai_by_use_off";
pub const STOPPED: &str = "ai_task_stopped";
pub const UNUSABLE: &str = "ai_answer_unusable";
pub const EMPTY: &str = "ai_answer_empty";
pub const BUDGET: &str = "ai_turn_budget";
pub const NOTES_UNUSABLE: &str = "notebook_answer_unusable";
pub const NOTES_CHANGED: &str = "notebook_changed";
pub const NOTES_MOVED_BACK: &str = "notebook_reader_moved_back";
pub const NOTES_FULL: &str = "notebook_full";
pub const NOTES_WAITED: &str = "notebook_notes_waited";
pub const NOTES_DAILY: &str = "notebook_daily_notes";

pub const RETRYABLE: [&str; 17] = [
    NOTES_UNUSABLE,
    NOTES_CHANGED,
    NOTES_MOVED_BACK,
    "provider_not_allowed",
    "ai_provider_not_found",
    "permission_denied",
    "local_provider_unavailable",
    "provider_outcome_unknown",
    "server_restarted",
    "codex_voice_dropped",
    "voice_dropped",
    "server_error",
    "provider_unavailable",
    "upstream_unavailable",
    EMPTY,
    BUDGET,
    UNUSABLE,
];

pub const BUSY: [&str; 2] = ["local_provider_busy", "openrouter_free_busy"];

const REFUSALS: [&str; 19] = [
    TV_OFF,
    TV_BY_USE_OFF,
    NOTES_WAITED,
    NOTES_DAILY,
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

macro_rules! plan_words {
    ($suffix:expr, $name:literal, $plan:literal) => {
        match $suffix {
            "signed_out" => concat!(
                $name,
                " is signed out. Sign in again in Settings, under AI accounts. Nothing was sent."
            ),
            "account" | "quota" | "credit" => concat!(
                $plan,
                " won’t answer right now. You may have reached its limit. Check your plan, or try again later."
            ),
            "unavailable" => concat!(
                $name,
                " didn’t answer. Your server may still be setting it up or updating it. Try again in a few minutes."
            ),
            "failed" => concat!(
                $name,
                " couldn’t finish this answer. Try again, or choose another model."
            ),
            "not_allowed" => concat!(
                $name,
                " tried something WordPerch doesn’t allow, so this answer was stopped. Try again, or choose another model."
            ),
            "outcome_unknown" => concat!($name, " stopped partway. Check your plan’s usage before trying again."),
            "busy" => concat!($name, " is still working on your last request. Try again in a moment."),
            "unsupported" => concat!($name, " can’t do this in WordPerch. Choose another model."),
            "cancelled" => "Stopped. Nothing more will be sent.",
            "operator_only" => concat!(
                "Only your server’s owner can use ",
                $name,
                " here. Choose another model."
            ),
            "sign_in_on_tv" => concat!("Sign in to ", $name, " on your phone or computer, then try again."),
            "sign_in_setting" => concat!(
                "Your account doesn’t allow this kind of sign-in. Change it in ",
                $name,
                "’s security settings, then try again."
            ),
            "sign_in_busy" => concat!("A sign-in to ", $name, " is already open. Finish or cancel it first."),
            "sign_in_code_format" => concat!(
                "That isn’t a ",
                $name,
                " sign-in code. Copy the whole code and try again."
            ),
            "agreement_required" | "agreement_changed" => concat!(
                "Before ",
                $name,
                " can answer, read what it keeps and agree to it in Settings, under AI accounts. Nothing was sent."
            ),
            "adults_only" => concat!($name, " is only for people who are 18 or older. Choose another model."),
            "handoff_other_reader" => "This sign-in belongs to another reader. Start your own in Settings.",
            "sign_in_failed" | "sign_in_invalid" | "handoff_invalid" => concat!(
                "Signing in to ",
                $name,
                " didn’t finish. Start it again in Settings, under AI accounts."
            ),
            _ => return None,
        }
    };
}

fn any_account(reason: &str) -> Option<&'static str> {
    let suffix = codes::suffix(reason)?;
    Some(if reason.starts_with("claude_") {
        plan_words!(suffix, "Claude", "Your Claude plan")
    } else if reason.starts_with("codex_") {
        plan_words!(suffix, "ChatGPT", "Your ChatGPT plan")
    } else if reason.starts_with("openrouter_") {
        plan_words!(suffix, "OpenRouter", "Your OpenRouter account")
    } else {
        plan_words!(suffix, "Your AI account", "Your AI account")
    })
}

fn account_problem(reason: &str) -> Option<&'static str> {
    Some(match reason {
        STOPPED => "Stopped. Nothing more will be sent.",
        "openrouter_free_busy" => "Free models are busy right now. Try again shortly. Nothing was sent.",
        "openrouter_free_consent_required" => {
            "Accept the free-models notice in Settings → Intelligence → OpenRouter, or turn off Free models only. Nothing was sent."
        }
        "openrouter_spend_limits_required" => {
            "Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenRouter. With Free models only off, it can use paid models. Nothing was sent."
        }
        "intelligence_account_required" => "The AI account you chose isn’t connected any more. Nothing was sent.",
        "remote_provider_consent_required" => {
            "Allow your AI key in Settings, under AI accounts, before WordPerch sends it any text. Nothing was sent."
        }
        "openrouter_signed_out" => {
            "OpenRouter stopped accepting your key. Add a new one in Settings, under AI accounts. Nothing was sent."
        }
        "openrouter_credit" => {
            "Your OpenRouter key’s credit limit is used up, or too low for this. Raise it at openrouter.ai. Nothing was sent."
        }
        "openrouter_account" => {
            "OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai. Nothing was sent."
        }
        "openrouter_quota" => {
            "This could cost more than your limit for one request. You can raise it in Settings, under AI accounts. Nothing was sent."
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
        "study_prompt_consent_required" => "Your server no longer asks for study questions this way. Nothing was sent.",
        "curator_grant_required" | "study_schedule_grant_required" => {
            "Your server's owner hasn't allowed this for you. Nothing was sent."
        }
        "invalid_question" => "Ask in a few words, up to 300 characters.",
        "ai_message_too_long" => "Your message is too long. Send up to 12,000 characters at a time. Nothing was sent.",
        "invalid_word" => "Pick one word or a short phrase.",
        "book_not_found" => "That book isn't in your library any more.",
        "provider_task_unsupported" => {
            "This model can't do that in WordPerch. Choose another model for this chat. Nothing was sent."
        }
        "provider_grant_required" => "Your AI settings changed while this was being answered. Send it again.",
        "provider_not_found" => "That AI account isn't connected any more. Choose another model. Nothing was sent.",
        "ai_model_required" => "Connect an AI account in Settings, under AI accounts, to ask. Nothing was sent.",
        "voice_dropped" | "codex_voice_dropped" => "The voice session dropped. Start it again.",
        "server_restarted" => "The server restarted before the answer was written. Try again.",
        EMPTY => "The model didn't answer this time. Try again or pick another model.",
        UNUSABLE => {
            "The model answered, but WordPerch couldn't match it to your book, so it isn't shown. Try again or pick another model."
        }
        BUDGET => {
            "This question took more time or more looking up than one answer may use. Try again, or ask about less at once."
        }
        NOTES_UNUSABLE => {
            "WordPerch couldn't use what the model wrote, so nothing was added to your notebook. Try again."
        }
        NOTES_CHANGED => "Your notebook changed while these notes were being written, so nothing was added. Try again.",
        NOTES_MOVED_BACK => {
            "You went back in the book while these notes were being written, so nothing was added. Try again."
        }
        NOTES_FULL => "Your notebook is full. Delete a page you no longer need. Nothing was added.",
        NOTES_WAITED => {
            "You started a chat or a call, so these notes wait until later. Nothing was added yet, and nothing is lost."
        }
        NOTES_DAILY => "WordPerch has written notes six times today. The rest wait until tomorrow. Nothing is lost.",
        "intelligence_conflict" => "Your reading place or AI settings changed. Start this again.",
        "ai_provider_not_found" => "Your server doesn't offer this AI account any more. Choose another in Settings.",
        "ai_thread_busy" => "This chat is still answering. Wait for it to finish, or stop it.",
        "permission_denied" => crate::voice::AI_OFF,
        TV_OFF | TV_BY_USE_OFF => "Turn this on from your phone.",
        "loan_paused" => "This book isn't available right now. Your loan goes on, so try again later.",
        "no_library" => "Your account has no library yet. Add books or connect a library first.",
        "upstream_key_rejected" => "Your library no longer accepts your key. Reconnect it in Settings, then try again.",
        "sign_in_required" => "Your sign-in ended before the answer was ready. Sign in again.",
        "voice_agent_not_found" => crate::voice::NO_SUCH_AGENT,
        "codex_voice_off" => "Voice is turned off on your server. Ask its owner to turn it on.",
        "codex_voice_unavailable" => "Voice isn't available right now. Try again in a few minutes.",
        _ => "Something went wrong on your server before the answer was ready. Try again.",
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

#[cfg(test)]
mod tests {
    use super::*;

    const VAGUE: &str = "Something went wrong on your server before the answer was ready. Try again.";

    #[test]
    fn every_code_a_provider_returns_has_its_own_words() {
        for provider in ["claude", "codex", "openrouter", "another"] {
            for ending in [
                "signed_out",
                "account",
                "cancelled",
                "unavailable",
                "failed",
                "sign_in_failed",
                "sign_in_code_format",
                "sign_in_setting",
                "unsupported",
                "credit",
                "outcome_unknown",
                "quota",
                "busy",
                "sign_in_busy",
                "sign_in_on_tv",
                "sign_in_invalid",
                "handoff_invalid",
                "handoff_other_reader",
                "operator_only",
                "agreement_required",
                "agreement_changed",
                "adults_only",
                "not_allowed",
            ] {
                let code = codes::code(provider, ending);
                assert_ne!(words(code), VAGUE, "{code}");
            }
        }
    }

    #[test]
    fn a_plan_is_named_when_it_fails() {
        assert!(words("claude_failed").starts_with("Claude couldn’t finish"));
        assert!(words("codex_signed_out").starts_with("ChatGPT is signed out"));
        assert!(words("claude_account").starts_with("Your Claude plan"));
        assert!(words("codex_unavailable").contains("setting it up or updating it"));
        assert!(words("provider_not_allowed").contains("this answer was stopped. Try again"));
        assert_eq!(outcome("provider_not_allowed"), Status::Failed);
        assert_ne!(words(UNUSABLE), VAGUE);
        assert_ne!(words(BUDGET), VAGUE);
    }
}
