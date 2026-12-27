use std::collections::HashSet;

use serde_json::{Map, Value, json};
use wordperch_core::utf16;

use super::decimal::Decimal;
use super::fields::{Object, count, decimal, field_object, literal, present, text};
use super::{
    Endpoint, MAX_PASSAGE_BYTES, MAX_PASSAGES, MAX_REPLY_BYTES, OpenRouter, Refusal, Retention, RouterRoute, Secret,
    TASKS, generation_shaped, patterns, unavailable, unknown,
};
use crate::formats::RouterFormat;
use crate::task::{TaskRequest, TaskResult};
use crate::{Failure, Problem};
use wordperch_providers_api::gate::Usage;

const ANSWERED: &[&str] = &["stop"];
const ASKED_A_TOOL: &[&str] = &["stop", "tool_calls"];

pub(super) fn limit_remaining(record: &Object) -> Result<Decimal, Failure> {
    let remaining = decimal(record, "limit_remaining")
        .ok_or_else(|| Failure::with(Problem::Credit, "the key has no credit limit"))?;
    if remaining.signum() <= 0 {
        return Err(Failure::with(Problem::Credit, "the key's limit is spent"));
    }
    Ok(remaining)
}

fn lower(one: Decimal, other: Decimal) -> Decimal {
    if other < one { other } else { one }
}

fn packet(route: &RouterRoute, format: &RouterFormat, request: &TaskRequest, endpoint: &Endpoint) -> Value {
    let mut packet = Map::new();
    packet.insert("model".into(), json!(route.model));
    packet.insert("stream".into(), json!(true));
    packet.insert("max_tokens".into(), json!(format.budget));
    packet.insert("temperature".into(), json!(0));
    packet.insert("usage".into(), json!({"include": true}));
    if endpoint.reasons {
        let effort = if format.prose() { "low" } else { "minimal" };
        packet.insert(
            "reasoning".into(),
            json!({"effort": effort, "exclude": !format.prose()}),
        );
    }
    let (system, user) = (format.instructions(request), format.prompt(request));
    packet.insert(
        "messages".into(),
        json!([{"role": "system", "content": system}, {"role": "user", "content": user}]),
    );
    if let Some(schema) = &format.schema {
        packet.insert(
            "response_format".into(),
            json!({"type": "json_schema", "json_schema": {"name": format.name, "strict": true, "schema": schema}}),
        );
    }
    let mut provider = Map::new();
    provider.insert("only".into(), json!([endpoint.tag]));
    provider.insert("allow_fallbacks".into(), json!(false));
    provider.insert("require_parameters".into(), json!(true));
    match route.retention {
        Retention::ZeroData => {
            provider.insert("data_collection".into(), json!("deny"));
            provider.insert("zdr".into(), json!(true));
        }
        Retention::FreeSample => {
            provider.insert("data_collection".into(), json!("allow"));
        }
    }
    let number = |d: Decimal| serde_json::from_str::<Value>(&d.shifted(6).plain()).unwrap_or(Value::Null);
    provider.insert(
        "max_price".into(),
        json!({"prompt": number(endpoint.prompt), "completion": number(endpoint.completion), "request": 0}),
    );
    packet.insert("provider".into(), Value::Object(provider));
    Value::Object(packet)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub request: Decimal,
    pub answer: Decimal,
}

pub struct Prepared {
    pub request: TaskRequest,
    pub format: RouterFormat,
    pub key: Secret,
    pub endpoint: Endpoint,
    pub ceiling: Decimal,
    pub limits: Limits,
    pub packet: Value,
    pub model: String,
    pub free_only: bool,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Prepared({})", self.format.name)
    }
}

impl Prepared {
    pub fn pinned(&self) -> Value {
        let mut pinned = self.packet.as_object().cloned().unwrap_or_default();
        for name in ["model", "stream", "messages"] {
            pinned.shift_remove(name);
        }
        Value::Object(pinned)
    }

