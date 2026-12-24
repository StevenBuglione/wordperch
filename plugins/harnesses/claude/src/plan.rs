use std::cell::Cell;

use serde_json::Value;

use bindings::exports::wordperch::plugin::plan::{Allowance, Guest};

mod bindings {
    wit_bindgen::generate!({
        world: "harness-plan",
        path: "../../wit",
        default_bindings_module: "crate::plan::bindings",
        additional_derives: [PartialEq, Eq],
    });
}

thread_local! {
    static FULLEST: Cell<Option<Allowance>> = const { Cell::new(None) };
}

struct Plan;

impl Guest for Plan {
    fn reported() -> Option<Allowance> {
        FULLEST.get()
    }
}

#[cfg(target_arch = "wasm32")]
#[expect(unsafe_code, reason = "wit-bindgen generates this code")]
mod component {
    use super::{Plan, bindings};

    bindings::export!(Plan with_types_in bindings);
}

fn allowance(limit: &Value) -> Option<Allowance> {
    let share = limit.get("utilization")?.as_f64().filter(|share| *share >= 0.0)?;
    let used = (0..=100_u8)
        .rev()
        .find(|percent| f64::from(*percent) <= share * 100.0 + 0.001);
    Some(Allowance {
        used: used.unwrap_or_default(),
        resets_at: limit.get("resetsAt").and_then(Value::as_i64),
    })
}

fn fullest(told: &Value) -> Option<Allowance> {
    let windows = told.get("unifiedWindows").and_then(Value::as_object);
    let windows = windows.into_iter().flat_map(|windows| windows.values());
    windows
        .chain([told])
        .filter_map(allowance)
        .max_by_key(|allowance| allowance.used)
}

pub(crate) fn heard(told: &Value) {
    if let Some(said) = fullest(told) {
        FULLEST.set(Some(said));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Allowance, Guest, Plan, heard};

    #[test]
    fn the_fullest_limit_the_program_last_named_is_reported() {
        assert_eq!(Plan::reported(), None);
        heard(&json!({"status": "allowed"}));
        assert_eq!(Plan::reported(), None, "it said nothing about how much is used");
        heard(&json!({"status": "allowed_warning", "utilization": 0.52, "resetsAt": 1_800_000_000_i64}));
        let weekly = Allowance {
            used: 52,
            resets_at: Some(1_800_000_000),
        };
        assert_eq!(Plan::reported(), Some(weekly));
        heard(&json!({"status": "allowed"}));
        assert_eq!(Plan::reported(), Some(weekly), "saying nothing changes nothing");
        heard(&json!({"utilization": 0.1, "unifiedWindows": {
            "five_hour": {"utilization": 0.29, "resetsAt": 5}, "seven_day": {"utilization": 0.83, "resetsAt": 7}}}));
        assert_eq!(
            Plan::reported(),
            Some(Allowance {
                used: 83,
                resets_at: Some(7)
            })
        );
        for (share, used) in [(json!(1), 100), (json!(1.4), 100), (json!(0), 0)] {
            heard(&json!({"utilization": share}));
            assert_eq!(Plan::reported(), Some(Allowance { used, resets_at: None }));
        }
        for unreadable in [json!(-1), json!("0.9"), json!(null)] {
            heard(&json!({"utilization": unreadable}));
            assert_eq!(
                Plan::reported(),
                Some(Allowance {
                    used: 0,
                    resets_at: None
                })
            );
        }
    }
}
