//! What __label__ adds to WordPerch's screens: a page in Settings → Plugins. A view is a tree of the view catalog's
//! parts (`tools/plugin-kit/view.schema.json`), which the apps draw with their own components. A switch or choice
//! names one of the view's declared actions; the server runs that action here, for the reader who asked, and shows
//! the tree it returns. Each reader's choices are kept apart in reader storage, under `reader/<their id>/`
//! (`reader/owner/` for the owner).

use wordperch_plugin::{ChoiceOption, ViewAction, ViewNode, ViewRequest, reader_storage};

/// Settings → Plugins → Study style: two choices that are each reader's alone.
pub(crate) const SETTINGS: &str = "study-style";
/// The actions the page's parts name. The server refuses a tree that names any other.
pub(crate) const SETTINGS_ACTIONS: [&str; 2] = ["summaries", "depth"];

const DEPTHS: [(&str, &str); 3] = [
    ("gentle", "Gentle"),
    ("standard", "Standard"),
    ("searching", "Searching"),
];

pub(crate) fn render(view: &str, _request: &ViewRequest) -> Result<Option<ViewNode>, String> {
    match view {
        SETTINGS => page().map(Some),
        _ => Ok(None),
    }
}

pub(crate) fn act(view: &str, action: &ViewAction) -> Result<Option<ViewNode>, String> {
    if view != SETTINGS {
        return Ok(None);
    }
    match (action.action.as_str(), action.value.as_deref()) {
        ("summaries", _) => {
            let on = if action.on == Some(true) { "true" } else { "false" };
            reader_storage::put("summaries", on)?;
        }
        ("depth", Some(value)) if DEPTHS.iter().any(|(depth, _)| *depth == value) => {
            reader_storage::put("depth", value)?;
        }
        _ => {}
    }
    page().map(Some)
}

fn page() -> Result<ViewNode, String> {
    let depths = DEPTHS
        .iter()
        .map(|(value, label)| ChoiceOption::new(*value, *label))
        .collect();
    let summaries = reader_storage::get("summaries")?.as_deref() == Some("true");
    let depth = reader_storage::get("depth")?.unwrap_or_else(|| DEPTHS[1].0.to_owned());
    Ok(ViewNode::section(
        "Study style",
        vec![
            ViewNode::toggle("Chapter summaries", "summaries", summaries)
                .with_description("A short summary of each chapter you finish."),
            ViewNode::choice("Questions", "depth", depths, depth)
                .with_accessibility_label("How searching study questions are"),
        ],
    )
    .with_footnote("Kept on your server, for you alone."))
}

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;
    use wordperch_plugin::{Caller, ViewAction, ViewNode, ViewRequest};

    use super::*;
    use crate::__Name__;

    /// Synthetic readers only.
    const ADA: &str = "00000000-0000-4000-8000-0000000000ad";
    const BEN: &str = "00000000-0000-4000-8000-0000000000be";

    fn host() -> TestHost<__Name__> {
        TestHost::new(include_str!("../plugin.json"))
    }

    fn request(reader: &str) -> ViewRequest {
        ViewRequest::new(Caller::reader(reader))
    }

    fn children(node: Option<ViewNode>) -> Vec<ViewNode> {
        match node {
            Some(ViewNode::Section { children, .. }) => children,
            other => panic!("not a section: {other:?}"),
        }
    }

    #[test]
    fn the_page_keeps_to_the_catalogs_limits() {
        let host = host();
        let node = host.render(SETTINGS, request(ADA)).expect("rendered").expect("a page");
        assert_eq!(host.problems(SETTINGS, &node), Vec::<String>::new());
        assert_eq!(host.render("no-such-view", request(ADA)), Ok(None));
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
        host.act(
            SETTINGS,
            ViewAction::new("depth", request(ADA)).with_value("not-an-option"),
        )
        .expect("acted");
        match &children(host.render(SETTINGS, request(ADA)).expect("rendered"))[1] {
            ViewNode::Choice { selected, .. } => assert_eq!(selected, "searching", "an unknown value changes nothing"),
            other => panic!("{other:?}"),
        }

        let rows = host.storage();
        assert_eq!(rows[&format!("reader/{ADA}/summaries")], "true");
        assert_eq!(rows[&format!("reader/{ADA}/depth")], "searching");
        assert!(!rows.keys().any(|key| key.contains(BEN)));
    }

    #[test]
    fn the_owner_has_choices_of_their_own() {
        let host = host();
        host.act(
            SETTINGS,
            ViewAction::new("summaries", ViewRequest::new(Caller::owner())).with_on(true),
        )
        .expect("acted");
        assert_eq!(host.storage()["reader/owner/summaries"], "true");
        let ada = children(host.render(SETTINGS, request(ADA)).expect("rendered"));
        assert!(matches!(&ada[0], ViewNode::Toggle { on: false, .. }));
    }
}
