const SPELLINGS: [&str; 3] = ["claude", "codex", "openrouter"];
const NEUTRAL: &str = "provider";
const SUFFIXES: [&str; 23] = [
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
];

pub fn code(provider: &str, suffix: &str) -> &'static str {
    macro_rules! table {
        ($($suffix:literal),* $(,)?) => {
            match (provider, suffix) {
                $(("claude", $suffix) => concat!("claude_", $suffix),
                  ("openrouter", $suffix) => concat!("openrouter_", $suffix),
                  ("codex", $suffix) => concat!("codex_", $suffix),
                  (_, $suffix) => concat!("provider_", $suffix),)*
                _ => "provider_unavailable",
            }
        };
    }
    table!(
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
    )
}

pub fn suffix(code: &str) -> Option<&'static str> {
    let (provider, rest) = code.split_once('_')?;
    if provider != NEUTRAL && !SPELLINGS.contains(&provider) {
        return None;
    }
    SUFFIXES.into_iter().find(|suffix| *suffix == rest)
}

pub fn neutral(code: &str) -> Option<&'static str> {
    suffix(code).filter(|_| code.starts_with(NEUTRAL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_apps_keep_the_codes_they_know() {
        assert_eq!(code("claude", "signed_out"), "claude_signed_out");
        assert_eq!(code("codex", "operator_only"), "codex_operator_only");
        assert_eq!(code("openrouter", "credit"), "openrouter_credit");
    }

    #[test]
    fn any_other_provider_shares_the_neutral_codes() {
        for ending in SUFFIXES {
            let shared = code("p0123456789abcdef0123", ending);
            assert_eq!(shared, format!("provider_{ending}"));
            assert_eq!(neutral(shared), Some(ending));
        }
        assert_eq!(code("p0123456789abcdef0123", "surprise"), "provider_unavailable");
    }

    #[test]
    fn only_a_providers_own_codes_have_an_ending() {
        assert_eq!(suffix("claude_busy"), Some("busy"));
        assert_eq!(neutral("claude_busy"), None);
        for other in ["voice_busy", "provider_grant_required", "openrouter_free_busy", "busy"] {
            assert_eq!(suffix(other), None, "{other}");
        }
    }
}
