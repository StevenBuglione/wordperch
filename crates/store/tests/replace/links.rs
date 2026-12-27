use super::withdrawn::{back_up, restore};
use super::*;

const PAGES: &str = "INSERT INTO notebook_page(id,principal_id,book_id,kind,author,title,title_by,title_revision,title_change,layout,
        layout_by,layout_change,revision,created_at,updated_at,state_change)
      SELECT column1,column2,column3,'person','agent',column1,'agent',1,'c','plain','agent','c',1,1,1,'c'
      FROM (VALUES('tide','ann','sea'),('oath','ann','law'),('kin','ann','law'),('bells','cal','sea'),('vows','cal','law'),('oaths','cal','law'));";

pub(super) const REMOVED: &str = "INSERT INTO notebook_page(id,principal_id,kind,author,title,title_by,title_revision,title_change,layout,
        layout_by,layout_change,revision,created_at,updated_at,state_change)
      SELECT column1,'ann','person','agent',column1,'agent',1,'c','plain','agent','c',1,1,1,'c' FROM (VALUES('one'),('two'));
    INSERT INTO notebook_pair VALUES('gone','ann','one','b','sea','{}','','two','b','law','{}','','','[]',1,7);";

fn pair(id: &str, reader: &str, sides: [&str; 4], removed: Option<i64>) -> String {
    let [page, source, other_page, other_source] = sides;
    let (words, at) = removed.map_or(("words", "NULL".to_owned()), |at| ("", at.to_string()));
    format!(
        "INSERT INTO notebook_pair VALUES('{id}','{reader}','{page}','b','sea','{source}','{words}','{other_page}','b',
           'law','{other_source}','{words}','{words}','[]',1,{at});"
    )
}

fn links(install: &Install) -> Vec<String> {
    install.list(
        "SELECT id||' '||coalesce(removed_at,'open')||' '||quote||other_quote||why FROM notebook_pair ORDER BY id",
    )
}

const WHOLE: &str = "wordswordswords";

#[test]
fn a_link_between_two_books_removed_since_the_backup_stays_removed_without_its_words() {
    let install = Install::new();
    install.sql(PAGES);
    install.sql(&pair("gone", "ann", ["tide", "s1", "oath", "l1"], None));
    install.sql(&pair("kept", "ann", ["tide", "s2", "kin", "l2"], None));
    install.sql(&pair("theirs", "cal", ["bells", "s1", "vows", "l1"], None));
    install.sql(&pair("early", "cal", ["bells", "s3", "oaths", "l3"], Some(3)));
    let backup = back_up(&install);
    install.sql("UPDATE notebook_pair SET removed_at=7,why='',quote='',other_quote='' WHERE id='gone'");
    restore(&install, &backup);
    let expected = [
        "early 3 ".to_owned(),
        "gone 7 ".to_owned(),
        format!("kept open {WHOLE}"),
        format!("theirs open {WHOLE}"),
    ];
    assert_eq!(links(&install), expected);
}

#[test]
fn a_link_made_and_removed_since_the_backup_is_still_remembered() {
    let install = Install::new();
    install.sql(PAGES);
    let backup = back_up(&install);
    install.sql(&pair("gone", "ann", ["tide", "s1", "oath", "l1"], Some(7)));
    install.sql(&pair("open", "ann", ["tide", "s2", "kin", "l2"], None));
    restore(&install, &backup);
    assert_eq!(links(&install), ["gone 7 "]);
}

#[test]
fn a_link_the_backup_holds_under_another_name_is_removed_too() {
    for (page, other) in [("tide", "oath"), ("oath", "tide")] {
        let install = Install::new();
        install.sql(PAGES);
        install.sql(&pair("before", "ann", ["tide", "s1", "oath", "l1"], None));
        let backup = back_up(&install);
        install.sql("DELETE FROM notebook_pair");
        install.sql(&pair("again", "ann", [page, "s8", other, "l8"], Some(7)));
        restore(&install, &backup);
        assert_eq!(links(&install), ["again 7 ", "before 7 "], "{page}");
    }
}

#[test]
fn the_same_two_passages_stay_apart_when_their_pages_are_not_in_the_backup() {
    let install = Install::new();
    install.sql(PAGES);
    install.sql(&pair("before", "ann", ["tide", "s1", "oath", "l1"], None));
    let backup = back_up(&install);
    install.sql("DELETE FROM notebook_page WHERE principal_id='ann'");
    install.sql(
        &PAGES.replace("'tide'", "'tide2'").replace("'oath'", "'oath2'").replace(
            ",('kin','ann','law'),('bells','cal','sea'),('vows','cal','law'),('oaths','cal','law')",
            "",
        ),
    );
    install.sql(&pair("again", "ann", ["oath2", "l1", "tide2", "s1"], Some(7)));
    restore(&install, &backup);
    assert_eq!(links(&install), ["before 7 "]);
}
