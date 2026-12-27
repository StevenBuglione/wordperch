#![cfg(test)]

mod common;

use std::collections::BTreeSet;

use wordperch_store::{Connection, holds_sealed_data, migrations, sealed_columns};

const UNSEALED: [(&str, &str); 52] = [
    ("account_invitation", "verifier"),
    ("account_session", "verifier"),
    ("admin_approval", "verifier"),
    ("admin_session", "verifier"),
    ("admin_session_device", "device"),
    ("admin_session_device", "verifier"),
    ("admin_trusted_device", "secret_verifier"),
    ("admin_trusted_device", "verifier"),
    ("ai_message_search_data", "block"),
    ("ai_message_search_docsize", "sz"),
    ("api_key", "verifier"),
    ("bootstrap_challenge", "verifier"),
    ("catalog_search_data", "block"),
    ("catalog_search_docsize", "sz"),
    ("checkpoint_recovery", "verifier"),
    ("cover_check", "digest"),
    ("cover_check", "print"),
    ("display_device", "resting"),
    ("display_device", "verifier"),
    ("display_pairing", "code_digest"),
    ("display_pairing", "proof_digest"),
    ("display_reader_session", "owner_session"),
    ("legacy_bookmark_receipt", "review"),
    ("legacy_note_receipt", "review"),
    ("library_replacement_review", "owner_session"),
    ("note_search_fts_data", "block"),
    ("note_search_fts_docsize", "sz"),
    ("notebook_block_search_data", "block"),
    ("notebook_block_search_docsize", "sz"),
    ("notebook_page_search_data", "block"),
    ("notebook_page_search_docsize", "sz"),
    ("oidc_pending", "binding_verifier"),
    ("oidc_pending", "state_verifier"),
    ("oidc_sign_in", "owner_session"),
    ("oidc_sign_in", "reader_session"),
    ("own_cover", "picture"),
    ("person_portrait", "large"),
    ("person_portrait", "small"),
    ("plugin_registry_key", "public_key"),
    ("push_device", "session_verifier"),
    ("reader_account", "recovery_verifier"),
    ("reader_font", "data"),
    ("reader_invitation", "token_verifier"),
    ("reader_passkey", "credential_id"),
    ("reader_session", "verifier"),
    ("reading_app_password", "verifier"),
    ("reading_evidence_writer", "session_verifier"),
    ("session_device", "verifier"),
    ("shared_reading", "owner_session"),
    ("signed_out_session", "verifier"),
    ("study_prompt_job", "owner_session"),
    ("voice_bookmark_turn", "owner_session"),
];

fn database() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let file = common::migrated(dir.path(), migrations().len());
    let db = Connection::open(file).unwrap();
    db.execute_batch("PRAGMA foreign_keys=OFF; PRAGMA ignore_check_constraints=ON;")
        .unwrap();
    (dir, db)
}

#[test]
fn a_new_database_holds_nothing_sealed() {
    let (_dir, db) = database();
    assert!(!holds_sealed_data(&db).unwrap());
}

#[test]
fn anything_sealed_is_found() {
    for sealed in [
        "INSERT INTO reader_vault_key VALUES('r',X'01',0)",
        "INSERT INTO reader_vault_key_before VALUES('r',X'01',0)",
        "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,created_at,updated_at)
         VALUES('h','r','library','kavita','api_key',X'01',0,0)",
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,key_in_vault)
         VALUES('r','c','1','Ann',X'01',1,0)",
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
         VALUES('c','k','Shelf','kavita',1,X'01',0)",
        "INSERT INTO oidc_sign_in(id,issuer,subject,role,refresh_ciphertext,signed_in_at,checked_at)
         VALUES('s','i','u','reader',X'01',0,0)",
        "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES('speech.key',X'01',0)",
        "INSERT INTO automation(id,principal_id,target,label,events,config,created_at,updated_at,secret)
         VALUES('a','r','webhook','Hook','[]','{}',0,0,X'01')",
        "INSERT INTO telemetry_collector VALUES(1,'https://collector.example.com',X'01',0)",
        "INSERT INTO server_setting(name,value) VALUES('push.vapid.private','AQ==')",
        "INSERT INTO backup_storage(singleton,address,bucket,region,key_id,secret) VALUES(1,'a','b','r','k',X'01')",
        "INSERT INTO backup_storage_former(set_id,set_key,since) VALUES('s',X'01',0)",
    ] {
        let (_dir, db) = database();
        db.execute(sealed, []).unwrap();
        assert!(holds_sealed_data(&db).unwrap(), "{sealed}");
    }
}

#[test]
fn what_is_stored_unsealed_is_not_mistaken_for_it() {
    let (_dir, db) = database();
    for plain in [
        "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES('r','Ann',randomblob(32),1,1)",
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
         VALUES('c','k','Shelf','folder',1,X'',0)",
        "INSERT INTO oidc_sign_in(id,issuer,subject,role,signed_in_at,checked_at) VALUES('s','i','u','reader',0,0)",
        "INSERT INTO telemetry_collector VALUES(1,'https://collector.example.com',NULL,0)",
        "INSERT INTO server_setting(name,value) VALUES('push.vapid.public','AQ==')",
    ] {
        db.execute(plain, []).unwrap();
    }
    assert!(!holds_sealed_data(&db).unwrap());
}

#[test]
fn every_binary_column_is_known_to_be_sealed_or_not() {
    let (_dir, db) = database();
    let mut query = db
        .prepare(
            "SELECT t.name, c.name FROM sqlite_schema t JOIN pragma_table_info(t.name) c
             WHERE t.type='table' AND c.type='BLOB'",
        )
        .unwrap();
    let binary: BTreeSet<(String, String)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let known: BTreeSet<(String, String)> = sealed_columns()
        .chain(UNSEALED)
        .map(|(table, column)| (table.to_owned(), column.to_owned()))
        .collect();
    let unknown: Vec<_> = binary.difference(&known).collect();
    assert!(
        unknown.is_empty(),
        "say in sealed.rs or UNSEALED whether the installation key seals these: {unknown:?}"
    );
}
