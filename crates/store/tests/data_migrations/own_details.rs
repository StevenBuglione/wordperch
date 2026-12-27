use rusqlite::types::Value;

use super::{i, rows, sound, t, upgraded};

const OWN_AT_V146: &str = "INSERT INTO library_connection(id, base_url) VALUES('kavita', 'https://library.test');
    INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
        VALUES('ann','kavita',1,'Ann',X'00',1),('ben','kavita',2,'Ben',X'00',0),('gone','kavita',3,'Gone',X'00',1);
    INSERT INTO library_series(id) VALUES('lantern'),('key'),('ledger');
    INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
        VALUES('lantern','lantern','kavita','10','101','origin',1),('key','key','kavita','10','102','origin',1),
            ('ledger','ledger','kavita','12','121','origin',1);
    INSERT INTO own_detail(copy_id,field,value,edited_by,edited_at) VALUES
        ('ledger','title','\"An Older Ledger\"','ann',1700000003),
        ('lantern','title','\"The Lamp\"','ann',1700000001),
        ('lantern','authors','[\"Mara Quill\",\"Tom Reed\"]','ben',1700000002),
        ('lantern','description','null','gone',1700000005),
        ('key','date','\"1999\"','gone',1700000004),
        ('key','language','\"cs\"',NULL,1700000006);
    INSERT INTO found_detail(copy_id,fields) VALUES('lantern','{\"title\":\"The Lantern\"}'),('key','{}'),('ledger','{}');
    DELETE FROM library_reader WHERE id='gone';";

#[test]
fn every_change_to_a_librarys_book_is_kept_when_its_series_can_be_changed_too() {
    let (_dir, db) = upgraded("146", OWN_AT_V146);
    let changes = "SELECT copy_id,field,value,edited_by,edited_at FROM own_detail ORDER BY edited_at";
    let nobody = Value::Null;
    assert_eq!(
        rows(&db, changes),
        [
            [t("lantern"), t("title"), t("\"The Lamp\""), t("ann"), i(1_700_000_001)],
            [
                t("lantern"),
                t("authors"),
                t("[\"Mara Quill\",\"Tom Reed\"]"),
                t("ben"),
                i(1_700_000_002)
            ],
            [
                t("ledger"),
                t("title"),
                t("\"An Older Ledger\""),
                t("ann"),
                i(1_700_000_003)
            ],
            [t("key"), t("date"), t("\"1999\""), nobody.clone(), i(1_700_000_004)],
            [
                t("lantern"),
                t("description"),
                t("null"),
                nobody.clone(),
                i(1_700_000_005)
            ],
            [t("key"), t("language"), t("\"cs\""), nobody, i(1_700_000_006)],
        ]
    );
    assert_eq!(rows(&db, "SELECT count(*) FROM found_detail"), [[i(3)]]);
    sound(&db);

    let change = "INSERT INTO own_detail VALUES('key',?,'2.5','ann',1700000007)";
    for field in ["series", "number"] {
        db.execute(change, [field]).unwrap();
    }
    db.execute(change, ["publisher"]).unwrap_err();
    db.execute("DELETE FROM library_reader WHERE id='ben'", []).unwrap();
    let authors = "SELECT edited_by FROM own_detail WHERE field='authors'";
    assert_eq!(rows(&db, authors), [[Value::Null]], "who leaves is still forgotten");
    db.execute("DELETE FROM library_copy WHERE id='lantern'", []).unwrap();
    let left = "SELECT count(*) FROM own_detail WHERE copy_id='lantern'";
    assert_eq!(rows(&db, left), [[i(0)]]);
    sound(&db);
}
