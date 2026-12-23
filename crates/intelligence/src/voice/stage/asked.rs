use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Node {
    pub(super) name: String,
    #[serde(default)]
    pub(super) detail: String,
    #[serde(default)]
    pub(super) hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Link {
    pub(super) from: String,
    pub(super) to: String,
    #[serde(default)]
    pub(super) label: String,
    #[serde(default)]
    pub(super) cause: bool,
    #[serde(default)]
    pub(super) imagined: bool,
    #[serde(default)]
    pub(super) quote: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Water {
    pub(super) path: Vec<[f64; 2]>,
    pub(super) width: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Way {
    pub(super) path: Vec<[f64; 2]>,
    #[serde(default)]
    pub(super) state: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spot {
    pub(super) name: String,
    pub(super) x: f64,
    pub(super) y: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Standing {
    pub(super) name: String,
    pub(super) at: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Control {
    pub(super) label: String,
    pub(super) value: f64,
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) step: f64,
    #[serde(default)]
    pub(super) per: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Question {
    pub(super) text: String,
    #[serde(default)]
    pub(super) choices: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[derive(Default)]
pub(super) struct Asked {
    pub(super) kind: String,
    pub(super) title: String,
    pub(super) summary: String,
    pub(super) quote: String,
    pub(super) echo: String,
    pub(super) lit: String,
    pub(super) names: Vec<String>,
    pub(super) quotes: Vec<String>,
    pub(super) nodes: Vec<Node>,
    pub(super) links: Vec<Link>,
    pub(super) ring: bool,
    pub(super) waters: Vec<Water>,
    pub(super) ways: Vec<Way>,
    pub(super) places: Vec<Spot>,
    pub(super) people: Vec<Standing>,
    pub(super) rise: f64,
    pub(super) one: String,
    pub(super) many: String,
    pub(super) start: Option<f64>,
    pub(super) every: Option<f64>,
    pub(super) unit: String,
    pub(super) time: Option<f64>,
    pub(super) end: Option<f64>,
    pub(super) kept: Option<f64>,
    pub(super) hidden: bool,
    pub(super) control: Option<Control>,
    pub(super) imagined: bool,
    pub(super) focus: String,
    pub(super) question: Option<Question>,
}
