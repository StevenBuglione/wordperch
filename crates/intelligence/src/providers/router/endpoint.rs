use wordperch_core::utf16;

use super::decimal::Decimal;
use super::fields::{Object, array, count, decimal, field_object, object, present, strings, text};
use super::{ANY, Endpoint, MAX_REPLY_BYTES, OpenRouter, REQUIRED_PARAMETERS, Retention, Secret, unavailable};
use crate::providers::formats;
use crate::providers::{Failure, Problem};

impl OpenRouter {
    pub(super) async fn endpoint(&self, key: &Secret) -> Result<Endpoint, Failure> {
        let path = format!("models/{}/endpoints", self.route.model);
        let reply = self.read(&path, key, MAX_REPLY_BYTES).await?;
        if reply.status != 200 {
            return Err(unavailable(format!(
                "the price is unknown: no endpoint listing ({})",
                reply.status
            )));
        }
        self.verified(reply.json.as_ref())?
            .ok_or_else(|| unavailable("the price is unknown or the endpoint is ambiguous"))
    }

    fn verified(&self, json: Option<&Object>) -> Result<Option<Endpoint>, Failure> {
        let Some(data) = json.and_then(|j| field_object(j, "data")) else {
            return Ok(None);
        };
        if text(&data, "id").as_deref() != Some(self.route.model.as_str()) {
            return Ok(None);
        }
        let Some(architecture) = field_object(&data, "architecture") else {
            return Ok(None);
        };
        let has_text = |name: &str| strings(&architecture, name).is_some_and(|l| l.iter().any(|m| m == "text"));
        if !has_text("input_modalities") || !has_text("output_modalities") {
            return Ok(None);
        }
        let Some(listed) = data
            .get("endpoints")
            .and_then(|e| array(e.get()))
            .and_then(|items| items.iter().map(|i| object(i.get())).collect::<Option<Vec<Object>>>())
        else {
            return Ok(None);
        };
        if self.route.endpoint == ANY {
            return self.any_endpoint(&listed);
        }
        let named = &self.route.endpoint;
        let matching: Vec<&Object> = listed
            .iter()
            .filter(|item| text(item, "tag").is_some_and(|tag| tag == *named || tag.starts_with(&format!("{named}/"))))
            .collect();
        Ok(match matching.as_slice() {
            [item] => self.listing(item, named),
            _ => None,
        })
    }

    fn any_endpoint(&self, listed: &[Object]) -> Result<Option<Endpoint>, Failure> {
        let up: Vec<Endpoint> = listed
            .iter()
            .filter_map(|item| text(item, "tag").and_then(|tag| self.listing(item, &tag)))
            .collect();
        if self.route.model.ends_with(":free") {
            return up
                .into_iter()
                .filter(|e| e.free)
                .min_by(|a, b| utf16::compare(&a.tag, &b.tag))
                .map(Some)
                .ok_or_else(|| Failure::with(Problem::Quota, "no free endpoint is up"));
        }
        let total = |e: &Endpoint| e.prompt.plus(e.completion);
        Ok(up.into_iter().min_by(|a, b| {
            let order = match (total(a), total(b)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (x, y) => y.is_some().cmp(&x.is_some()),
            };
            order.then_with(|| utf16::compare(&a.tag, &b.tag))
        }))
    }

    fn listing(&self, item: &Object, tag: &str) -> Option<Endpoint> {
        if text(item, "tag").as_deref() != Some(tag) || decimal(item, "status").map(Decimal::signum) != Some(0) {
            return None;
        }
        if text(item, "service_tier").is_some() {
            return None;
        }
        let parameters = strings(item, "supported_parameters")?;
        if !REQUIRED_PARAMETERS.iter().all(|p| parameters.iter().any(|q| q == p)) {
            return None;
        }
        let context_length = decimal(item, "context_length")?.truncated()?;
        let max_output = if present(item, "max_completion_tokens") {
            let tokens = count(item, "max_completion_tokens")?;
            if tokens < formats::SINGLE {
                return None;
            }
            Some(tokens)
        } else {
            None
        };
        let pricing = field_object(item, "pricing")?;
        let mut prices: Vec<(String, Decimal)> = Vec::new();
        for name in pricing.keys().filter(|k| *k != "discount") {
            prices.push((name.clone(), decimal(&pricing, name)?));
        }
        let price = |name: &str| prices.iter().find(|(n, _)| n == name).map(|(_, p)| *p);
        let (prompt, completion) = (price("prompt")?, price("completion")?);
        for (name, value) in &prices {
            match name.as_str() {
                "input_cache_read" if *value > prompt => return None,
                "prompt" | "completion" | "input_cache_read" => {}
                _ if value.signum() != 0 => return None,
                _ => {}
            }
        }
        let free = prices.iter().all(|(_, p)| p.signum() == 0);
        if self.route.retention == Retention::FreeSample && !free {
            return None;
        }
        let provider = text(item, "provider_name").filter(|p| !utf16::is_blank(p))?;
        Some(Endpoint {
            provider,
            prompt,
            completion,
            context_length,
            reasons: parameters.iter().any(|p| p == "reasoning"),
            max_output,
            free,
            tag: tag.to_owned(),
        })
    }
}
