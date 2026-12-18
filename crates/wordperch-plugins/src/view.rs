//! Plugin views as the server checks and sends them (Kotlin `ViewNode` and `ViewNode.problems`, `PA/ViewNode.kt`).
//!
//! A plugin answers a view's `render` or `act` with its tree as JSON text. The routes read it into a [`ViewNode`],
//! drop it when it has [`ViewNode::problems`] (a view a reader would never see, an action that fails) and send it
//! written as ktor's `DefaultJson` writes Kotlin's: every field in the catalogue's order, defaults and nulls included,
//! and numbers in Java's form ([`ViewNode::to_json`]). `tests/fixtures/plugins/views.json`, written by Kotlin, is the
//! reference for both. The SDK runs the same rules in the guest (`plugins/sdk/rust/src/view.rs`), so a plugin's own
//! tests agree with the server.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use wordperch_domain::java::double_to_string;
use wordperch_domain::kotlin::{is_blank, utf16_len};

/// One view as the routes send it (`PluginViewOut`): the plugin, its name, the view and its checked tree.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewOut {
    pub plugin: String,
    pub plugin_name: String,
    pub view: String,
    pub node: Box<RawValue>,
}

/// The size limits [`ViewNode::problems`] applies (`ViewLimits`).
pub mod limits {
    /// Parts in one tree.
    pub const PARTS: usize = 200;
    /// How deep sections nest.
    pub const DEPTH: usize = 3;
    /// Parts in one section.
    pub const CHILDREN: usize = 50;
    /// Characters of text, in UTF-16 code units.
    pub const TEXT: usize = 2000;
    /// Characters of a label.
    pub const LABEL: usize = 120;
}

/// How a text part looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TextStyle {
    #[default]
    Body,
    Secondary,
    Footnote,
}

/// How a button or an action looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ButtonStyle {
    Primary,
    #[default]
    Secondary,
}

/// One option of a [`ViewNode::Choice`].
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChoiceOption {
    pub value: String,
    pub label: String,
}

