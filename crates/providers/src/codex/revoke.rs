use std::time::Duration;

use serde_json::{Value, json};

pub const ENDPOINT: &str = "https://auth.openai.com/oauth/revoke";
const CLIENT: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const PATIENCE: Duration = Duration::from_secs(10);

fn question(sign_in: &str) -> Option<Value> {
    let sign_in: Value = serde_json::from_str(sign_in).ok()?;
    let token = |name: &str| {
        let token = sign_in.get("tokens")?.get(name)?.as_str()?;
        (!token.is_empty()).then(|| token.to_owned())
    };
    if let Some(refresh) = token("refresh_token") {
        return Some(json!({"token": refresh, "token_type_hint": "refresh_token", "client_id": CLIENT}));
    }
    token("access_token").map(|access| json!({"token": access, "token_type_hint": "access_token"}))
}

pub(super) async fn confirmed(endpoint: &str, sign_in: &str) -> bool {
    let (Some(question), Some(client)) = (question(sign_in), wordperch_net::client(PATIENCE, PATIENCE)) else {
        return false;
    };
    let asked = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .body(question.to_string());
    match asked.send().await {
        Ok(answer) if answer.status().is_success() => true,
        Ok(answer) => {
            tracing::warn!(
                status = answer.status().as_u16(),
                "OpenAI did not confirm that a sign-in ended"
            );
            false
        }
        Err(_) => {
            tracing::warn!("OpenAI could not be reached to end a sign-in");
            false
        }
    }
}
