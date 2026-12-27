use wordperch_jobs::backup;
use wordperch_store::{Migrator, migrations};

use super::*;

const FIRST: &str = "The sun sets at the airport.";
const SECOND: &str = "A different color of paper.";
const THIRD: &str = "Some more words for later on.";

#[test]
fn a_restore_keeps_keys_revoked_and_names_whose_password_went_back() {
    let server = Server::claimed();
    let token = format!("wpk_{}", "A".repeat(43));
    let leaked = format!("wpk_{}", "B".repeat(43));
    server.sql(&format!(
        "INSERT INTO api_key(id,kind,label,hint,verifier,scopes,created_at)
           VALUES('k1','script','Mine','',x'{}','admin',1),('k2','script','Leaked','',x'{}','admin',1);
         INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
           VALUES('ann','ann','then',randomblob(32),1,1);",
        digest(&token),
        digest(&leaked)
    ));
    let with = |key: &str, path: &str| {
        let bearer = format!("authorization: Bearer {key}\r\n");
        server.send("GET", path, &bearer, None, None).unwrap()
    };
    let backup = server.back_up();
    let check = format!("admin/backups/{backup}");
    assert_eq!(
        server.as_owner("GET", &check).body,
        json!({"passwords": [], "passkeys": []})
    );
    assert_eq!(with(&leaked, "admin/backups").status, 200);

    server.sql(
        "UPDATE api_key SET revoked_at=2 WHERE id='k2';
         UPDATE reader_account SET password_hash='now',recovery_verifier=randomblob(32);",
    );
    let from_a_browser = server.send("GET", &check, "", Some(&server.owner), None).unwrap();
    assert_eq!(from_a_browser.body, json!({"passwords": ["Ann"], "passkeys": []}));
    assert_eq!(server.as_owner("GET", "admin/backups/another").status, 404);
    let unsigned = server.ask("GET", &check, None, None);
    assert_eq!(
        (unsigned.status, &unsigned.body["code"]),
        (403, &json!("owner_required"))
    );
    let keyed = with(&token, &check);
    assert_eq!((keyed.status, &keyed.body["code"]), (403, &json!("api_key_scope")));

    let ended = server.restore(&backup);
    assert_eq!(
        (&ended["state"], &ended["accessKept"], &ended["passwords"]),
        (&json!("done"), &json!(true), &json!(["Ann"]))
    );
    assert_eq!(with(&leaked, "admin/backups").status, 401);
    let seen = with(&token, "admin/backups");
    let restore = &seen.body["restore"];
    assert_eq!(
        (seen.status, &restore["passwords"], &restore["passkeys"]),
        (200, &Value::Null, &Value::Null)
    );
}

impl Server {
    fn has_a_backup_from_before_readers_limited_tvs(&self) -> String {
        let (before, assets) = (self.root.join("before"), self.root.join("assets"));
        fs::create_dir(&before).unwrap();
        let known = migrations()
            .iter()
            .find(|migration| migration.version.as_str() == "145")
            .unwrap();
        Migrator::new(&before, &assets).target(&known.version).run().unwrap();
        let before = before.join(DATABASE_FILE);
        Connection::open(&before)
            .unwrap()
            .execute_batch(
                "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'http://127.0.0.1:1');
                 INSERT INTO library_active_source(singleton,connection_id) VALUES(1,'c1');
                 INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                   VALUES('ann','c1','1','Ann',x'01',1);",
            )
            .unwrap();
        let plan = backup::Plan {
            directory: &self.backups(),
            assets: &assets,
            origin: backup::Origin::Manual,
            keep: None,
        };
        let made = backup::run(&wordperch_store::Store::open(before).unwrap(), plan, &mut |_, _| true).unwrap();
        assert_eq!(made.schema, 145);
        self.newest("manual")
    }
}

#[test]
fn a_restore_keeps_what_each_tv_may_do_even_from_a_backup_that_does_not_know_it() {
    let server = Server::claimed();
    let before = server.has_a_backup_from_before_readers_limited_tvs();
    server.sql(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,own_ai)
           VALUES('tv-no','ann','Den','no',9999999999,0),('tv-plans','ann','Hall','plans',9999999999,2),
                 ('tv-all','ann','Loft','all',9999999999,1)",
    );
    let ended = server.restore(&before);
    assert_eq!(
        (&ended["state"], &ended["accessKept"]),
        (&json!("done"), &json!(true)),
        "{ended}"
    );
    assert_eq!(
        server.list("SELECT id||' '||own_ai FROM display_device ORDER BY id"),
        ["tv-all 1", "tv-no 0", "tv-plans 2"]
    );
}

