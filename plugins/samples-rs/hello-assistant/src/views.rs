//! What Hello Assistant adds to WordPerch's screens (Kotlin's `HelloAssistantViews`): a page in Settings → Plugins, a
//! card on a book's Details and a sheet in the reader's More menu. Each is a tree of the view catalog's parts, which
//! the apps draw with their own components. A switch, choice or button names one of its view's actions; the server
//! runs that action here, for the reader who asked, and shows the tree it returns. Each reader's choices are kept
//! apart in reader storage, under `reader/<their id>/` (`reader/owner/` for the owner), the rows Kotlin's wrote.

use wordperch_plugin::{ChoiceOption, TextStyle, ViewAction, ViewNode, ViewRequest, reader_storage};

/// Settings → Plugins → Study style: two choices that are this reader's alone.
pub(crate) const SETTINGS: &str = "study-style";
/// A book's Details: whether this reader studies the book.
pub(crate) const BOOK: &str = "book-study";
/// The reader's More menu: mark the chapter that's open to come back to.
pub(crate) const READER: &str = "chapter-review";

const DEPTHS: [(&str, &str); 3] = [
    ("gentle", "Gentle"),
    ("standard", "Standard"),
    ("searching", "Searching"),
];

pub(crate) fn render(view: &str, request: &ViewRequest) -> Result<Option<ViewNode>, String> {
    match view {
        SETTINGS => page().map(Some),
        BOOK => card(request),
        READER => sheet(request),
        _ => Ok(None),
    }
}

pub(crate) fn act(view: &str, action: &ViewAction) -> Result<Option<ViewNode>, String> {
    let on = if action.on == Some(true) { "true" } else { "false" };
    match view {
        SETTINGS => {
            match (action.action.as_str(), action.value.as_deref()) {
                ("summaries", _) => reader_storage::put("summaries", on)?,
                ("depth", Some(value)) if DEPTHS.iter().any(|(depth, _)| *depth == value) => {
                    reader_storage::put("depth", value)?;
                }
                _ => {}
            }
            page().map(Some)
        }
        BOOK => {
            let Some(book) = &action.request.book_id else {
                return Ok(None);
            };
            reader_storage::put(&format!("study/{book}"), on)?;
            card(&action.request)
        }
        READER => {
            let Some(place) = place(&action.request) else {
                return Ok(None);
            };
            if marked(&place)? {
                reader_storage::delete(&place)?;
            } else {
                reader_storage::put(&place, "true")?;
            }
            sheet(&action.request)
        }
        _ => Ok(None),
    }
}

fn marked(key: &str) -> Result<bool, String> {
    Ok(reader_storage::get(key)?.as_deref() == Some("true"))
}

fn page() -> Result<ViewNode, String> {
    let depths = DEPTHS
        .iter()
        .map(|(value, label)| ChoiceOption::new(*value, *label))
        .collect();
    let depth = reader_storage::get("depth")?.unwrap_or_else(|| DEPTHS[1].0.to_owned());
    Ok(ViewNode::section(
        "Study style",
        vec![
            ViewNode::toggle("Chapter summaries", "summaries", marked("summaries")?)
                .with_description("A short summary of each chapter you finish."),
            ViewNode::choice("Questions", "depth", depths, depth)
                .with_accessibility_label("How searching study questions are"),
        ],
    )
    .with_footnote("Kept on your server, for you alone."))
}

fn card(request: &ViewRequest) -> Result<Option<ViewNode>, String> {
    let Some(book) = &request.book_id else {
        return Ok(None);
    };
    let on = marked(&format!("study/{book}"))?;
    Ok(Some(ViewNode::section(
        "Hello Assistant",
        vec![
            ViewNode::toggle("Study this book", "study", on)
                .with_description("Questions from each chapter as you finish it."),
        ],
    )))
}

fn sheet(request: &ViewRequest) -> Result<Option<ViewNode>, String> {
    let Some(place) = place(request) else {
        return Ok(None);
    };
    let marked = marked(&place)?;
    let (note, label, spoken) = if marked {
        ("This chapter is marked for review.", "Unmark", "Unmark this chapter")
    } else {
        (
            "Mark this chapter to come back to it.",
            "Mark for review",
            "Mark this chapter for review",
        )
    };
    Ok(Some(ViewNode::section(
        "Review later",
        vec![
            ViewNode::styled_text(note, TextStyle::Secondary),
            ViewNode::action(label, "review").with_accessibility_label(spoken),
        ],
    )))
}

/// The chapter open in the reader: `review/<book>/<the href's Java hash code in hex>`, Kotlin's key.
fn place(request: &ViewRequest) -> Option<String> {
    let book = request.book_id.as_deref()?;
    let chapter = request.href.as_deref()?;
    Some(format!("review/{book}/{:x}", java_hash(chapter)))
}

