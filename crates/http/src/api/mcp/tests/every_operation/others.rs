use super::*;

const MARKS: [&str; 3] = ["Zephyrine", "40404", "bobs-"];
const BOBS: &str = "
    INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
        SELECT 'bobs-note-1','r2',series_id,'e1','one',8,19,'Zephyrine quote','Zephyrine note',1,1 FROM reading_edition;
    INSERT INTO reader_bookmark(id,principal_id,book_id,edition_id,href,utf16_offset,excerpt,created_at)
        SELECT 'bobs-mark-1','r2',series_id,'e1','one',8,'Zephyrine mark',1 FROM reading_edition;
    INSERT INTO note_draft(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at)
        SELECT 'bobs-draft-1','r2',series_id,'e1','one',8,19,'Zephyrine quote','Zephyrine draft',1 FROM reading_edition;
    INSERT INTO reader_shelf(id,principal_id,kind,name,position,created_at,updated_at)
        VALUES('bobs-shelf-1','r2','collection','Zephyrine shelf',1,1,1);
    INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('r2','e1','two',40404,3);
    INSERT INTO ai_task(id,principal_id,kind,status,origin,title,thread_id,started_at)
        VALUES('bobs-task-1','r2','ask','done','reader','Zephyrine task','t3',1);
    UPDATE ai_thread SET title='Zephyrine chat',last_line='Zephyrine line' WHERE id='t3';
    UPDATE ai_message SET parts=replace(parts,'Private','Zephyrine'),text='Zephyrine' WHERE thread_id='t3';
    INSERT INTO voice_action(id,principal_id,book_id,kind,target_id,made,saved_at,undo_until)
        SELECT 'bobs-voice-1','r2',series_id,'note','bobs-note-1',1,1,9999999999 FROM reading_edition;
    INSERT INTO api_key(id,principal_id,kind,label,hint,verifier,scopes,created_at,expires_at)
        VALUES('bobs-key-1','r2','script','Zephyrine key','zzzz',zeroblob(32),'library:read',1,9999999999);
    INSERT INTO notebook_page(id,principal_id,book_id,kind,author,title,title_by,title_revision,title_change,layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
        SELECT 'bobs-page-1','r2',series_id,'page','reader','Zephyrine page','reader',1,'bobs-change-1','plain','reader','bobs-change-1',1,1,1,'bobs-change-1'
        FROM reading_edition;
    INSERT INTO notebook_block(page_id,id,sort,kind,text,author,revision,content_change,order_change)
        VALUES('bobs-page-1','bobs-block-1','a','text','Zephyrine words','reader',1,'bobs-change-1','bobs-change-1');
    INSERT INTO notebook_change(id,principal_id,operation,request,origin,summary,did,created_at)
        VALUES('bobs-change-1','r2','bobs-operation-1','digest','reader','Zephyrine change','{}',1);
    INSERT INTO notebook_change_page(change_id,page_id,position,revision,before) VALUES('bobs-change-1','bobs-page-1',0,1,'{}');
    INSERT INTO notebook_rule(id,principal_id,words,author,sort,created_at,updated_at)
        VALUES('bobs-rule-1','r2','Zephyrine rule','reader',1,1,1);";
const KEPT: [&str; 13] = [
    "SELECT group_concat(id||words||sort) FROM notebook_rule WHERE principal_id='r2'",
    "SELECT group_concat(id||quote||body||revision||updated_at) FROM reader_note WHERE principal_id='r2'",
    "SELECT group_concat(id||excerpt||utf16_offset) FROM reader_bookmark WHERE principal_id='r2'",
    "SELECT group_concat(id||body) FROM note_draft WHERE principal_id='r2'",
    "SELECT group_concat(id||name||shared||home||updated_at) FROM reader_shelf WHERE principal_id='r2'",
    "SELECT group_concat(href||utf16_offset||revision) FROM reading_checkpoint WHERE principal_id='r2'",
    "SELECT group_concat(id||title||pinned||archived||updated_at) FROM ai_thread WHERE principal_id='r2'",
    "SELECT group_concat(id||parts) FROM ai_message WHERE principal_id='r2'",
    "SELECT group_concat(id||status||title) FROM ai_task WHERE principal_id='r2'",
    "SELECT group_concat(id||label||coalesce(revoked_at,'live')) FROM api_key WHERE principal_id='r2'",
    "SELECT group_concat(id||title||revision||updated_at||coalesce(deleted_at,'kept')) FROM notebook_page WHERE principal_id='r2'",
    "SELECT group_concat(id||text||revision) FROM notebook_block WHERE page_id='bobs-page-1'",
    "SELECT group_concat(id||coalesce(undone_at,'stands')) FROM notebook_change WHERE principal_id='r2'",
];

fn two_readers() -> World {
    let world = standing_world(named("admin-open"));
    world.db.execute_batch(BOBS).unwrap();
    world
}

fn bobs(world: &World) -> Vec<String> {
    KEPT.iter()
        .map(|sql| world.db.query_row(sql, [], |row| row.get(0)).unwrap())
        .collect()
}

fn aimed(path: &str) -> String {
    let own = [
        ("/me/shelves/", "bobs-shelf-1"),
        ("/me/ai/tasks/", "bobs-task-1"),
        ("/me/ai/threads/", "t3"),
        ("/me/keys/", "bobs-key-1"),
        ("/me/voice/actions/", "bobs-voice-1"),
    ];
    let id = own.iter().find(|(place, _)| path.contains(place)).map(|(_, id)| *id);
    let path = path
        .replace("{note}", "bobs-note-1")
        .replace("{bookmark}", "bobs-mark-1")
        .replace("{draft}", "bobs-draft-1")
        .replace("{page}", "bobs-page-1")
        .replace("{change}", "bobs-change-1")
        .replace("{rule}", "bobs-rule-1");
    filled(&id.map_or_else(|| path.clone(), |id| path.replace("{id}", id)))
}

async fn asked(world: &World, method: &str, path: &str, body: &Value) -> (u16, String) {
    sent(world, method, path, &WITH_ADMINISTRATION, body).await
}

fn reached(paths: &[&'static PathItem]) -> Vec<String> {
    let runtime = runtime();
    let mut world = two_readers();
    let before = bobs(&world);
    let mut found = Vec::new();
    for item in paths {
        for operation in item.operations {
            let reads = matches!(operation.method, Verb::Get);
            if administers(operation) && !reads {
                continue;
            }
            let method = operation.method.key().to_uppercase();
            let (status, body) = runtime.block_on(asked(&world, &method, &aimed(item.path), &json!({})));
            found.extend(
                MARKS
                    .iter()
                    .filter(|mark| body.contains(**mark))
                    .map(|mark| format!("{} {} tells {mark}", operation.id, item.path)),
            );
            if bobs(&world) != before {
                found.push(format!("{} {} changed something: {status}", operation.id, item.path));
            }
            if !reads && status < 400 {
                world = two_readers();
            }
        }
    }
    finish(runtime, world);
    found
}

#[test]
fn an_admin_with_administration_open_reaches_nothing_of_another_persons() {
    let found = in_parts(reached).concat();
    assert!(found.is_empty(), "{found:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_admin_changes_nothing_of_another_persons_with_a_whole_request() {
    let world = two_readers();
    let before = bobs(&world);
    for (method, path, body) in [
        ("PATCH", "/api/v2/notes/bobs-note-1", json!({ "body": "mine" })),
        ("PUT", "/api/v2/me/shelves/bobs-shelf-1", json!({ "name": "Mine" })),
        ("PATCH", "/api/v2/me/ai/threads/t3", json!({ "title": "Mine" })),
        ("GET", "/api/v2/me/ai/threads/t3", Value::Null),
        ("DELETE", "/api/v2/me/ai/threads/t3", Value::Null),
        ("DELETE", "/api/v2/notes/bobs-note-1", Value::Null),
        ("DELETE", "/api/v2/me/keys/bobs-key-1", Value::Null),
        ("GET", "/api/v2/me/notebook/pages/bobs-page-1", Value::Null),
        ("GET", "/api/v2/me/notebook/pages/bobs-page-1/changes", Value::Null),
        ("GET", "/api/v2/me/notebook/pages/bobs-page-1/markdown", Value::Null),
        (
            "POST",
            "/api/v2/me/notebook/pages/bobs-page-1/changes",
            json!({
                "operationId": "anns-operation-1", "revision": 1,
                "operations": [{ "type": "change", "block": "bobs-block-1", "text": "mine" }]
            }),
        ),
        ("POST", "/api/v2/me/notebook/changes/bobs-change-1/undo", Value::Null),
        ("DELETE", "/api/v2/me/notebook/pairs/bobs-pair-1", Value::Null),
        ("DELETE", "/api/v2/me/notebook/pages/bobs-page-1", Value::Null),
        (
            "PUT",
            "/api/v2/me/notebook/way/rules/bobs-rule-1",
            json!({ "words": "mine" }),
        ),
        ("DELETE", "/api/v2/me/notebook/way/rules/bobs-rule-1", Value::Null),
    ] {
        let (status, said) = asked(&world, method, path, &body).await;
        assert!(
            (400..500).contains(&status) || status == 204,
            "{method} {path}: {status} {said}"
        );
        assert!(MARKS.iter().all(|mark| !said.contains(mark)), "{method} {path}: {said}");
        assert_eq!(bobs(&world), before, "{method} {path}: {status}");
    }
}