#[test]
fn someone_whose_passkey_stays_removed_can_still_sign_in_and_recover() {
    let server = Server::claimed();
    let post = |path: &str, body: Value| server.ask("POST", path, None, Some(&body));
    let invited = server
        .send(
            "POST",
            "admin/account-invitations",
            &format!("origin: http://127.0.0.1:{}\r\n", server.port),
            Some(&server.owner),
            Some(&json!({"username": "eve"})),
        )
        .unwrap();
    assert_eq!(invited.status, 200, "{}", invited.body);
    let joined = post(
        "auth/enroll",
        json!({"username": "eve", "password": FIRST, "invitation": invited.body["code"]}),
    );
    let code = joined.body["recoveryCode"].clone();
    server.sql(
        "INSERT INTO reader_passkey(credential_id,principal_id,origin,record,added_at)
           SELECT x'e1',principal_id,'https://reader.example.test','{}',1 FROM reader_account WHERE username='eve'",
    );
    let backup = server.back_up();
    let recover = |password: &str, code: &Value| {
        post(
            "auth/recover",
            json!({"username": "eve", "password": password, "recoveryCode": code}),
        )
    };
    assert_eq!(recover(SECOND, &code).status, 200);

    let foreseen = server.as_owner("GET", &format!("admin/backups/{backup}")).body;
    assert_eq!(foreseen["passkeys"].as_array().unwrap().len(), 1);
    assert_eq!(foreseen["passkeys"], foreseen["passwords"]);
    let ended = server.restore(&backup);
    assert_eq!(
        (&ended["accessKept"], &ended["passkeys"]),
        (&json!(true), &foreseen["passkeys"])
    );
    assert_eq!(
        server.list("SELECT hex(credential_id) FROM reader_passkey"),
        Vec::<String>::new()
    );

    let sign_in = |password: &str| post("auth/wordperch", json!({"username": "eve", "password": password})).status;
    assert_eq!((sign_in(FIRST), sign_in(SECOND)), (200, 401));
    assert_eq!(recover(THIRD, &code).status, 200);
    assert_eq!(sign_in(THIRD), 200);
    assert_eq!(
        server.as_owner("GET", "admin/backups").status,
        200,
        "the owner is still signed in"
    );
}

#[test]
fn a_backup_from_before_accounts_restores_and_its_readers_get_in() {
    let server = Server::claimed();
    let old = "s".repeat(43);
    server.sql(&format!(
        "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(x'{}','ann',4102444800);",
        digest(&old)
    ));
    let me = |token: &str| server.ask("GET", "me", Some(&format!("wordperch-reader={token}")), None);
    let before = me(&old);
    assert_eq!(
        (before.status, &before.body["id"], &before.body["finishAccount"]),
        (200, &json!("ann"), &json!(true))
    );
    let backup = server.back_up();
    let made = server
        .send(
            "POST",
            "me/account",
            &format!("origin: http://127.0.0.1:{}\r\n", server.port),
            Some(&format!("wordperch-reader={old}")),
            Some(&json!({"username": "ann", "password": FIRST})),
        )
        .unwrap();
    assert_eq!(made.status, 200, "{}", made.body);
    assert_eq!(me(&old).body["finishAccount"], Value::Null);
    server.restore(&backup);

    let post = |path: &str, body: Value| server.ask("POST", path, None, Some(&body));
    assert_eq!(
        post("auth/wordperch", json!({"username": "ann", "password": FIRST})).status,
        401
    );
    let older = post("auth/kavita", json!({"key": "synthetic-reader"}));
    assert_eq!((older.status, &older.body["code"]), (410, &json!("not_in_this_app")));
    let methods = server.ask("GET", "auth/methods", None, None).body;
    assert_eq!(
        (&methods["wordPerch"], &methods["kavita"]),
        (&json!(true), &json!(true)),
        "an older app offers the form whose answer sends ann to the web page"
    );
    let invited = server
        .send(
            "POST",
            "admin/account-invitations",
            &format!("origin: http://127.0.0.1:{}\r\n", server.port),
            Some(&server.owner),
            Some(&json!({"username": "ann", "readerId": "ann"})),
        )
        .unwrap();
    assert_eq!(invited.status, 200, "{}", invited.body);
    let joined = post(
        "auth/enroll",
        json!({"username": "ann", "password": SECOND, "invitation": invited.body["code"]}),
    );
    assert_eq!(joined.status, 200, "{}", joined.body);
    assert_eq!(
        server.list("SELECT principal_id FROM reader_account WHERE username='ann'"),
        vec!["ann".to_owned()]
    );
}
