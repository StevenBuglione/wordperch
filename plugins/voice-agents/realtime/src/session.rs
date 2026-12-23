use serde_json::{Value, json};
use wordperch_harness::{Conversation, Failure, Problem, VoiceFunction};

const RATE: u32 = 24_000;
const HEARS_WITH: &str = "whisper-1";

pub(crate) fn older(session: Option<&Value>) -> bool {
    session.is_some_and(|session| {
        session.get("audio").is_none()
            && ["input_audio_format", "modalities"]
                .iter()
                .any(|field| session.get(field).is_some())
    })
}

fn described<'a>(session: Option<&'a Value>, at: &str) -> Option<&'a Value> {
    session?.pointer(at).filter(|turns| turns.is_object())
}

fn turns(session: Option<&Value>) -> Value {
    let kind = described(session, "/audio/input/turn_detection").and_then(|turns| turns.get("type"));
    if kind.and_then(Value::as_str) == Some("semantic_vad") {
        json!({"type": "semantic_vad", "eagerness": "auto", "create_response": true, "interrupt_response": true})
    } else {
        json!({"type": "server_vad", "create_response": true, "interrupt_response": true})
    }
}

fn older_turns(session: Option<&Value>) -> Value {
    if described(session, "/turn_detection").is_some_and(|turns| turns.get("interrupt_response").is_some()) {
        json!({"type": "server_vad", "create_response": true, "interrupt_response": true})
    } else {
        json!({"type": "server_vad"})
    }
}

fn tools(asked: &Conversation) -> Vec<Value> {
    let tool = |action: &String| {
        json!({"type": "function", "name": action,
            "description": format!("Call this only when the reader clearly asks for: {action}."),
            "parameters": {"type": "object", "properties": {}}})
    };
    let show = |tool: &VoiceFunction| {
        let parameters: Value = serde_json::from_str(&tool.parameters).ok()?;
        Some(json!({"type": "function", "name": tool.name, "description": tool.description, "parameters": parameters}))
    };
    let shows = asked.functions.iter().filter_map(show);
    asked.actions.iter().map(tool).chain(shows).collect()
}

pub(crate) fn setup(asked: &Conversation, session: Option<&Value>) -> Value {
    let instructions = format!("{}\n\n{}", asked.instructions, asked.context);
    let mut wanted = if older(session) {
        let mut wanted = json!({"instructions": instructions, "modalities": ["audio", "text"],
            "input_audio_format": "pcm16", "output_audio_format": "pcm16",
            "input_audio_transcription": {"model": HEARS_WITH}, "turn_detection": older_turns(session)});
        put(&mut wanted, "", "voice", asked.voice.as_deref().map(Value::from));
        wanted
    } else {
        let format = json!({"type": "audio/pcm", "rate": RATE});
        let turns = turns(session);
        let mut wanted = json!({"type": "realtime", "instructions": instructions, "output_modalities": ["audio"],
            "audio": {"input": {"format": format, "transcription": {"model": HEARS_WITH}, "turn_detection": turns},
                "output": {"format": format}}});
        put(
            &mut wanted,
            "/audio/output",
            "voice",
            asked.voice.as_deref().map(Value::from),
        );
        wanted
    };
    let tools = tools(asked);
    put(
        &mut wanted,
        "",
        "tools",
        (!tools.is_empty()).then(|| Value::from(tools)),
    );
    json!({"type": "session.update", "session": wanted})
}

fn put(into: &mut Value, at: &str, name: &str, value: Option<Value>) {
    if let (Some(Value::Object(fields)), Some(value)) = (into.pointer_mut(at), value) {
        fields.insert(name.to_owned(), value);
    }
}

fn code(message: &Value) -> &str {
    ["/error/code", "/response/status_details/error/code", "/error/type"]
        .iter()
        .find_map(|at| message.pointer(at)?.as_str())
        .unwrap_or_default()
}

fn known(message: &Value) -> Option<Failure> {
    let failure = match code(message) {
        "invalid_api_key" | "authentication_error" => Problem::Account.because("refused the key"),
        "insufficient_quota" | "billing_hard_limit_reached" => Problem::Credit.because("has no credit left"),
        "rate_limit_exceeded" => Problem::Quota.because("is at its limit for now"),
        "model_not_found" => Problem::Failed.because("doesn't have that model"),
        "session_expired" => Problem::Unavailable.because("ended the session"),
        _ => return None,
    };
    Some(failure)
}

pub(crate) fn already_over(message: &Value) -> bool {
    code(message) == "response_cancel_not_active"
}

pub(crate) fn ends(message: &Value) -> bool {
    known(message).is_some()
}

pub(crate) fn refusal(message: &Value, starting: bool) -> Failure {
    known(message).unwrap_or_else(|| {
        Problem::Failed.because(if starting {
            "refused WordPerch's session settings"
        } else {
            "reported a problem"
        })
    })
}
