//! Plugin views: the closed catalogue of parts a view's tree is made of (`tools/plugin-kit/view.schema.json`), written
//! as the server writes them, and the limits the server checks every tree against before a client sees it.
//!
//! A tree with [`ViewNode::problems`] is dropped by the server: the reader doesn't see the view, and an action that
//! answers with one fails. Run the same check in a plugin's tests, or use the [`TestHost`](crate::test_host::TestHost),
//! which runs it with the view's declared actions.

use serde::Deserialize;
use serde_json::Value;

use crate::text::{blank, java_double, length};

/// The size limits [`ViewNode::problems`] applies.
pub mod limits {
    /// Parts in one tree.
    pub const PARTS: usize = 200;
    /// How deep sections nest.
    pub const DEPTH: usize = 3;
    /// Parts in one section.
    pub const CHILDREN: usize = 50;
    /// Characters of text, in UTF-16 code units as the server counts them.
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

/// How a button looks.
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

impl ChoiceOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A part of a view. Each maps to one design-kit component on every client. Build them with the constructors
/// ([`ViewNode::section`], [`ViewNode::text`], …) and the `with_` methods, or write the variants out.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ViewNode {
    /// A titled group: a card on the TV and web, a list section on phones.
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
    /// A settings-style row: a label and its value.
    Row {
        label: String,
        value: String,
    },
    Chips {
        labels: Vec<String>,
    },
    /// Opens an https address outside the app. Not shown on the TV.
    Link {
        label: String,
        url: String,
    },
    /// Calls one of the plugin's own endpoints (`endpoint` is its path), then renders the view again.
    Button {
        label: String,
        endpoint: String,
        #[serde(default)]
        body: Option<Value>,
        #[serde(default)]
        style: ButtonStyle,
    },
    /// A value from 0 to 1, drawn as a progress bar.
    Progress {
        label: String,
        value: f64,
    },
    /// Runs one of the view's declared actions on the server, which answers with the view's new tree.
    Action {
        label: String,
        action: String,
        #[serde(default)]
        style: ButtonStyle,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
    /// A switch. Turning it runs `action` with the new state in the view action's `on`.
    Toggle {
        label: String,
        action: String,
        on: bool,
        #[serde(default)]
        description: Option<String>,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
    /// One choice among 2 to 12 options. Picking one runs `action` with its value in the view action's `value`.
    Choice {
        label: String,
        action: String,
        options: Vec<ChoiceOption>,
        selected: String,
        #[serde(default, rename = "accessibilityLabel")]
        accessibility_label: Option<String>,
    },
}

/// Builders.
impl ViewNode {
    pub fn section(title: impl Into<String>, children: Vec<ViewNode>) -> Self {
        Self::Section {
            title: title.into(),
            children,
            footnote: None,
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            style: TextStyle::Body,
        }
    }

    pub fn styled_text(text: impl Into<String>, style: TextStyle) -> Self {
        Self::Text {
            text: text.into(),
            style,
        }
    }

    pub fn row(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self::Row {
            label: label.into(),
            value: value.into(),
        }
    }

    pub fn chips<S: Into<String>>(labels: impl IntoIterator<Item = S>) -> Self {
        Self::Chips {
            labels: labels.into_iter().map(Into::into).collect(),
        }
    }

    pub fn link(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self::Link {
            label: label.into(),
            url: url.into(),
        }
    }

    /// A button that calls the plugin's endpoint at `endpoint`, such as `hello/reader`.
    pub fn button(label: impl Into<String>, endpoint: impl Into<String>) -> Self {
        Self::Button {
            label: label.into(),
            endpoint: endpoint.into(),
            body: None,
            style: ButtonStyle::Secondary,
        }
    }

    pub fn progress(label: impl Into<String>, value: f64) -> Self {
        Self::Progress {
            label: label.into(),
            value,
        }
    }

    pub fn action(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self::Action {
            label: label.into(),
            action: action.into(),
            style: ButtonStyle::Secondary,
            accessibility_label: None,
        }
    }

    pub fn toggle(label: impl Into<String>, action: impl Into<String>, on: bool) -> Self {
        Self::Toggle {
            label: label.into(),
            action: action.into(),
            on,
            description: None,
            accessibility_label: None,
        }
    }

    pub fn choice(
        label: impl Into<String>,
        action: impl Into<String>,
        options: Vec<ChoiceOption>,
        selected: impl Into<String>,
    ) -> Self {
        Self::Choice {
            label: label.into(),
            action: action.into(),
            options,
            selected: selected.into(),
            accessibility_label: None,
        }
    }

    /// A section's footnote. Other parts are returned unchanged.
    pub fn with_footnote(mut self, text: impl Into<String>) -> Self {
        if let Self::Section { footnote, .. } = &mut self {
            *footnote = Some(text.into());
        }
        self
    }

    /// The JSON body a button sends. Other parts are returned unchanged.
    pub fn with_body(mut self, value: Value) -> Self {
        if let Self::Button { body, .. } = &mut self {
            *body = Some(value);
        }
        self
    }

    /// The primary style, for a button or an action. Other parts are returned unchanged.
    pub fn primary(mut self) -> Self {
        if let Self::Button { style, .. } | Self::Action { style, .. } = &mut self {
            *style = ButtonStyle::Primary;
        }
        self
    }

    /// A switch's description. Other parts are returned unchanged.
    pub fn with_description(mut self, text: impl Into<String>) -> Self {
        if let Self::Toggle { description, .. } = &mut self {
            *description = Some(text.into());
        }
        self
    }

    /// What VoiceOver and TalkBack read for an action, switch or choice instead of its label. Other parts are
    /// returned unchanged.
    pub fn with_accessibility_label(mut self, text: impl Into<String>) -> Self {
        if let Self::Action {
            accessibility_label, ..
        }
        | Self::Toggle {
            accessibility_label, ..
        }
        | Self::Choice {
            accessibility_label, ..
        } = &mut self
        {
            *accessibility_label = Some(text.into());
        }
        self
    }
}

/// JSON, byte for byte as the server writes a view: every field in the catalogue's order, defaults and nulls
/// included, and numbers in Java's form.
impl ViewNode {
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// Reads a tree in the catalogue's JSON.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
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
                raw(out, "labels", &serde_json::to_string(labels).expect("strings"));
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
                    .map_or_else(|| "null".into(), |b| serde_json::to_string(b).expect("json"));
                raw(out, "body", &body);
                raw(out, "style", button_style(*style));
            }
            Self::Progress { label, value } => {
                head(out, "progress");
                field(out, "label", label);
                raw(out, "value", &java_double(*value));
            }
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
        }
        out.push('}');
    }
}

