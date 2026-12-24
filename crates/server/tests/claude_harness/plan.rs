use wordperch_intelligence::usage;
use wordperch_intelligence_api::usage::Resting;

use super::super::*;
use super::refusals::{ran, with};

#[tokio::test]
async fn a_plan_claude_says_is_nearly_used_up_is_left_to_the_reader() {
    let now = wordperch_store::now();
    for (told, plan, resting) in [
        (json!({"status": "allowed"}), Value::Null, None),
        (
            json!({"status": "allowed_warning", "utilization": 0.52, "resetsAt": now + 60}),
            json!({"used": 52, "resetsAt": now + 60}),
            None,
        ),
        (
            json!({"status": "allowed_warning", "utilization": 0.8}),
            json!({"used": 80}),
            Some(Resting::Plan),
        ),
        (
            json!({"status": "allowed_warning", "utilization": 0.97, "resetsAt": now - 60}),
            json!({"used": 97, "resetsAt": now - 60}),
            None,
        ),
    ] {
        let frame = json!({"type": "rate_limit_event", "session_id": "s-5eedc000", "rate_limit_info": told});
        let (answered, store) = ran(&with(&frame)).await;
        assert!(answered, "{told}");
        let kept: String = store
            .read(|db| {
                Ok::<_, wordperch_store::Error>(db.query_row("SELECT provider FROM ai_task", [], |row| row.get(0))?)
            })
            .unwrap();
        let kept: Value = serde_json::from_str(&kept).unwrap();
        assert_eq!(kept["plan"], plan, "{told}");
        let rests = store.read(|db| usage::resting::<Domains>(db, "ann", now)).unwrap();
        assert_eq!(rests, resting, "{told}");
    }
}
