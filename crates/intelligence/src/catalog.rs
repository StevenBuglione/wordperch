use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use serde_json::Value;
use wordperch_core::utf16;

use crate::preferences::Preferences;
use crate::tasks::model::ModelChoice;
use crate::tasks::wire::{Mode, Obj, Wire};
use crate::threads::{ACCOUNT_PREFIX, ANSWERED};
pub use wordperch_intelligence_api::catalog::ModelAccount;
pub use wordperch_intelligence_api::catalog::{Favorites, Model, ModelOption};
pub use wordperch_intelligence_api::catalog::{Inputs, Models};
pub use wordperch_intelligence_api::catalog::{of};
pub use wordperch_intelligence_api::catalog::{open_router_account};
pub use wordperch_intelligence_api::catalog::{account};
pub use wordperch_intelligence_api::catalog::{PAID_OFF};
use wordperch_intelligence_api::catalog::{hint};
use wordperch_intelligence_api::catalog::{monogram};
pub use wordperch_intelligence_api::catalog::{account_of};
pub use wordperch_intelligence_api::catalog::{destination};
use wordperch_intelligence_api::catalog::{capitalized};

pub type Fetch = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;

pub struct OpenRouterList {
    fetch: Fetch,
    fresh_ms: i64,
    clock: fn() -> i64,
    state: tokio::sync::Mutex<(Option<Vec<Model>>, i64)>,
}

impl std::fmt::Debug for OpenRouterList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenRouterList")
            .field("fresh_ms", &self.fresh_ms)
            .finish_non_exhaustive()
    }
}

impl OpenRouterList {
    pub fn new(fetch: Fetch) -> Self {
        Self::with_clock(fetch, 6 * 3600 * 1000, crate::tasks::store::now_ms)
    }

    pub fn with_clock(fetch: Fetch, fresh_ms: i64, clock: fn() -> i64) -> Self {
        Self {
            fetch,
            fresh_ms,
            clock,
            state: tokio::sync::Mutex::new((None, i64::MIN / 2)),
        }
    }

    pub async fn all(&self) -> Option<Vec<Model>> {
        let mut state = self.state.lock().await;
        let now = (self.clock)();
        if state.0.is_none() || now - state.1 > self.fresh_ms {
            state.1 = now;
            if let Some(models) = (self.fetch)()
                .await
                .and_then(|b| parse(&b).ok())
                .filter(|m| !m.is_empty())
            {
                state.0 = Some(models);
            }
        }
        state.0.clone()
    }
}

#[expect(
    clippy::result_unit_err,
    reason = "a list that can't be read is refused without a reason the caller uses"
)]
pub fn parse(body: &str) -> Result<Vec<Model>, ()> {
    let value: Value = serde_json::from_str(body).map_err(|_| ())?;
    let object = value.as_object().ok_or(())?;
    let Some(data) = object.get("data") else {
        return Ok(Vec::new());
    };
    let data = data.as_array().ok_or(())?;
    let mut models: Vec<Model> = Vec::new();
    for model in data.iter().filter_map(Value::as_object).filter_map(model) {
        if !models.iter().any(|m| m.id == model.id) {
            models.push(model);
        }
    }
    models.sort_by(|a, b| {
        (!a.free)
            .cmp(&!b.free)
            .then_with(|| utf16::compare(&a.label.to_lowercase(), &b.label.to_lowercase()))
    });
    Ok(models)
}

fn content(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn contents(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).map_or_else(Vec::new, |items| {
        items.iter().filter_map(|i| content(Some(i))).collect()
    })
}

fn valid_id(id: &str) -> bool {
    (3..=200).contains(&utf16::utf16_len(id))
        && id
            .encode_utf16()
            .all(|u| utf16::unit_is_letter_or_digit(u) || "/:._-".encode_utf16().any(|c| c == u))
}

fn model(o: &serde_json::Map<String, Value>) -> Option<Model> {
    let id = content(o.get("id")).filter(|id| valid_id(id))?;
    let architecture = o.get("architecture").and_then(Value::as_object);
    let outputs = contents(architecture.and_then(|a| a.get("output_modalities")));
    if !outputs.is_empty() && !outputs.iter().any(|o| o == "text") {
        return None;
    }
    let inputs = contents(architecture.and_then(|a| a.get("input_modalities")));
    let parameters = contents(o.get("supported_parameters"));
    let pricing = o.get("pricing").and_then(Value::as_object);
    let price = |key: &str| content(pricing.and_then(|p| p.get(key))).and_then(|t| Decimal::parse(&t));
    let free = id.ends_with(":free");
    let price = match (price("prompt"), price("completion")) {
        (Some(input), Some(output)) if !free && !input.negative() && !output.negative() => Some(format!(
            "${} in · ${} out per M",
            per_million(input)?,
            per_million(output)?
        )),
        _ => None,
    };
    let name = content(o.get("name")).unwrap_or_else(|| id.clone());
    let name = utf16::take(utf16::trim(name.strip_suffix("(free)").unwrap_or(&name)), 80).into_owned();
    let context = content(o.get("context_length"))
        .and_then(|c| utf16::to_long(&c))
        .and_then(|c| i32::try_from(c).ok())
        .filter(|c| *c > 0);
    let has = |list: &[String], what: &str| list.iter().any(|p| p == what);
    Some(Model {
        label: name,
        hint: None,
        description: content(o.get("description")).and_then(|d| first_sentence(&d)),
        context,
        reasoning: has(&parameters, "reasoning") || has(&parameters, "include_reasoning"),
        tools: has(&parameters, "tools"),
        vision: has(&inputs, "image"),
        free,
        price,
        section: Some(if free { "free" } else { "paid" }.into()),
        id,
    })
}