fn head(out: &mut String, kind: &str) {
    out.push_str("{\"type\":\"");
    out.push_str(kind);
    out.push('"');
}

fn quote(text: &str) -> String {
    serde_json::to_string(text).expect("a string")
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

fn text_style(style: TextStyle) -> &'static str {
    match style {
        TextStyle::Body => "\"BODY\"",
        TextStyle::Secondary => "\"SECONDARY\"",
        TextStyle::Footnote => "\"FOOTNOTE\"",
    }
}

fn button_style(style: ButtonStyle) -> &'static str {
    match style {
        ButtonStyle::Primary => "\"PRIMARY\"",
        ButtonStyle::Secondary => "\"SECONDARY\"",
    }
}

impl ViewNode {
    /// Why the server would drop this tree, in its words, or nothing when it is fine. `actions` are the view's
    /// declared actions: interactive parts may name only those. Links are https, a choice's selection is one of its 2
    /// to 12 options, and the tree stays small enough for a phone or a TV ([`limits`]).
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
            } => {
                self.label("a choice's label", label);
                self.action("a choice", action);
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
                if !options.iter().any(|o| &o.value == selected) {
                    self.add(format!(
                        "a choice's selected value '{selected}' is not one of its options"
                    ));
                }
                self.accessibility(accessibility_label.as_deref());
            }
            _ => unreachable!("only interactive parts come here"),
        }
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
