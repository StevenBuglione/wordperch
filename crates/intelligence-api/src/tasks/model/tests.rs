use super::*;

fn saved(label: &str, model: Option<&str>, via: Option<&str>) -> TaskProvider {
    let saved = serde_json::json!({
        "id": "account:codex", "label": label, "monogram": "CG", "account": "codex", "model": model, "via": via,
    });
    serde_json::from_value(saved).expect("a saved provider")
}

#[test]
fn an_answer_saved_under_a_programs_name_reads_as_the_ai_people_know() {
    for model in ["Codex", "Codex's choice"] {
        let read = saved("ChatGPT plan with Codex", Some(model), None);
        assert_eq!(read.label, "ChatGPT");
        assert_eq!(read.model.as_deref(), Some("ChatGPT's choice"));
    }
    let read = saved("OpenRouter", Some("openai/gpt-oss-120b:free"), Some("OpenCode"));
    assert_eq!(read.label, "OpenRouter");
    assert_eq!(read.model.as_deref(), Some("openai/gpt-oss-120b:free"));
    assert_eq!(read.via, None);
    assert_eq!(saved("Claude", None, Some("Relay")).via.as_deref(), Some("Relay"));
}

#[test]
fn a_saved_model_choice_keeps_the_id_it_was_saved_with() {
    let choice: ModelChoice =
        serde_json::from_str(r#"{"account":"account:codex","model":"Codex"}"#).expect("a saved choice");
    assert_eq!(choice.model.as_deref(), Some("Codex"));
    assert_eq!(crate::catalog::shown("gpt-5.6"), "gpt-5.6");
}
