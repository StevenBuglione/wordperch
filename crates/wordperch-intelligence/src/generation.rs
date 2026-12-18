//! OpenRouter's own record of a request it already ran (`GET {api}/generation?id=`), read as Kotlin's
//! `OpenRouterProvider.usage` reads it for a receipt's "Check again" (#17): only a record for this reference and the
//! route's model, with a non-negative cost, bills the receipt. Sending the request is the caller's.
//!
//! Numbers are read from their JSON text as Kotlin's `decimal` reads a primitive's content, so `0.000150` and
//! `"0.000150"` alike, and nothing that isn't plainly a non-negative decimal.

use std::collections::HashMap;

use serde_json::value::RawValue;

use crate::gate::Usage as Reported;

/// The longest reply read (`MAX_REPLY_BYTES`).
pub const MAX_REPLY: usize = 1 << 20;

/// `GENERATION`: `gen-` and 1 to 128 of `[A-Za-z0-9_-]`.
pub fn reference_shaped(reference: &str) -> bool {
    reference.strip_prefix("gen-").is_some_and(|id| {
        (1..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

/// `RouterRoute.names`: the route's model, or the catalog's dated slug of it (`base-YYYYMMDD` and the variant).
pub fn names(model: &str, slug: Option<&str>) -> bool {
    let Some(slug) = slug else { return false };
    if slug == model {
        return true;
    }
    let base = model.split_once(':').map_or(model, |(b, _)| b);
    let variant = &model[base.len()..];
    slug.strip_prefix(base)
        .and_then(|rest| rest.strip_prefix('-'))
        .and_then(|rest| rest.strip_suffix(variant))
        .is_some_and(|date| date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()))
}

/// A cost Kotlin can't hold in a `Long`: its `longValueExact` throws `ArithmeticException`, whose message is this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow;

/// `BigDecimal.longValueExact`'s message.
pub const OVERFLOW: &str = wordperch_domain::thrown::OVERFLOW;

/// What a `200` reply bills, or `None` when it is no record for this reference and route.
pub fn record(body: &[u8], reference: &str, model: &str) -> Result<Option<Reported>, Overflow> {
    if body.len() > MAX_REPLY {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(body);
    let Ok(reply) = serde_json::from_str::<HashMap<String, Box<RawValue>>>(&text) else {
        return Ok(None);
    };
    let Some(data) = reply
        .get("data")
        .and_then(|d| serde_json::from_str::<HashMap<String, Box<RawValue>>>(d.get()).ok())
    else {
        return Ok(None);
    };
    let field = |name: &str| data.get(name).map(|v| v.get());
    let text_of = |name: &str| field(name).and_then(string);
    let Some(total) = field("total_cost").and_then(decimal) else {
        return Ok(None);
    };
    if text_of("id").as_deref() != Some(reference) || !names(model, text_of("model").as_deref()) {
        return Ok(None);
    }
    Ok(Some(Reported {
        model: Some(model.to_owned()),
        input_units: field("native_tokens_prompt").and_then(decimal).and_then(Decimal::count),
        output_units: field("native_tokens_completion")
            .and_then(decimal)
            .and_then(Decimal::count),
        cost: Some(total.millionths().ok_or(Overflow)?),
        currency: Some("USD".to_owned()),
        estimated: false,
        reference: Some(reference.to_owned()),
    }))
}

/// A JSON string's text (`text()`), or `None` for any other value.
fn string(raw: &str) -> Option<String> {
    raw.starts_with('"').then(|| serde_json::from_str(raw).ok()).flatten()
}

/// A non-negative decimal: `digits` × 10^`exponent`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Decimal {
    digits: u128,
    exponent: i64,
}

/// `decimal`: a number or a string whose content is `[0-9]{1,9}([.][0-9]{1,18})?([eE][-+]?[0-9]{1,2})?`.
fn decimal(raw: &str) -> Option<Decimal> {
    let content = if raw.starts_with('"') {
        string(raw)?
    } else {
        raw.to_owned()
    };
    let (mantissa, exponent) = match content.split_once(['e', 'E']) {
        Some((m, e)) => {
            let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
            if !(1..=2).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (m.to_owned(), e.parse::<i64>().ok()?)
        }
        None => (content, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) if (1..=18).contains(&f.len()) => (w, f),
        Some(_) => return None,
        None => (mantissa.as_str(), ""),
    };
    let all_digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if !(1..=9).contains(&whole.len()) || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    Some(Decimal {
        digits: format!("{whole}{fraction}").parse().ok()?,
        exponent: exponent - i64::try_from(fraction.len()).ok()?,
    })
}

impl Decimal {
    /// `count`: a whole number below `Long.MAX_VALUE`, else `None`.
    fn count(self) -> Option<i64> {
        let (mut digits, mut exponent) = (self.digits, self.exponent);
        while digits != 0 && digits % 10 == 0 {
            digits /= 10;
            exponent += 1;
        }
        if digits == 0 {
            return Some(0);
        }
        if exponent < 0 {
            return None;
        }
        let value = 10_u128
            .checked_pow(u32::try_from(exponent).ok()?)?
            .checked_mul(digits)?;
        i64::try_from(value).ok().filter(|v| *v < i64::MAX)
    }

    /// Millionths, rounded up so a receipt never shows less than was charged; `None` past a `Long`.
    fn millionths(&self) -> Option<i64> {
        let shift = self.exponent + 6;
        let value = if shift >= 0 {
            10_u128
                .checked_pow(u32::try_from(shift).ok()?)?
                .checked_mul(self.digits)?
        } else {
            match 10_u128.checked_pow(u32::try_from(-shift).ok()?) {
                Some(unit) => self.digits / unit + u128::from(!self.digits.is_multiple_of(unit)),
                // A divisor past `u128` is larger than any digits here.
                None => u128::from(self.digits != 0),
            }
        };
        i64::try_from(value).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "synthetic/lantern-small:free";

    fn body(cost: &str, model: &str) -> Vec<u8> {
        format!(
            r#"{{"data":{{"id":"gen-1","model":"{model}","total_cost":{cost},"native_tokens_prompt":120,"native_tokens_completion":"4.0E1"}}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn a_matching_record_bills_its_cost_rounded_up() {
        let usage = record(&body("0.0000015", MODEL), "gen-1", MODEL).unwrap().unwrap();
        assert_eq!(usage.cost, Some(2));
        assert_eq!(usage.input_units, Some(120));
        assert_eq!(usage.output_units, Some(40));
        assert_eq!(usage.model.as_deref(), Some(MODEL));
        let dated = record(
            &body("\"0.25\"", "synthetic/lantern-small-20261208:free"),
            "gen-1",
            MODEL,
        )
        .unwrap();
        assert_eq!(dated.unwrap().cost, Some(250_000));
    }

    #[test]
    fn anything_else_is_no_record() {
        for (cost, model, reference) in [
            ("-1", MODEL, "gen-1"),
            ("null", MODEL, "gen-1"),
            ("1.5", "other/model:free", "gen-1"),
            ("1.5", MODEL, "gen-2"),
            ("1234567890", MODEL, "gen-1"),
            ("1.", MODEL, "gen-1"),
        ] {
            assert_eq!(record(&body(cost, model), reference, MODEL), Ok(None), "{cost} {model}");
        }
        assert_eq!(record(b"[]", "gen-1", MODEL), Ok(None));
        assert_eq!(record(br#"{"data":[]}"#, "gen-1", MODEL), Ok(None));
    }

    #[test]
    fn counts_and_costs_follow_big_decimal() {
        let d = |s: &str| decimal(s).unwrap();
        assert_eq!(d("1.50e1").count(), Some(15));
        assert_eq!(d("1.5").count(), None);
        assert_eq!(d("15.0").count(), Some(15));
        assert_eq!(d("1e99").count(), None);
        assert_eq!(d("0.000000").millionths(), Some(0));
        assert_eq!(d("999999999e99").millionths(), None);
        assert_eq!(d("1e-99").millionths(), Some(1));
        assert!(reference_shaped("gen-abc_D-9") && !reference_shaped("gen-") && !reference_shaped("gen-a.b"));
    }
}
