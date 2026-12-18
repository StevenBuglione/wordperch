//! The API contract as a judge: which operation a request was for, and whether its reply matches.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use anyhow::Context;
use serde_json::{Value, json};

/// One operation of the contract, matched by method and path template.
#[derive(Debug)]
pub struct Operation {
    pub id: String,
    pub method: String,
    segments: Vec<String>,
    responses: Value,
}

impl Operation {
    fn matches(&self, method: &str, path: &str) -> bool {
        if !self.method.eq_ignore_ascii_case(method) {
            return false;
        }
        let mut parts: Vec<&str> = path.split('/').collect();
        // A trailing `{path}` is the rest of the path, one or more segments (a plugin's endpoints, a
        // tailcard `{path...}`), which OpenAPI can't say.
        if self.segments.last().is_some_and(|s| s == "{path}") && parts.len() > self.segments.len() {
            let rest = parts.split_off(self.segments.len() - 1).join("/");
            if rest.split('/').any(str::is_empty) {
                return false;
            }
            return self.segments[..self.segments.len() - 1]
                .iter()
                .zip(&parts)
                .all(|(t, p)| if t.starts_with('{') { !p.is_empty() } else { t == p });
        }
        parts.len() == self.segments.len()
            && self
                .segments
                .iter()
                .zip(&parts)
                .all(|(t, p)| if t.starts_with('{') { !p.is_empty() } else { t == p })
    }

    /// Literal segments rank above parameters, so `/books/search` wins over `/books/{id}`.
    fn literals(&self) -> usize {
        self.segments.iter().filter(|s| !s.starts_with('{')).count()
    }
}

/// Compiled response validators by operation and status; `None` where the contract gives no schema.
type Validators = HashMap<(String, u16), Option<std::sync::Arc<jsonschema::Validator>>>;

/// `contracts/v2/setup.openapi.json`, with a validator per reply compiled on first use.
#[derive(Debug)]
pub struct Contract {
    components: Value,
    operations: Vec<Operation>,
    validators: Mutex<Validators>,
}

impl Contract {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let document: Value = serde_json::from_str(&text)?;
        let mut operations = Vec::new();
        for (template, item) in document["paths"].as_object().context("the contract has no paths")? {
            for (method, operation) in item.as_object().into_iter().flatten() {
                let Some(id) = operation.get("operationId").and_then(Value::as_str) else {
                    continue;
                };
                operations.push(Operation {
                    id: id.to_owned(),
                    method: method.to_uppercase(),
                    segments: template.split('/').map(str::to_owned).collect(),
                    responses: operation["responses"].clone(),
                });
            }
        }
        Ok(Self {
            components: document["components"].clone(),
            operations,
            validators: Mutex::default(),
        })
    }

    /// The operation a request was for. The path excludes the query.
    pub fn operation(&self, method: &str, path: &str) -> Option<&Operation> {
        self.operations
            .iter()
            .filter(|o| o.matches(method, path))
            .max_by_key(|o| o.literals())
    }

    /// What is wrong with a reply, if anything: an undeclared status, or a JSON body its schema rejects.
    pub fn judge(&self, operation: &Operation, status: u16, body: Option<&Value>) -> Vec<String> {
        let declared = operation
            .responses
            .get(status.to_string())
            .or_else(|| operation.responses.get("default"));
        let Some(declared) = declared else {
            return vec![format!(
                "{} answered {status}, which the contract doesn't declare",
                operation.id
            )];
        };
        let Some(body) = body else { return Vec::new() };
        match self.validator(operation, status, declared) {
            Some(validator) => validator
                .iter_errors(body)
                .take(5)
                .map(|e| format!("{} {status}: {} at {}", operation.id, e, e.instance_path()))
                .collect(),
            None => Vec::new(),
        }
    }

    fn validator(
        &self,
        operation: &Operation,
        status: u16,
        declared: &Value,
    ) -> Option<std::sync::Arc<jsonschema::Validator>> {
        let mut cache = self
            .validators
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache
            .entry((operation.id.clone(), status))
            .or_insert_with(|| {
                let reply = match declared.get("$ref").and_then(Value::as_str) {
                    Some(reference) => self.resolve(reference)?,
                    None => declared,
                };
                let schema = reply.pointer("/content/application~1json/schema")?;
                // The contract's components sit in the validator's root, so its `#/components/...` references
                // resolve as they are.
                let root = json!({"components": self.components, "allOf": [schema]});
                jsonschema::options()
                    .with_draft(jsonschema::Draft::Draft202012)
                    .build(&root)
                    .ok()
                    .map(std::sync::Arc::new)
            })
            .clone()
    }

    fn resolve(&self, reference: &str) -> Option<&Value> {
        let pointer = reference.strip_prefix("#/components")?;
        self.components.pointer(pointer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn operation(template: &str) -> Operation {
        Operation {
            id: "op".into(),
            method: "GET".into(),
            segments: template.split('/').map(str::to_owned).collect(),
            responses: Value::Null,
        }
    }

    #[test]
    fn a_trailing_path_parameter_takes_the_rest_of_the_path() {
        let endpoint = operation("/api/v2/plugins/{id}/api/{path}");
        for path in ["/api/v2/plugins/p/api/hello", "/api/v2/plugins/p/api/hello/Ada/again"] {
            assert!(endpoint.matches("GET", path), "{path}");
        }
        for path in [
            "/api/v2/plugins/p/api",
            "/api/v2/plugins/p/api/a//b",
            "/api/v2/plugins/p/apix/a/b",
        ] {
            assert!(!endpoint.matches("GET", path), "{path}");
        }
        assert!(!operation("/api/v2/books/{id}").matches("GET", "/api/v2/books/a/b"));
    }
}
