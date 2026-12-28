use super::{Trip, Written, asked, open};

const BEFORE_LANGUAGES: u64 = 159;
const DEVICES: &str = "SELECT device_id, device_name FROM push_device WHERE device_id LIKE 'told-%' ORDER BY 1";

fn left_out_with(languages: &[(&str, &str)]) -> (Vec<String>, String) {
    let trip = Trip::new(BEFORE_LANGUAGES, Written::SetUp).upgraded();
    let live = open(&trip.at("live"));
    for (device, language) in languages {
        live.execute_batch(&format!(
            "INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,
                 created_at,updated_at,language)
             VALUES('alice','told-{device}',x'01','{device}','webpush','https://push.invalid/{device}',1,1,1,{language})"
        ))
        .unwrap();
    }
    drop(live);
    let brought = trip.back().writes.unwrap();
    (brought.left_out, asked(&open(&trip.at("ready")), DEVICES))
}

#[test]
fn devices_that_go_back_to_english_are_named_with_what_brings_their_language_back() {
    let (left_out, devices) = left_out_with(&[("phone", "'es'"), ("tablet", "'en'"), ("unasked", "NULL")]);
    assert_eq!(
        left_out,
        [
            "the language of notifications: this version sends them in English. After the next update, close and open the app on these devices to have its language again (1)"
        ]
    );
    assert_eq!(devices, "told-phone|phone\ntold-tablet|tablet\ntold-unasked|unasked");
}

#[test]
fn nothing_is_said_when_every_notification_was_in_english() {
    let (left_out, devices) = left_out_with(&[("tablet", "'en'"), ("unasked", "NULL")]);
    assert_eq!(left_out, Vec::<String>::new());
    assert_eq!(devices, "told-tablet|tablet\ntold-unasked|unasked");
}
