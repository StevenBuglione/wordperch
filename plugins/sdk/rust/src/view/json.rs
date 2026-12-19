use serde_json::Value;

use super::{ButtonStyle, ChoiceOption, TextStyle, ViewNode};
use crate::text::java_double;

impl ViewNode {
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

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
                list(out, children, |out, child| child.write(out));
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
            } => button(out, label, endpoint, body.as_ref(), *style),
            Self::Progress { label, value } => {
                head(out, "progress");
                field(out, "label", label);
                raw(out, "value", &java_double(*value));
            }
            Self::Action { .. } | Self::Toggle { .. } | Self::Choice { .. } => self.write_interactive(out),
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
                list(out, options, choice_option);
                field(out, "selected", selected);
                optional(out, "accessibilityLabel", accessibility_label.as_deref());
            }
            Self::Section { .. }
            | Self::Text { .. }
            | Self::Row { .. }
            | Self::Chips { .. }
            | Self::Link { .. }
            | Self::Button { .. }
            | Self::Progress { .. } => {}
        }
    }
}

fn button(out: &mut String, label: &str, endpoint: &str, body: Option<&Value>, style: ButtonStyle) {
    head(out, "button");
    field(out, "label", label);
    field(out, "endpoint", endpoint);
    let body = body.map_or_else(|| "null".into(), |b| serde_json::to_string(b).unwrap_or_default());
    raw(out, "body", &body);
    raw(out, "style", button_style(style));
}

fn choice_option(out: &mut String, option: &ChoiceOption) {
    out.push_str("{\"value\":");
    out.push_str(&quote(&option.value));
    out.push_str(",\"label\":");
    out.push_str(&quote(&option.label));
    out.push('}');
}

fn list<T>(out: &mut String, items: &[T], mut write: impl FnMut(&mut String, &T)) {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write(out, item);
    }
    out.push(']');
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