fn unlink(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let linked = after.find(']').filter(|close| *close > 0).and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            let end = target.find(')')?;
            Some((&after[..close], &target[end + 1..]))
        });
        if let Some((words, tail)) = linked {
            out.push_str(words);
            rest = tail;
        } else {
            out.push('[');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn first_sentence(text: &str) -> Option<String> {
    let plain = unlink(text).replace("**", "").replace('\n', " ");
    let plain = utf16::trim(&plain);
    if plain.is_empty() {
        return None;
    }
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
    let mut end = plain.len();
    let mut previous = None;
    for (at, c) in plain.char_indices() {
        if space(c) && matches!(previous, Some('.' | '!' | '?')) {
            end = at;
            break;
        }
        previous = Some(c);
    }
    let sentence = utf16::trim(&plain[..end]);
    Some(if utf16::utf16_len(sentence) <= 140 {
        sentence.to_owned()
    } else {
        format!("{}…", utf16::take(sentence, 139).trim_end_matches(utf16::is_whitespace))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decimal {
    unscaled: i128,
    scale: i32,
}

impl Decimal {
    fn parse(text: &str) -> Option<Self> {
        let (mantissa, exponent) = match text.find(['e', 'E']) {
            Some(at) => (&text[..at], text[at + 1..].parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (negative, digits) = match mantissa.as_bytes().first()? {
            b'-' => (true, &mantissa[1..]),
            b'+' => (false, &mantissa[1..]),
            _ => (false, mantissa),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        if whole.is_empty() && fraction.is_empty()
            || !(whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        let mut unscaled: i128 = 0;
        for b in whole.bytes().chain(fraction.bytes()) {
            unscaled = unscaled.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
        }
        let scale = i32::try_from(fraction.len()).ok()?.checked_sub(exponent)?;
        if !(-30..=60).contains(&scale) {
            return None;
        }
        Some(Self {
            unscaled: if negative { -unscaled } else { unscaled },
            scale,
        })
    }

    const fn negative(self) -> bool {
        self.unscaled < 0
    }

    fn rescale(self, scale: i32) -> Option<Self> {
        let diff = scale - self.scale;
        if diff >= 0 {
            let factor = 10_i128.checked_pow(u32::try_from(diff).ok()?)?;
            return Some(Self {
                unscaled: self.unscaled.checked_mul(factor)?,
                scale,
            });
        }
        let factor = 10_i128.checked_pow(u32::try_from(-diff).ok()?)?;
        let (q, r) = (self.unscaled / factor, self.unscaled % factor);
        let up = r.abs() * 2 >= factor;
        let q = if up { q + self.unscaled.signum() } else { q };
        Some(Self { unscaled: q, scale })
    }

    fn stripped(mut self) -> Self {
        if self.unscaled == 0 {
            return Self { unscaled: 0, scale: 0 };
        }
        while self.unscaled % 10 == 0 {
            self.unscaled /= 10;
            self.scale -= 1;
        }
        self
    }

    fn at_least_one(self) -> bool {
        match u32::try_from(self.scale) {
            Ok(scale) => 10_i128.checked_pow(scale).is_none_or(|one| self.unscaled >= one),
            Err(_) => self.unscaled > 0,
        }
    }

    fn plain(self) -> String {
        let sign = if self.unscaled < 0 { "-" } else { "" };
        let digits = self.unscaled.unsigned_abs().to_string();
        let Ok(scale) = usize::try_from(self.scale) else {
            let zeros = usize::try_from(-i64::from(self.scale)).unwrap_or(0);
            return format!("{sign}{digits}{}", "0".repeat(zeros));
        };
        if scale == 0 {
            return format!("{sign}{digits}");
        }
        let padded = format!("{}{digits}", "0".repeat((scale + 1).saturating_sub(digits.len())));
        let (whole, fraction) = padded.split_at(padded.len() - scale);
        format!("{sign}{whole}.{fraction}")
    }
}

fn per_million(per_token: Decimal) -> Option<String> {
    let m = Decimal {
        scale: per_token.scale - 6,
        ..per_token
    };
    let rounded = if m.at_least_one() { m.rescale(2)? } else { m.rescale(3)? };
    let stripped = rounded.stripped();
    let shown = if stripped.scale < 2 && stripped.at_least_one() {
        stripped.rescale(2)?
    } else {
        stripped
    };
    Some(shown.plain())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_written_per_million_tokens() {
        let cases = [
            ("0.000001", "1.00"),
            ("0.0000025", "2.50"),
            ("0.00000015", "0.15"),
            ("0.0000000001", "0"),
            ("0", "0"),
            ("0.00001234", "12.34"),
            ("1e-6", "1.00"),
            ("0.0000001", "0.1"),
            ("0.00000000125", "0.001"),
            ("0.01", "10000.00"),
        ];
        for (input, shown) in cases {
            let parsed = Decimal::parse(input).expect(input);
            assert_eq!(per_million(parsed).as_deref(), Some(shown), "{input}");
        }
    }

    #[test]
    fn links_lose_their_targets() {
        assert_eq!(unlink("See [the docs](https://x.test) now."), "See the docs now.");
        assert_eq!(unlink("[] (x) [a](b"), "[] (x) [a](b");
        assert_eq!(first_sentence("**Fast** model. More."), Some("Fast model.".into()));
    }
}
