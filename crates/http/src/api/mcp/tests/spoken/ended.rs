use super::*;

#[tokio::test]
async fn a_call_ends_when_ai_is_turned_off_for_its_reader() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    spoken.reader_says("Who rings the bell?").await;
    spoken
        .world
        .db
        .execute_batch(
            "INSERT INTO reader_permission(principal_id,updated_at) VALUES('r1',1) ON CONFLICT DO NOTHING;
             UPDATE reader_permission SET intelligence=0 WHERE principal_id='r1';",
        )
        .unwrap();
    let dropped = spoken.until("dropped").await.pop().unwrap();
    assert_eq!(
        (&dropped["code"], &dropped["reason"]),
        (&json!("permission_denied"), &json!(voice::AI_OFF))
    );
    let ended = spoken.until("ended").await.pop().unwrap();
    assert_eq!(ended["reason"], "dropped");
    let problem: String = spoken
        .world
        .db
        .query_row("SELECT problem FROM ai_task WHERE kind='talk'", [], |row| row.get(0))
        .unwrap();
    assert_eq!(problem, "permission_denied");
}