/// A part of a view, from the closed catalogue every client draws (`tools/plugin-kit/view.schema.json`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ViewNode {
    Section {
        title: String,
        children: Vec<ViewNode>,
        #[serde(default)]
        footnote: Option<String>,
    },
    Text {
        text: String,
        #[serde(default)]
        style: TextStyle,
    },
    Row {
        label: String,
        value: String,
    },
    Chips {
        labels: Vec<String>,
    },
    Link {
        label: String,
        url: String,
    },
    Button {
        label: String,
        endpoint: String,
        #[serde(default)]
        body: Option<Value>,
        #[serde(default)]
        style: ButtonStyle,
    },
    Progress {
        label: String,
        value: f64,
    },
    Action {
        label: String,
        action: String,
        #[serde(default)]
        style: ButtonStyle,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
    Toggle {
        label: String,
        action: String,
        on: bool,
        #[serde(default)]
        description: Option<String>,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
    Choice {
        label: String,
        action: String,
        options: Vec<ChoiceOption>,
        selected: String,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
}

impl ViewNode {
    /// Reads a plugin's tree. A tree that isn't the catalogue's JSON is the plugin's failure.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }

    /// The tree as the server sends it, byte for byte as Kotlin's.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// The tree as raw JSON, to embed in a reply unchanged: a view's numbers keep Java's form (`1.0E-7`).
    pub fn to_raw(&self) -> Box<RawValue> {
        RawValue::from_string(self.to_json()).unwrap_or_default()
    }

    fn write(&self, out: &mut String) {
        match self {
            Self::Section {
                title,
                children,
                footnote,
            } => {
                head(out, "section");
                field(out, "title", title);
                out.push_str(",\"children\":[");
                for (index, child) in children.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    child.write(out);
                }
                out.push(']');
                optional(out, "footnote", footnote.as_deref());
            }
            Self::Text { text, style } => {
                head(out, "text");
                field(out, "text", text);
                raw(out, "style", text_style(*style));
            }
            Self::Row { label, value } => {
                head(out, "row");
                field(out, "label", label);
                field(out, "value", value);
            }
            Self::Chips { labels } => {
                head(out, "chips");
                raw(out, "labels", &serde_json::to_string(labels).unwrap_or_default());
            }
            Self::Link { label, url } => {
                head(out, "link");
                field(out, "label", label);
                field(out, "url", url);
            }
            Self::Button {
                label,
                endpoint,
                body,
                style,
            } => {
                head(out, "button");
                field(out, "label", label);
                field(out, "endpoint", endpoint);
                let body = body
                    .as_ref()
                    .map_or_else(|| "null".into(), |b| serde_json::to_string(b).unwrap_or_default());
                raw(out, "body", &body);
                raw(out, "style", button_style(*style));
            }
            Self::Progress { label, value } => {
                head(out, "progress");
                field(out, "label", label);
                raw(out, "value", &double_to_string(*value));
            }
            _ => self.write_interactive(out),
        }
        out.push('}');
    }

    fn write_interactive(&self, out: &mut String) {
        match self {
            Self::Action {
                label,
                action,
                style,
                accessibility_label,
            } => {
                head(out, "action");
                field(out, "label", label);
                field(out, "action", action);
                raw(out, "style", button_style(*style));
                optional(out, "accessibilityLabel", accessibility_label.as_deref());
            }
            Self::Toggle {
                label,
                action,
                on,
                description,
                accessibility_label,
            } => {
                head(out, "toggle");
                field(out, "label", label);
                field(out, "action", action);
                raw(out, "on", if *on { "true" } else { "false" });
                optional(out, "description", description.as_deref());
                optional(out, "accessibilityLabel", accessibility_label.as_deref());
            }
            Self::Choice {
                label,
                action,
                options,
                selected,
                accessibility_label,
            } => {
                head(out, "choice");
                field(out, "label", label);
                field(out, "action", action);
                out.push_str(",\"options\":[");
                for (index, option) in options.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"value\":");
                    out.push_str(&quote(&option.value));
                    out.push_str(",\"label\":");
                    out.push_str(&quote(&option.label));
                    out.push('}');
                }
                out.push(']');
                field(out, "selected", selected);
                optional(out, "accessibilityLabel", accessibility_label.as_deref());
            }
            _ => {}
        }
    }
}

fn head(out: &mut String, kind: &str) {
    out.push_str("{\"type\":\"");
    out.push_str(kind);
    out.push('"');
}

fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn field(out: &mut String, name: &str, value: &str) {
    raw(out, name, &quote(value));
}

fn optional(out: &mut String, name: &str, value: Option<&str>) {
    raw(out, name, &value.map_or_else(|| "null".into(), quote));
}

fn raw(out: &mut String, name: &str, json: &str) {
    out.push_str(",\"");
    out.push_str(name);
    out.push_str("\":");
    out.push_str(json);
}

const fn text_style(style: TextStyle) -> &'static str {
    match style {
        TextStyle::Body => "\"BODY\"",
        TextStyle::Secondary => "\"SECONDARY\"",
        TextStyle::Footnote => "\"FOOTNOTE\"",
    }
}

const fn button_style(style: ButtonStyle) -> &'static str {
    match style {
        ButtonStyle::Primary => "\"PRIMARY\"",
        ButtonStyle::Secondary => "\"SECONDARY\"",
    }
}

impl ViewNode {
    /// Why the server drops this tree, in Kotlin's words, or nothing when it is fine. `actions` are the view's
    /// declared actions: interactive parts may name only those.
    pub fn problems(&self, actions: &[String]) -> Vec<String> {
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
    actions: &'a [String],
    parts: usize,
    problems: Vec<String>,
}

impl Check<'_> {
    fn add(&mut self, problem: impl Into<String>) {
        self.problems.push(problem.into());
    }

    fn text(&mut self, place: &str, value: &str, limit: usize) {
        if utf16_len(value) > limit {
            self.add(format!("{place} is over {limit} characters"));
        }
    }

    fn label(&mut self, place: &str, value: &str) {
        if is_blank(value) {
            self.add(format!("{place} is blank"));
        } else {
            self.text(place, value, limits::LABEL);
        }
    }

