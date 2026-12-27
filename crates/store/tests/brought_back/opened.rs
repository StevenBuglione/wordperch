use super::{Trip, Written, asked, newest, open};

const OPENED_SINCE: &str = "
    INSERT INTO library_series VALUES('storm');
    INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
        VALUES('storm','storm','kavita','3','0','origin',1800000007);
    INSERT INTO reading_edition VALUES('storm-e','storm','cc','wp-epub-text-1'),('harbor-2','harbor','dd','wp-epub-text-1');
    INSERT INTO library_copy_edition VALUES('storm','storm-e');
    INSERT INTO edition_metadata VALUES('storm-e','{}');
    INSERT INTO reading_resource VALUES('storm-e','s1.xhtml','Wind and rain.','ee'),('harbor-2','c1.xhtml','The harbor.','ff');
    INSERT INTO reading_block VALUES('storm-e','b1','s1.xhtml',0,0,5,'gg'),('storm-e','b2','s1.xhtml',0,5,14,'hh'),
        ('harbor-2','b1','c1.xhtml',0,0,11,'ii')";
const BLOCKS: &str =
    "SELECT edition_id,id,href,spine_index,start_utf16,end_utf16,sha256 FROM reading_block ORDER BY 1,2";
const WITHOUT_BLOCKS: &str = "SELECT r.edition_id FROM reading_resource r WHERE r.text<>''
    AND NOT EXISTS (SELECT 1 FROM reading_block b WHERE b.edition_id=r.edition_id AND b.href=r.href)";

#[test]
fn a_book_first_opened_since_the_update_can_still_be_opened() {
    for schema in [newest(), 146, 141] {
        let trip = Trip::new(schema, Written::Everything).upgraded();
        let live = open(&trip.at("live"));
        let already_without = asked(&live, WITHOUT_BLOCKS);
        live.execute_batch(OPENED_SINCE).unwrap();
        let brought = trip.back().writes.unwrap();
        assert_eq!(brought.left_out, Vec::<String>::new(), "{schema}");
        let ready = open(&trip.at("ready"));
        assert_eq!(asked(&ready, BLOCKS), asked(&live, BLOCKS), "{schema}");
        assert_eq!(asked(&ready, WITHOUT_BLOCKS), already_without, "{schema}");
    }
}
