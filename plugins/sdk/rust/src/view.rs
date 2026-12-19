use serde::Deserialize;
use serde_json::Value;

mod check;
mod json;

pub mod limits {
    pub const PARTS: usize = 200;
    pub const DEPTH: usize = 3;
    pub const CHILDREN: usize = 50;
    pub const TEXT: usize = 2000;
    pub const LABEL: usize = 120;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TextStyle {
    #[default]
    Body,
    Secondary,
    Footnote,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ButtonStyle {
    Primary,
    #[default]
    Secondary,
}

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

    #[must_use]
    pub fn with_footnote(mut self, text: impl Into<String>) -> Self {
        if let Self::Section { footnote, .. } = &mut self {
            *footnote = Some(text.into());
        }
        self
    }

    #[must_use]
    pub fn with_body(mut self, value: Value) -> Self {
        if let Self::Button { body, .. } = &mut self {
            *body = Some(value);
        }
        self
    }

    #[must_use]
    pub fn primary(mut self) -> Self {
        if let Self::Button { style, .. } | Self::Action { style, .. } = &mut self {
            *style = ButtonStyle::Primary;
        }
        self
    }

    #[must_use]
    pub fn with_description(mut self, text: impl Into<String>) -> Self {
        if let Self::Toggle { description, .. } = &mut self {
            *description = Some(text.into());
        }
        self
    }

    #[must_use]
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
