//! The WebAssembly twin of `plugins/testing/view-lab` (#269, views from #107). Four views:
//!
//! - `counter` (Settings): a count kept for each reader in memory, with an "Add one" button. Its action `add` counts
//!   one; its action `break` answers with a button naming `fly`, an action the view never declared, so the server
//!   must refuse to show it.
//! - `unsafe` (Settings): a plain `http` link, which the server must drop.
//! - `owner` (Settings, owner only): "For the owner".
//! - `where` (the reader's More menu): what the server told it, the book's title only with `library:read`, which
//!   this plugin doesn't ask for.
//!
//! It asks for no permissions. The JAR keeps its counts in one map for every reader; here each reader has an instance
//! of their own, so each instance keeps its readers' counts. Both are lost when the plugin restarts.

use std::cell::RefCell;
use std::collections::BTreeMap;

use wordperch_plugin::{Access, Caller, Contributions, Plugin, ViewAction, ViewNode, ViewRequest, ViewSlot};

#[derive(Default)]
struct ViewLab {
    counts: RefCell<BTreeMap<String, i32>>,
}

/// Whose count a request is: the reader's id, or `owner`.
fn whose(caller: &Caller) -> String {
    caller.reader_id.clone().unwrap_or_else(|| "owner".into())
}

impl ViewLab {
    fn page(&self, request: &ViewRequest) -> ViewNode {
        let count = self.counts.borrow().get(&whose(&request.caller)).copied().unwrap_or(0);
        ViewNode::section(
            "Counter",
            vec![
                ViewNode::row("Count", count.to_string()),
                ViewNode::action("Add one", "add"),
            ],
        )
    }
}

impl Plugin for ViewLab {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default()
            .view("counter", ViewSlot::Settings, Access::Reader, &["add", "break"])
            .view("unsafe", ViewSlot::Settings, Access::Reader, &[])
            .view("owner", ViewSlot::Settings, Access::Owner, &["go"])
            .view("where", ViewSlot::Reader, Access::Reader, &[]))
    }

    fn render(&self, view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let shown = |value: Option<String>| value.unwrap_or_else(|| "null".into());
        Ok(match view {
            "counter" => Some(self.page(&request)),
            "unsafe" => Some(ViewNode::link("Plain address", "http://example.test/")),
            "owner" => Some(ViewNode::text("For the owner")),
            "where" => Some(ViewNode::section(
                "Where",
                vec![
                    ViewNode::text(format!(
                        "title={}",
                        request.book.as_ref().map_or("withheld", |b| b.title.as_str())
                    )),
                    ViewNode::text(format!(
                        "book={} href={}",
                        shown(request.book_id.clone()),
                        shown(request.href.clone())
                    )),
                ],
            )),
            _ => None,
        })
    }

    fn act(&self, view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        if view != "counter" {
            // Kotlin's default: the view as it is now.
            return self.render(view, action.request);
        }
        if action.action == "add" {
            *self
                .counts
                .borrow_mut()
                .entry(whose(&action.request.caller))
                .or_default() += 1;
            return Ok(Some(self.page(&action.request)));
        }
        Ok(Some(ViewNode::action("Fly", "fly")))
    }
}

wordperch_plugin::export!(ViewLab);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{Caller, ViewAction, ViewRequest};

    use super::ViewLab;

    fn host() -> TestHost<ViewLab> {
        TestHost::new(include_str!("../plugin.json"))
    }

    fn count(host: &TestHost<ViewLab>, reader: &str) -> String {
        let page = host
            .render("counter", ViewRequest::new(Caller::reader(reader)))
            .unwrap()
            .unwrap();
        page.to_json()
    }

    #[test]
    fn a_readers_count_stays_theirs() {
        let host = host();
        let add = |reader: &str| {
            host.act(
                "counter",
                ViewAction::new("add", ViewRequest::new(Caller::reader(reader))),
            )
        };
        add("ann").unwrap();
        let after = add("ann").unwrap().unwrap();
        assert_eq!(after.to_json(), count(&host, "ann"));
        assert_eq!(
            count(&host, "ann"),
            r#"{"type":"section","title":"Counter","children":[{"type":"row","label":"Count","value":"2"},{"type":"action","label":"Add one","action":"add","style":"SECONDARY","accessibilityLabel":null}],"footnote":null}"#
        );
        assert!(count(&host, "bob").contains(r#""value":"0""#));
        assert!(host.problems("counter", &after).is_empty());
    }

    #[test]
    fn the_views_that_break_the_rules_do() {
        let host = host();
        let broken = host
            .act(
                "counter",
                ViewAction::new("break", ViewRequest::new(Caller::reader("ann"))),
            )
            .unwrap()
            .unwrap();
        assert!(!host.problems("counter", &broken).is_empty());
        let unsafe_link = host
            .render("unsafe", ViewRequest::new(Caller::reader("ann")))
            .unwrap()
            .unwrap();
        assert!(!host.problems("unsafe", &unsafe_link).is_empty());
        let owner = host
            .act("owner", ViewAction::new("go", ViewRequest::new(Caller::owner())))
            .unwrap();
        assert_eq!(
            owner.unwrap().to_json(),
            r#"{"type":"text","text":"For the owner","style":"BODY"}"#
        );
    }

    #[test]
    fn the_reader_view_shows_what_it_was_told() {
        let request = ViewRequest::new(Caller::reader("ann"))
            .with_book("b1", None)
            .with_href("chapter-2.xhtml");
        let tree = host().render("where", request).unwrap().unwrap().to_json();
        assert!(tree.contains(r#""text":"title=withheld""#), "{tree}");
        assert!(tree.contains(r#""text":"book=b1 href=chapter-2.xhtml""#), "{tree}");
    }
}
