use wordperch_core::utf16;

use super::{Declaration, MODEL, action_tasks, distinct, matches};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelSource {
    Default,
    Declared,
    Configured,
    Account,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
    pub tasks: Vec<String>,
}

impl ModelInfo {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            tasks: Vec::new(),
        }
    }

    pub fn problems(&self, declared: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        if !matches(&MODEL, &self.id) {
            out.push(format!("model id '{}' is invalid", self.id));
        }
        if utf16::is_blank(&self.label) || utf16::utf16_len(&self.label) > 60 {
            out.push("model label must be 1 to 60 characters".to_owned());
        }
        for task in &self.tasks {
            if !declared.contains(task) {
                out.push(format!(
                    "model '{}' runs '{task}', which the provider doesn't declare",
                    self.id
                ));
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDiscovery {
    pub source: ModelSource,
    pub models: Vec<ModelInfo>,
}

impl ModelDiscovery {
    pub fn problems(&self, declaration: &Declaration) -> Vec<String> {
        let tasks = declaration.task_names();
        let mut out = Vec::new();
        match self.source {
            ModelSource::Declared if self.models.is_empty() => {
                out.push("declared models need at least one model".to_owned());
            }
            ModelSource::Default | ModelSource::Configured | ModelSource::Account if !self.models.is_empty() => {
                out.push("only declared models are listed in the declaration".to_owned());
            }
            ModelSource::Declared | ModelSource::Default | ModelSource::Configured | ModelSource::Account => {}
        }
        if self.source == ModelSource::Account && !declaration.account.per_reader() {
            out.push("an account's models need an account for each reader".to_owned());
        }
        for model in &self.models {
            out.extend(model.problems(&tasks));
        }
        if distinct(self.models.iter().map(|m| &m.id)) != self.models.len() {
            out.push("models repeat".to_owned());
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionCapability {
    pub action: String,
    pub task: String,
}

impl ActionCapability {
    pub fn problems(&self, declared: &[String]) -> Vec<String> {
        let (action, task) = (&self.action, &self.task);
        match action_tasks(action) {
            None => vec![format!("unknown action '{action}'")],
            Some(from) if !from.contains(&task.as_str()) => {
                vec![format!("action '{action}' comes only from {from:?}, not '{task}'")]
            }
            Some(_) if !declared.contains(task) => {
                vec![format!("action '{action}' needs the '{task}' task declared")]
            }
            Some(_) => Vec::new(),
        }
    }
}
