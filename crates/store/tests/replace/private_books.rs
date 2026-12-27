use wordperch_store::replace::{Access, prepare_return};

use super::withdrawn::{back_up, effects, restore};
use super::*;

const SHARED: &str = "INSERT INTO library_connection(id,base_url) VALUES('native-folders','folder:'),('member-all','added:');
    INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
      VALUES('member-all','all','Added books','added',1,x'',1);
    INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('member-all','.added',0,'');
    INSERT INTO added_library(connection_id,owner_id,shared) VALUES('member-all',NULL,1);
    INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at)
      VALUES('diary','member-all','diary.epub','s','d1','{}',1,1),('road','member-all','road.epub','s','d2','{}',1,1);
    INSERT INTO added_book(id,reader_id,key,name,bytes,audience,state,entry_id,created_at,changed_at)
      VALUES('one','ann','k1','diary.epub',1,'everyone','added','diary',1,1),('two','ann','k2','road.epub',1,'everyone','added','road',1,1);
    INSERT INTO library_series(id) VALUES('w-diary'),('w-road');
    INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
      VALUES('w-diary','w-diary','native-folders','s-diary','diary','origin',1),('w-road','w-road','native-folders','s-road','road','origin',1);
    INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,seen)
      VALUES('native-folders','s-diary','member-all','Diary','diary','1','1',1),('native-folders','s-road','member-all','Road','road','1','1',1);
    INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,added_at)
      VALUES('native-folders','s-diary','diary','w-diary','w-diary',1,'Diary','diary','1'),('native-folders','s-road','road','w-road','w-road',1,'Road','road','1');";

const MADE_PRIVATE: &str = "INSERT INTO library_connection(id,base_url) VALUES('member-own','added:');
    INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
      VALUES('member-own','own','My books','added-private',2,x'',1);
    INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('member-own','.added-member-own',0,'');
    INSERT INTO added_library(connection_id,owner_id,shared) VALUES('member-own','ann',0);
    UPDATE folder_entry SET connection_id='member-own' WHERE id='diary';
    UPDATE added_book SET audience='private' WHERE id='one';";

const JOINED: &str = "UPDATE library_copy SET work_id='w-road',link='confirmed' WHERE id='w-diary';
    UPDATE catalog_book SET book_id='w-road' WHERE copy_id='w-diary';
    INSERT INTO work_alias(alias,work_id) VALUES('w-diary','w-road');";

fn places(install: &Install) -> Vec<String> {
    install.list(
        "SELECT f.id||' '||l.shared||' '||coalesce(l.owner_id,'-')||' '||b.audience||' '||coalesce(f.missing_since,'')
         FROM folder_entry f JOIN added_library l USING(connection_id) JOIN added_book b ON b.entry_id=f.id ORDER BY f.id",
    )
}

fn private_works(install: &Install) -> Vec<String> {
    install.list("SELECT work_id FROM private_copy ORDER BY 1")
}

fn only_the_diary_is_private(install: &Install) {
    assert_eq!(places(install), ["diary 0 ann private ", "road 1 - everyone "]);
    assert_eq!(private_works(install), ["w-diary"]);
}

#[test]
fn a_book_made_private_since_stays_private_where_the_backup_has_no_library_for_it() {
    let install = Install::new();
    install.sql(SHARED);
    let backup = back_up(&install);
    install.sql(MADE_PRIVATE);
    restore(&install, &backup);
    only_the_diary_is_private(&install);
    assert_eq!(
        install.list("SELECT upstream_id||' '||library_id FROM catalog_series ORDER BY 1"),
        ["s-diary member-own", "s-road member-all"]
    );
    assert_eq!(
        install.list("SELECT name||' '||provider||' '||enabled FROM library_member WHERE connection_id='member-own'"),
        ["My books added-private 1"]
    );
    assert!(effects(&install).access_kept);
}

#[test]
fn it_goes_to_the_library_its_owner_has_in_the_backup() {
    let install = Install::new();
    install.sql(SHARED);
    install.sql(MADE_PRIVATE);
    install.sql("UPDATE folder_entry SET connection_id='member-all'; UPDATE added_book SET audience='everyone'");
    let backup = back_up(&install);
    install.sql("UPDATE folder_entry SET connection_id='member-own' WHERE id='diary'");
    restore(&install, &backup);
    only_the_diary_is_private(&install);
    assert_eq!(
        install.list("SELECT connection_id FROM added_library WHERE shared=0"),
        ["member-own"]
    );
}

#[test]
fn a_book_that_was_joined_with_anothers_in_the_backup_is_taken_apart() {
    let install = Install::new();
    install.sql(SHARED);
    install.sql(JOINED);
    let backup = back_up(&install);
    install.sql("DELETE FROM work_alias; UPDATE library_copy SET work_id=id; UPDATE catalog_book SET book_id=copy_id;");
    install.sql(MADE_PRIVATE);
    restore(&install, &backup);
    only_the_diary_is_private(&install);
    assert_eq!(install.list("SELECT alias FROM work_alias"), Vec::<String>::new());
    assert_eq!(install.list("SELECT book_id FROM catalog_book"), ["w-road"]);
}

#[test]
fn a_private_book_whose_owner_the_backup_does_not_know_is_shown_to_nobody() {
    let install = Install::new();
    install.sql(SHARED);
    let backup = back_up(&install);
    install.sql(MADE_PRIVATE);
    install.sql(
        "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
           VALUES('eve','c1','9','Eve',x'01',1);
         UPDATE added_library SET owner_id='eve' WHERE shared=0",
    );
    restore(&install, &backup);
    assert_eq!(places(&install), ["diary 0 - private ", "road 1 - everyone "]);
}

#[test]
fn a_book_that_is_private_only_in_the_backup_is_private_again() {
    let install = Install::new();
    install.sql(SHARED);
    install.sql(MADE_PRIVATE);
    let backup = back_up(&install);
    install.sql("UPDATE folder_entry SET connection_id='member-all'; UPDATE added_book SET audience='everyone'");
    restore(&install, &backup);
    only_the_diary_is_private(&install);
}

#[test]
fn going_back_to_an_older_version_keeps_it_private_too() {
    let install = Install::new();
    install.sql(SHARED);
    let backup = back_up(&install);
    install.sql(MADE_PRIVATE);
    let older = install.root.join("older");
    prepare_return(&install.state(), &install.assets(), &backup, &older, Access::AsToday).unwrap();
    let owner: String = Connection::open(older.join(DATABASE_FILE))
        .unwrap()
        .query_row(
            "SELECT owner_id FROM folder_entry JOIN added_library USING(connection_id) WHERE id='diary' AND shared=0",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(owner, "ann");
}
