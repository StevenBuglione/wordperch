use super::{ChoiceOption, ViewNode, limits};
use crate::text::{blank, length};

impl ViewNode {
    pub fn problems(&self, actions: &[&str]) -> Vec<String> {
        let mut check = Check {
            actions,
            parts: 0,
            problems: Vec::new(),
        };
        check.visit(self, 1);
        check.problems
    }
}

struct Check<'a> {
    actions: &'a [&'a str],
    parts: usize,
    problems: Vec<String>,
}

impl Check<'_> {
    fn add(&mut self, problem: impl Into<String>) {
        self.problems.push(problem.into());
    }

    fn text(&mut self, place: &str, value: &str, limit: usize) {
        if length(value) > limit {
            self.add(format!("{place} is over {limit} characters"));
        }
    }

    fn label(&mut self, place: &str, value: &str) {
        if blank(value) {
            self.add(format!("{place} is blank"));
        } else {
            self.text(place, value, limits::LABEL);
        }
    }

    fn action(&mut self, place: &str, name: &str) {
        if !self.actions.contains(&name) {
            self.add(format!("{place} names '{name}', which the view doesn't declare"));
        }
    }

    fn accessibility(&mut self, label: Option<&str>) {
        if let Some(label) = label {
            self.label("an accessibility label", label);
        }
    }

    fn visit(&mut self, node: &ViewNode, depth: usize) {
        self.parts += 1;
        if self.parts == limits::PARTS + 1 {
            self.add(format!("the view has more than {} parts", limits::PARTS));
        }
        if depth > limits::DEPTH {
            self.add(format!("sections nest deeper than {} levels", limits::DEPTH));
            return;
        }
        match node {
            ViewNode::Section {
                title,
                children,
                footnote,
            } => self.section(title, children, footnote.as_deref(), depth),
            ViewNode::Text { text, .. } => self.text("a text", text, limits::TEXT),
            ViewNode::Row { label, value } => {
                self.label("a row's label", label);
                self.text("a row's value", value, limits::LABEL);
            }
            ViewNode::Chips { labels } => self.chips(labels),
            ViewNode::Link { label, url } => {
                self.label("a link's label", label);
                if !url.starts_with("https://") || length(url) > 2000 {
                    self.add("a link must be an https address of at most 2000 characters");
                }
            }
            ViewNode::Button { label, endpoint, .. } => {
                self.label("a button's label", label);
                if !button_endpoint(endpoint) {
                    self.add(format!("a button's endpoint '{endpoint}' is not a plugin path"));
                }
            }
            ViewNode::Progress { label, value } => {
                self.label("a progress bar's label", label);
                if !(0.0..=1.0).contains(value) {
                    self.add("a progress value must be from 0 to 1");
                }
            }
            ViewNode::Action { .. } | ViewNode::Toggle { .. } | ViewNode::Choice { .. } => self.interactive(node),
        }
    }

    fn section(&mut self, title: &str, children: &[ViewNode], footnote: Option<&str>, depth: usize) {
        self.label("a section's title", title);
        if children.len() > limits::CHILDREN {
            self.add(format!("a section has more than {} parts", limits::CHILDREN));
        }
        if let Some(footnote) = footnote {
            self.text("a footnote", footnote, limits::TEXT);
        }
        for child in children {
            self.visit(child, depth + 1);
        }
    }

    fn chips(&mut self, labels: &[String]) {
        if labels.len() > 20 {
            self.add("chips are limited to 20");
        }
        for label in labels {
            self.label("a chip", label);
        }
    }

    fn interactive(&mut self, node: &ViewNode) {
        match node {
            ViewNode::Action {
                label,
                action,
                accessibility_label,
                ..
            } => {
                self.label("an action's label", label);
                self.action("an action button", action);
                self.accessibility(accessibility_label.as_deref());
            }
            ViewNode::Toggle {
                label,
                action,
                description,
                accessibility_label,
                ..
            } => {
                self.label("a switch's label", label);
                self.action("a switch", action);
                if let Some(description) = description {
                    self.text("a switch's description", description, limits::TEXT);
                }
                self.accessibility(accessibility_label.as_deref());
            }
            ViewNode::Choice {
                label,
                action,
                options,
                selected,
                accessibility_label,
            } => {
                self.label("a choice's label", label);
                self.action("a choice", action);
                self.options(options, selected);
                self.accessibility(accessibility_label.as_deref());
            }
            ViewNode::Section { .. }
            | ViewNode::Text { .. }
            | ViewNode::Row { .. }
            | ViewNode::Chips { .. }
            | ViewNode::Link { .. }
            | ViewNode::Button { .. }
            | ViewNode::Progress { .. } => {}
        }
    }

    fn options(&mut self, options: &[ChoiceOption], selected: &str) {
        if !(2..=12).contains(&options.len()) {
            self.add("a choice has 2 to 12 options");
        }
        for option in options {
            self.label("an option's label", &option.label);
            if option.value.is_empty() || length(&option.value) > 200 {
                self.add("an option's value is 1 to 200 characters");
            }
        }
        let mut values: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
        values.sort_unstable();
        values.dedup();
        if values.len() != options.len() {
            self.add("a choice's options repeat a value");
        }
        if !options.iter().any(|o| o.value == selected) {
            self.add(format!(
                "a choice's selected value '{selected}' is not one of its options"
            ));
        }
    }
}

fn button_endpoint(path: &str) -> bool {
    let mut segments = path.split('/');
    let first = segments.next().unwrap_or_default();
    let first_ok = !first.is_empty()
        && first
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    first_ok
        && segments.all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}
