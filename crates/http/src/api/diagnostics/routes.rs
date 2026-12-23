use std::collections::HashMap;

use wordperch_signals::Label;

const ELSE: Label = Label::new("other");

#[derive(Debug, Default)]
struct Node {
    named: HashMap<&'static str, Self>,
    any: Option<Box<Self>>,
    route: Option<Label>,
}

impl Node {
    fn next(&mut self, segment: &'static str) -> &mut Self {
        if segment.starts_with('{') {
            self.any.get_or_insert_default()
        } else {
            self.named.entry(segment).or_default()
        }
    }
}

#[derive(Debug)]
pub(crate) struct Names {
    base: String,
    root: Node,
}

const FIXED: [&str; 4] = [
    "/health/live",
    "/health/ready",
    "/release-notes",
    "/api/v2/me/voice/live",
];

impl Names {
    pub(super) fn new(base: &str) -> Self {
        let mut root = Node::default();
        let known = wordperch_contract::operations::paths()
            .into_iter()
            .map(|item| item.path);
        for path in known.chain(FIXED) {
            let node = path.split('/').skip(1).fold(&mut root, Node::next);
            node.route = Some(Label::new(path));
        }
        Self {
            base: base.to_owned(),
            root,
        }
    }

    pub(super) fn of(&self, path: &str) -> Label {
        let local = path.strip_prefix(self.base.as_str()).unwrap_or(path);
        if local.starts_with("/reader/") {
            return Label::new("/reader/{file}");
        }
        let shared = |local: &str| find(&self.root, &mut local.split('/').skip(1));
        shared(local)
            .or_else(|| {
                let rest = local.strip_prefix("/api/v2/display/")?;
                shared(&format!("/api/v2/{rest}"))
            })
            .unwrap_or(ELSE)
    }

    pub(super) fn template(&self, text: &str) -> Label {
        let known = self.of(text);
        if known.as_str() == text { known } else { ELSE }
    }
}

fn find<'a>(node: &Node, rest: &mut (impl Iterator<Item = &'a str> + Clone)) -> Option<Label> {
    let Some(segment) = rest.next() else {
        return node.route;
    };
    let named = node.named.get(segment).and_then(|next| find(next, &mut rest.clone()));
    named.or_else(|| find(node.any.as_deref()?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_is_named_by_its_template_and_never_by_its_address() {
        let names = Names::new("/books");
        for (path, name) in [
            ("/books/api/v2/me/diagnostics", "/api/v2/me/diagnostics"),
            (
                "/books/api/v2/admin/alerts/disk_full/snooze",
                "/api/v2/admin/alerts/{id}/snooze",
            ),
            ("/books/reader/main.dart.js", "/reader/{file}"),
            ("/health/live", "/health/live"),
            ("/books/api/v2/hunter2", "other"),
            ("/", "other"),
        ] {
            assert_eq!(names.of(path).as_str(), name, "{path}");
        }
        assert_eq!(
            names.template("/api/v2/admin/alerts/{id}/snooze").as_str(),
            "/api/v2/admin/alerts/{id}/snooze"
        );
        assert_eq!(names.template("/api/v2/admin/alerts/hunter2/snooze").as_str(), "other");
    }
}
