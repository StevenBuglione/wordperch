use super::*;

const PLUGINS: &str = "INSERT INTO plugin_storage VALUES
    ('kit','reader/owner/list','kept for the owner',1),
    ('own','reader/owner/list','kept for the owner',1),
    ('own','reader/ann/list','kept for ann',1);";

fn admins(install: &Install) -> Vec<String> {
    install.list("SELECT principal_id FROM admin_account ORDER BY 1")
}

fn kept_for(install: &Install, reader: &str) -> Vec<String> {
    install.list(&format!(
        "SELECT plugin_id||': '||value FROM plugin_storage WHERE key='reader/{reader}/list' ORDER BY 1"
    ))
}

fn restore(install: &Install) {
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
}

#[test]
fn every_admin_of_today_is_an_admin_after_a_restore() {
    let install = Install::new();
    in_the_backup(
        &install,
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
           VALUES('cat','c1','33','Cat',x'01',1);",
    );
    install.sql(
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
           VALUES('cat','c1','33','Cat',x'01',1);
         INSERT INTO admin_account(principal_id,linked_at) VALUES('ann',3),('cat',4);",
    );
    restore(&install);
    assert_eq!(admins(&install), ["ann", "cat"]);
}

#[test]
fn someone_made_a_reader_since_the_backup_stays_a_reader() {
    let install = Install::new();
    let backup = Connection::open(install.backup().join(DATABASE_FILE)).unwrap();
    let admin: String = backup
        .query_row("SELECT principal_id FROM admin_account", [], |row| row.get(0))
        .unwrap();
    drop(backup);
    assert_eq!(admin, "ann");
    restore(&install);
    assert_eq!(admins(&install), Vec::<String>::new());
}

#[test]
fn an_older_backup_gives_the_admin_what_plugins_kept_for_the_owner() {
    let install = Install::new();
    in_the_backup(&install, PLUGINS);
    install.sql("INSERT INTO admin_account(principal_id,linked_at) VALUES('ann',3);");
    restore(&install);
    assert_eq!(
        kept_for(&install, "ann"),
        ["kit: kept for the owner", "own: kept for ann"]
    );
    assert_eq!(
        kept_for(&install, "owner"),
        ["kit: kept for the owner", "own: kept for the owner"]
    );
}

#[test]
fn a_restore_without_an_admin_leaves_what_plugins_kept_where_it_was() {
    let install = Install::new();
    in_the_backup(&install, PLUGINS);
    restore(&install);
    assert_eq!(kept_for(&install, "ann"), ["own: kept for ann"]);
    assert_eq!(kept_for(&install, "owner").len(), 2);
}