    fn action(&mut self, place: &str, name: &str) {
        if !self.actions.iter().any(|declared| declared == name) {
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
            } => {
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
            ViewNode::Text { text, .. } => self.text("a text", text, limits::TEXT),
            ViewNode::Row { label, value } => {
                self.label("a row's label", label);
                self.text("a row's value", value, limits::LABEL);
            }
            ViewNode::Chips { labels } => {
                if labels.len() > 20 {
                    self.add("chips are limited to 20");
                }
                for label in labels {
                    self.label("a chip", label);
                }
            }
            ViewNode::Link { label, url } => {
                self.label("a link's label", label);
                if !url.starts_with("https://") || utf16_len(url) > 2000 {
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
            _ => self.interactive(node),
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
            } => self.choice(label, action, options, selected, accessibility_label.as_deref()),
            _ => {}
        }
    }

    fn choice(&mut self, label: &str, action: &str, options: &[ChoiceOption], selected: &str, a11y: Option<&str>) {
        self.label("a choice's label", label);
        self.action("a choice", action);
        if !(2..=12).contains(&options.len()) {
            self.add("a choice has 2 to 12 options");
        }
        for option in options {
            self.label("an option's label", &option.label);
            if option.value.is_empty() || utf16_len(&option.value) > 200 {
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
        self.accessibility(a11y);
    }
}

/// `[a-z0-9-]+(/[A-Za-z0-9_-]+)*`: a path to one of the plugin's endpoints, placeholders filled in.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn vectors() -> Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/plugins/views.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("views.json")).expect("JSON")
    }

    #[test]
    fn every_tree_reads_writes_and_is_judged_as_kotlin_does() {
        let vectors = vectors();
        let trees = vectors["trees"].as_array().expect("trees");
        assert!(trees.len() >= 36, "{} trees", trees.len());
        for tree in trees {
            let name = tree["name"].as_str().expect("name");
            let json = tree["json"].as_str().expect("json");
            let node = ViewNode::from_json(json).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(node.to_json(), json, "{name}");
            let actions: Vec<String> = serde_json::from_value(tree["actions"].clone()).expect("actions");
            let expected: Vec<String> = serde_json::from_value(tree["problems"].clone()).expect("problems");
            assert_eq!(node.problems(&actions), expected, "{name}");
        }
    }

    #[test]
    fn the_limits_and_the_reply_shape_are_kotlins() {
        let vectors = vectors();
        let limits = &vectors["limits"];
        assert_eq!(limits["parts"], limits::PARTS);
        assert_eq!(limits["depth"], limits::DEPTH);
        assert_eq!(limits["children"], limits::CHILDREN);
        assert_eq!(limits["text"], limits::TEXT);
        assert_eq!(limits["label"], limits::LABEL);
        for text in vectors["viewOut"].as_array().expect("viewOut") {
            let text = text.as_str().expect("text");
            let out: Value = serde_json::from_str(text).expect("JSON");
            let node = ViewNode::from_json(&out["node"].to_string()).expect("a tree");
            let sent = ViewOut {
                plugin: out["plugin"].as_str().expect("plugin").into(),
                plugin_name: out["pluginName"].as_str().expect("name").into(),
                view: out["view"].as_str().expect("view").into(),
                node: node.to_raw(),
            };
            assert_eq!(serde_json::to_string(&sent).expect("JSON"), text);
        }
    }

    #[test]
    fn a_tree_written_with_defaults_left_out_is_sent_with_them() {
        let node =
            ViewNode::from_json(r#"{"type":"section","title":"Greeter","children":[{"type":"text","text":"Hi"}]}"#)
                .expect("a tree");
        assert_eq!(
            node.to_json(),
            r#"{"type":"section","title":"Greeter","children":[{"type":"text","text":"Hi","style":"BODY"}],"footnote":null}"#
        );
        assert!(ViewNode::from_json(r#"{"type":"carousel"}"#).is_err());
        assert!(ViewNode::from_json("not json").is_err());
    }
}
