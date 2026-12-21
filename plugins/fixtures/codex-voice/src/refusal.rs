use super::translator::Problem;

const SIGNED_OUT: [&str; 17] = [
    "unauthorized",
    "unauthorised",
    "refresh token",
    "refresh_token",
    "refreshtoken",
    "token expired",
    "token has expired",
    "sign in again",
    "signed in again",
    "log in again",
    "login again",
    "not logged in",
    "not signed in",
    "reauthenticate",
    "re-authenticate",
    "signin again",
    "signedin again",
];
const ACCOUNT: [&str; 8] = [
    "usage limit",
    "rate limit",
    "quota",
    "upgrade your plan",
    "not available on your plan",
    "not available in your plan",
    "not included on your plan",
    "not included in your plan",
];

pub(crate) fn classify(message: &str) -> (Problem, &'static str) {
    let message = message.to_lowercase();
    let says = |phrases: &[&str]| phrases.iter().any(|phrase| message.contains(phrase));
    if number(&message, "401") || says(&SIGNED_OUT) {
        (Problem::SignedOut, "Codex reported the sign-in was refused")
    } else if number(&message, "429") || says(&ACCOUNT) {
        (Problem::Account, "Codex reported a plan limit")
    } else {
        (Problem::Failed, "Codex reported a failure")
    }
}

fn number(message: &str, code: &str) -> bool {
    message
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| word == code)
}