    pub fn prompt(&self) -> String {
        self.packet
            .get("messages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|m| m["content"].as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub id: String,
    pub input: i64,
    pub output: i64,
    pub cost: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub content: String,
    pub reasoning: String,
    pub completions: Vec<Receipt>,
}

impl Receipt {
    fn and(self, one: &Self) -> Option<Self> {
        Some(Self {
            id: self.id,
            input: self.input.checked_add(one.input)?,
            output: self.output.checked_add(one.output)?,
            cost: self.cost.plus(one.cost)?,
        })
    }
}

impl OpenRouter {
    pub async fn prepare(&self, request: &TaskRequest) -> Result<Prepared, Failure> {
        let format = RouterFormat::of(request)
            .filter(|_| TASKS.contains(&request.task.as_str()))
            .ok_or_else(|| Failure::new(Problem::Unsupported))?;
        if request.model.as_ref().is_some_and(|m| *m != self.route.model) {
            return Err(Failure::with(Problem::Unsupported, "another model"));
        }
        if !patterns::LANGUAGE.is_match(&request.language) {
            return Err(Failure::with(Problem::Unsupported, "language"));
        }
        let bytes: usize = request.passages.iter().map(String::len).sum();
        if request.passages.len() > MAX_PASSAGES
            || bytes > MAX_PASSAGE_BYTES
            || request.passages.iter().any(|p| utf16::is_blank(p))
        {
            return Err(Failure::with(Problem::Unsupported, "passages exceed the route's limit"));
        }
        let reader = request.reader.as_str();
        if !crate::valid_reader(reader) {
            return Err(Failure::with(Problem::Failed, "Failed requirement."));
        }
        let key = self.key(reader).await?;
        let record = self.key_record(&key).await;
        let remaining = limit_remaining(&self.refusing(reader, record).await?)?;
        self.permitted(&key).await?;
        let endpoint = self.endpoint(&key).await?;
        if self.free_only && !endpoint.free {
            return Err(unavailable(
                "only free models run for readers, and this endpoint has a price",
            ));
        }
        if endpoint.max_output.is_some_and(|m| m < format.budget) {
            return Err(Failure::with(
                Problem::Unsupported,
                format!("the endpoint can't write a {} this long", format.name),
            ));
        }
        let packet = packet(&self.route, &format, request, &endpoint);
        let ceiling = self.ceiling(&format, &packet, &endpoint, request.max_cost, remaining)?;
        let limits = self.limits(&endpoint, request.max_cost, remaining);
        Ok(Prepared {
            request: request.clone(),
            format,
            key,
            endpoint,
            ceiling,
            limits,
            packet,
            model: self.route.model.clone(),
            free_only: self.free_only,
        })
    }

    fn limits(&self, endpoint: &Endpoint, max_cost: Option<i64>, remaining: Decimal) -> Limits {
        if endpoint.free {
            return Limits {
                request: Decimal::ZERO,
                answer: Decimal::ZERO,
            };
        }
        let answer = max_cost.map_or(remaining, |bound| {
            lower(Decimal::from_int(bound).shifted(-6), remaining)
        });
        Limits {
            request: lower(self.route.ceiling_usd, answer),
            answer,
        }
    }

    fn ceiling(
        &self,
        format: &RouterFormat,
        packet: &Value,
        endpoint: &Endpoint,
        max_cost: Option<i64>,
        remaining: Decimal,
    ) -> Result<Decimal, Failure> {
        let input_bound = i64::try_from(packet.to_string().len()).unwrap_or(i64::MAX);
        if endpoint.context_length < input_bound.saturating_add(format.budget) {
            return Err(Failure::with(
                Problem::Unsupported,
                "the passages exceed the endpoint's context",
            ));
        }
        let ceiling = endpoint
            .prompt
            .times(Decimal::from_int(input_bound))
            .and_then(|a| Some((a, endpoint.completion.times(Decimal::from_int(format.budget))?)))
            .and_then(|(a, b)| a.plus(b))
            .ok_or_else(|| unavailable("the endpoint's price is above the route's ceiling"))?;
        if ceiling > self.route.ceiling_usd {
            return Err(unavailable("the endpoint's price is above the route's ceiling"));
        }
        if let Some(bound) = max_cost
            && ceiling.shifted(6) > Decimal::from_int(bound)
        {
            return Err(Failure::with(
                Problem::Quota,
                "the task's price ceiling is above the reader's bound for one request",
            ));
        }
        if remaining < ceiling {
            return Err(Failure::with(
                Problem::Credit,
                "the key's remaining limit is below the task's price ceiling",
            ));
        }
        Ok(ceiling)
    }

    pub async fn settle(&self, prepared: &Prepared, answer: &Answer) -> Result<TaskResult, Failure> {
        let whole = self.checked(prepared, &answer.completions).await?;
        if let Some(one) = answer.completions.iter().find(|c| c.cost > prepared.limits.request) {
            return Err(Failure::with(
                Problem::Failed,
                format!("{} cost more than one request may", one.id),
            ));
        }
        if whole.cost > prepared.limits.answer {
            return Err(Failure::with(
                Problem::Failed,
                format!("the answer that ended with {} cost more than one answer may", whole.id),
            ));
        }
        let draft = prepared
            .format
            .answered(&answer.content, &answer.reasoning)
            .ok_or_else(|| Failure::with(Problem::Failed, format!("{} didn't follow the schema", whole.id)))?;
        Ok(TaskResult {
            draft,
            usage: self.usage(whole)?,
        })
    }

    async fn checked(&self, prepared: &Prepared, completions: &[Receipt]) -> Result<Receipt, Failure> {
        let (last, before) = completions
            .split_last()
            .ok_or_else(|| unknown("the answer has no completion"))?;
        let mut whole = Receipt {
            id: last.id.clone(),
            input: 0,
            output: 0,
            cost: Decimal::ZERO,
        };
        let mut seen = HashSet::new();
        let ends = std::iter::repeat_n(ASKED_A_TOOL, before.len()).chain([ANSWERED]);
        for (one, ended) in completions.iter().zip(ends) {
            if !seen.insert(one.id.as_str()) {
                return Err(unknown(format!("{}: one record for two completions", one.id)));
            }
            let record = self.generation(&prepared.key, &one.id).await?;
            if !self.matches(&record, one, &prepared.endpoint, ended) {
                return Err(unknown(format!(
                    "OpenRouter's record of {} doesn't match its reply",
                    one.id
                )));
            }
            whole = whole
                .and(one)
                .ok_or_else(|| unknown(format!("{}: the completions don't add up", one.id)))?;
        }
        Ok(whole)
    }

    fn matches(&self, record: &Object, answer: &Receipt, endpoint: &Endpoint, ended: &[&str]) -> bool {
        let cost = decimal(record, "total_cost");
        text(record, "id").as_deref() == Some(answer.id.as_str())
            && self.route.names(text(record, "model").as_deref())
            && text(record, "provider_name").as_deref() == Some(endpoint.provider.as_str())
            && count(record, "native_tokens_prompt") == Some(answer.input)
            && count(record, "native_tokens_completion") == Some(answer.output)
            && cost == Some(answer.cost)
            && literal(record, "cancelled", "false")
            && literal(record, "is_byok", "false")
            && !present(record, "router")
            && text(record, "service_tier").is_none_or(|t| t == "default")
            && text(record, "finish_reason").is_none_or(|f| ended.contains(&f.as_str()))
    }

    fn usage(&self, whole: Receipt) -> Result<Usage, Failure> {
        let cost = whole
            .cost
            .millionths()
            .ok_or_else(|| unknown(format!("{}: the cost is too large", whole.id)))?;
        Ok(Usage {
            input_units: Some(whole.input),
            output_units: Some(whole.output),
            cost: Some(cost),
            currency: Some("USD".into()),
            estimated: false,
            reference: Some(whole.id),
            model: Some(self.route.model.clone()),
            plan: None,
        })
    }

    fn usage_of(&self, id: &str, record: &Object) -> Result<Usage, Failure> {
        let cost = match decimal(record, "total_cost") {
            Some(cost) => Some(
                cost.millionths()
                    .ok_or_else(|| unknown(format!("{id}: the cost is too large")))?,
            ),
            None => None,
        };
        Ok(Usage {
            input_units: count(record, "native_tokens_prompt"),
            output_units: count(record, "native_tokens_completion"),
            cost,
            currency: Some("USD".into()),
            estimated: false,
            reference: Some(id.to_owned()),
            model: Some(self.route.model.clone()),
            plan: None,
        })
    }

    async fn generation(&self, key: &Secret, id: &str) -> Result<Object, Failure> {
        let path = format!("generation?id={id}");
        for attempt in 0..self.reconciliation.reads {
            if attempt > 0 {
                tokio::time::sleep(self.reconciliation.pause).await;
            }
            let Ok(reply) = self.exchange(&path, key, MAX_REPLY_BYTES).await else {
                continue;
            };
            match reply.status {
                200 => {
                    return reply
                        .json
                        .as_ref()
                        .and_then(|j| field_object(j, "data"))
                        .ok_or_else(|| unknown(format!("{id}: an unreadable generation record")));
                }
                404 => {}
                status => return Err(unknown(format!("{id}: OpenRouter answered {status} for its record"))),
            }
        }
        Err(unknown(format!("{id}: OpenRouter has no record of the generation")))
    }

    pub async fn recorded(&self, reader: &str, reference: &str) -> Result<Option<Usage>, Failure> {
        if !crate::valid_reader(reader) {
            return Err(Failure::with(Problem::Failed, "Failed requirement."));
        }
        if !generation_shaped(reference) {
            return Err(Failure::with(Problem::Unsupported, "not a generation id"));
        }
        let key = self.key(reader).await?;
        let read = match self
            .read(&format!("generation?id={reference}"), &key, MAX_REPLY_BYTES)
            .await
        {
            Ok(reply) if reply.status == 401 => Err(Refusal::Key),
            Ok(reply) => Ok(reply),
            Err(failure) => Err(Refusal::Other(failure)),
        };
        let reply = self.refusing(reader, read).await?;
        match reply.status {
            404 => Ok(None),
            200 => {
                let data = reply
                    .json
                    .as_ref()
                    .and_then(|j| field_object(j, "data"))
                    .ok_or_else(|| unavailable(format!("{reference}: an unreadable generation record")))?;
                let ours = text(&data, "id").as_deref() == Some(reference)
                    && self.route.names(text(&data, "model").as_deref())
                    && decimal(&data, "total_cost").is_some();
                if !ours {
                    return Err(unknown(format!(
                        "OpenRouter's record of {reference} isn't for this route"
                    )));
                }
                self.usage_of(reference, &data).map(Some)
            }
            status => Err(unavailable(format!("OpenRouter answered {status} for {reference}"))),
        }
    }
}