/// Java's `String.hashCode()` read as unsigned, as Kotlin's `hashCode().toUInt()` is.
pub(crate) fn java_hash(text: &str) -> u32 {
    text.encode_utf16()
        .fold(0i32, |hash, unit| hash.wrapping_mul(31).wrapping_add(i32::from(unit)))
        .cast_unsigned()
}

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{Caller, ViewAction, ViewNode, ViewRequest};

    use super::*;
    use crate::HelloAssistant;

    /// Synthetic readers only (the `5eef5000-` seed prefix).
    const ADA: &str = "5eef5000-0000-4000-8000-0000000000ad";
    const BEN: &str = "5eef5000-0000-4000-8000-0000000000be";

    fn host() -> TestHost<HelloAssistant> {
        TestHost::new(include_str!("../plugin.json"))
    }

    fn request(reader: &str) -> ViewRequest {
        ViewRequest::new(Caller::reader(reader))
            .with_book("book-1", None)
            .with_href("chapter-2.xhtml")
    }

    fn children(node: Option<ViewNode>) -> Vec<ViewNode> {
        match node {
            Some(ViewNode::Section { children, .. }) => children,
            other => panic!("not a section: {other:?}"),
        }
    }

    #[test]
    fn every_view_keeps_to_the_catalogs_limits() {
        let host = host();
        for view in [SETTINGS, BOOK, READER] {
            let node = host.render(view, request(ADA)).expect("rendered").expect(view);
            assert_eq!(host.problems(view, &node), Vec::<String>::new(), "{view}");
        }
    }

    #[test]
    fn each_readers_choices_stay_theirs() {
        let host = host();
        let after = host
            .act(SETTINGS, ViewAction::new("summaries", request(ADA)).with_on(true))
            .expect("acted");
        assert!(matches!(&children(after)[0], ViewNode::Toggle { on: true, .. }));
        let ben = children(host.render(SETTINGS, request(BEN)).expect("rendered"));
        assert!(
            matches!(&ben[0], ViewNode::Toggle { on: false, .. }),
            "another reader's switch is untouched"
        );

        host.act(SETTINGS, ViewAction::new("depth", request(ADA)).with_value("searching"))
            .expect("acted");
        let selected =
            |host: &TestHost<HelloAssistant>| match &children(host.render(SETTINGS, request(ADA)).unwrap())[1] {
                ViewNode::Choice { selected, .. } => selected.clone(),
                other => panic!("{other:?}"),
            };
        assert_eq!(selected(&host), "searching");
        host.act(
            SETTINGS,
            ViewAction::new("depth", request(ADA)).with_value("not-an-option"),
        )
        .expect("acted");
        assert_eq!(selected(&host), "searching", "an unknown value changes nothing");

        // The rows Kotlin's plugin wrote, so either reads the other's.
        let rows = host.storage();
        assert_eq!(rows[&format!("reader/{ADA}/summaries")], "true");
        assert_eq!(rows[&format!("reader/{ADA}/depth")], "searching");
    }

    #[test]
    fn a_chapter_marked_for_review_is_marked_only_for_its_reader() {
        let host = host();
        let marked = children(
            host.act(READER, ViewAction::new("review", request(ADA)))
                .expect("acted"),
        );
        assert!(matches!(&marked[1], ViewNode::Action { label, .. } if label == "Unmark"));
        let ben = children(host.render(READER, request(BEN)).expect("rendered"));
        assert!(matches!(&ben[1], ViewNode::Action { label, .. } if label == "Mark for review"));
        let key = format!("reader/{ADA}/review/book-1/{:x}", java_hash("chapter-2.xhtml"));
        assert_eq!(host.storage()[&key], "true");
        host.act(READER, ViewAction::new("review", request(ADA)))
            .expect("acted");
        assert!(!host.storage().contains_key(&key), "marking again unmarks");

        let no_chapter = ViewRequest::new(Caller::reader(ADA)).with_book("book-1", None);
        assert_eq!(
            host.render(READER, no_chapter),
            Ok(None),
            "without a chapter there is nothing to mark"
        );
    }

    #[test]
    fn a_book_is_studied_by_one_reader_and_the_owner_has_rows_of_their_own() {
        let host = host();
        host.act(BOOK, ViewAction::new("study", request(ADA)).with_on(true))
            .expect("acted");
        let owner = ViewRequest::new(Caller::owner()).with_book("book-1", None);
        host.act(BOOK, ViewAction::new("study", owner.clone()).with_on(true))
            .expect("acted");
        let rows = host.storage();
        assert_eq!(rows[&format!("reader/{ADA}/study/book-1")], "true");
        assert_eq!(rows["reader/owner/study/book-1"], "true");
        let ben = children(host.render(BOOK, request(BEN)).expect("rendered"));
        assert!(matches!(&ben[0], ViewNode::Toggle { on: false, .. }));
        assert_eq!(host.render(BOOK, ViewRequest::new(Caller::reader(BEN))), Ok(None));
    }

    #[test]
    fn the_trees_are_kotlins() {
        let host = host();
        let page = host.render(SETTINGS, request(ADA)).expect("rendered").expect("a page");
        assert_eq!(
            page.to_json(),
            r#"{"type":"section","title":"Study style","children":[{"type":"toggle","label":"Chapter summaries","action":"summaries","on":false,"description":"A short summary of each chapter you finish.","accessibilityLabel":null},{"type":"choice","label":"Questions","action":"depth","options":[{"value":"gentle","label":"Gentle"},{"value":"standard","label":"Standard"},{"value":"searching","label":"Searching"}],"selected":"standard","accessibilityLabel":"How searching study questions are"}],"footnote":"Kept on your server, for you alone."}"#
        );
        let sheet = host.render(READER, request(ADA)).expect("rendered").expect("a sheet");
        assert_eq!(
            sheet.to_json(),
            r#"{"type":"section","title":"Review later","children":[{"type":"text","text":"Mark this chapter to come back to it.","style":"SECONDARY"},{"type":"action","label":"Mark for review","action":"review","style":"SECONDARY","accessibilityLabel":"Mark this chapter for review"}],"footnote":null}"#
        );
    }

    #[test]
    fn java_hash_codes_match_javas() {
        // "chapter-2.xhtml".hashCode() and friends, as the JDK computes them.
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("a"), 97);
        assert_eq!(java_hash("hello"), 99_162_322);
        // A negative Java hash reads as its unsigned bits: "polygenelubricants".hashCode() is Integer.MIN_VALUE.
        assert_eq!(java_hash("polygenelubricants"), 0x8000_0000);
        assert_eq!(java_hash("📚"), (0xd83d_u32 * 31) + 0xdcda);
    }
}
