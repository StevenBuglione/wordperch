pub(crate) const HELPED: &[(u64, &[&str])] = &[
    (
        super::HELPERS,
        &[
            r#"INSERT INTO helper VALUES('helper-1','alice','sunday-pick','Sunday pick','moon','{"format":1}','{"evening":{"number":180}}',1,'on',1,1,'request-2',1700008000,1700008000)"#,
            r#"INSERT INTO helper_version VALUES('helper-1','alice',1,'{"format":1}','{"evening":{"number":180}}',1700008000)"#,
            "INSERT INTO helper_due VALUES('helper-1','alice','pick',0,1700400000,19679,1700400000)",
            r#"INSERT INTO helper_row VALUES('helper-1','alice','picks',0,'harbor','{"values":{"book":{"book":"harbor"}},"reached":[]}')"#,
            "INSERT INTO helper_run VALUES('run-1','helper-1','alice',1,'pick','time','time:pick:0:1700008100',19672,1700008100,12,'done','Today: Harbor.',1,'harbor',NULL)",
            r#"INSERT INTO helper_run_row VALUES('run-1','alice',0,'picks','harbor',NULL,'{"values":{"book":{"book":"harbor"}},"reached":[]}')"#,
            "INSERT INTO helper_reader VALUES('alice','America/New_York','en',240,1700008200,0)",
            "INSERT INTO helper_server VALUES(1,0)",
        ],
    ),
    (
        super::HELPER_EVENTS,
        &[
            "INSERT INTO helper_waits VALUES('helper-1','alice','next','book.finished')",
            "INSERT INTO helper_event VALUES(1,'helper-1','alice','next','book.finished','harbor@1700008000','harbor',1700008000,1700008000)",
            "INSERT INTO helper_run_shelf VALUES('run-1','alice','shelf-aaaaaaaaaaaaaaaa','harbor')",
        ],
    ),
    (
        super::NEWS_IN_EVERY_LANGUAGE,
        &[
            r#"UPDATE reader_inbox_item SET facts='{"replied":{"about":"idea","reply":"Noted."}}' WHERE id='inbox-1'"#,
            "UPDATE push_device SET language='es' WHERE device_id='device-1'",
        ],
    ),
];
