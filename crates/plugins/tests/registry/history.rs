use serde_json::json;
use wordperch_testkit::registry::Signing;

use super::channel::UNSIGNED;
use super::signed::{Ask, Draft, channels_seen, refusal};
use super::{World, world};

fn revision(serial: u64) -> Draft {
    Draft::channel(match serial {
        2 => |c| c["serial"] = json!(2),
        3 => |_| {},
        4 => |c| c["serial"] = json!(4),
        _ => |c| c["serial"] = json!(9),
    })
}

#[tokio::test]
async fn the_server_remembers_the_newest_channel_it_accepted() {
    let conflict = "A previous check found a newer or conflicting channel revision.";
    let w = world(Vec::new());
    let ask = Ask::of(&w);
    let check = async |draft: Draft| {
        draft.publish(&w);
        ask.verify(&w).await
    };
    check(revision(3)).await.unwrap();
    check(revision(3)).await.unwrap();
    assert_eq!(refusal(check(revision(2)).await), conflict);
    let replaced = Draft::channel(|c| c["expiresAt"] = json!(super::NOW + 999));
    assert_eq!(refusal(check(replaced).await), conflict);
    let broken = revision(9).offering(|offer| offer.release.signing = Signing::Foreign);
    assert_eq!(refusal(check(broken).await), UNSIGNED);
    check(revision(4)).await.unwrap();
    assert_eq!(refusal(check(revision(3)).await), conflict);
    assert_eq!(channels_seen(&w), 1);
}

fn change_settings(w: &World, sql: &str) {
    w.store
        .write(|db| db.execute_batch(sql).map_err(wordperch_store::StoreError::from))
        .unwrap();
}

#[tokio::test]
async fn a_lost_or_damaged_memory_refuses_instead_of_starting_over() {
    let w = world(Vec::new());
    let ask = Ask::of(&w);
    Draft::good().publish(&w);
    ask.verify(&w).await.unwrap();
    change_settings(
        &w,
        "UPDATE server_setting SET value='3' WHERE name LIKE 'plugin.channel.%'",
    );
    assert_eq!(refusal(ask.verify(&w).await), "The channel record is unreadable.");
    change_settings(&w, "ALTER TABLE server_setting RENAME TO lost");
    let failure = ask.verify(&w).await.unwrap_err();
    assert_eq!((failure.code, failure.status), ("storage_unavailable", 503));
}
