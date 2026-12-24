use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;
use wordperch_harness_api::{Model, Problem as Told, Values};

use super::Inner;
use crate::harness;

const AGAIN: Duration = Duration::from_secs(60);
const KEPT: Duration = Duration::from_hours(12);
const MOST_MODELS: usize = 60;
const LONGEST: usize = 200;

struct Found {
    image: String,
    models: Vec<Model>,
    at: Instant,
}

impl Found {
    fn holds(&self, image: &str) -> bool {
        let keep = if self.models.is_empty() { AGAIN } else { KEPT };
        self.image == image && self.at.elapsed() < keep
    }
}

#[derive(Default)]
pub(super) struct Listed {
    asking: tokio::sync::Mutex<()>,
    found: Mutex<HashMap<String, Found>>,
}

fn showable(model: &Model) -> bool {
    let plain = |text: &str| !text.trim().is_empty() && text.len() <= LONGEST && !text.chars().any(char::is_control);
    plain(&model.id) && plain(&model.label) && model.about.as_deref().is_none_or(plain)
}

impl Listed {
    fn found(&self) -> MutexGuard<'_, HashMap<String, Found>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn choices(&self, reader: &str) -> Vec<Model> {
        self.found()
            .get(reader)
            .map_or_else(Vec::new, |found| found.models.clone())
    }

    pub(super) fn forget(&self, reader: &str) {
        self.found().remove(reader);
    }
}

impl Inner {
    pub(super) async fn learn(&self, reader: &str) {
        let _asking = self.listed.asking.lock().await;
        let Some(_quiet) = self.rooms.shared(reader) else {
            return;
        };
        let Ok(Some(sandbox)) = self.open(reader, false).await else {
            return;
        };
        let known = |found: &Found| found.holds(sandbox.image());
        if self.listed.found().get(reader).is_some_and(known) {
            return;
        }
        let launch = sandbox.loaded.spec.models.as_ref();
        let Some(arguments) = launch.and_then(|launch| launch.arguments(Values::default())) else {
            return;
        };
        if sandbox.configure().await.is_err() {
            return;
        }
        let Ok(run) = sandbox.start("models", &arguments).await else {
            return;
        };
        let listed = harness::listed(&sandbox.loaded, run.driven(), self.times.status).await;
        run.close().await;
        let models = match listed {
            Ok(models) => models.into_iter().filter(showable).take(MOST_MODELS).collect(),
            Err(failure) if failure.problem == Told::SignedOut => return self.listed.forget(reader),
            Err(_) => Vec::new(),
        };
        let found = Found {
            image: sandbox.image().to_owned(),
            models,
            at: Instant::now(),
        };
        self.listed.found().insert(reader.to_owned(), found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, label: &str) -> Model {
        Model {
            id: id.into(),
            label: label.into(),
            about: None,
            context: None,
            reasoning: false,
            images: false,
        }
    }

    #[test]
    fn only_models_with_a_plain_name_are_offered() {
        assert!(showable(&model("sample-pro", "Sample Pro (High)")));
        for (id, label) in [("", "Sample"), ("sample", " "), ("sample", "Two\nlines")] {
            assert!(!showable(&model(id, label)), "{id} {label:?}");
        }
        assert!(!showable(&model("sample", &"x".repeat(LONGEST + 1))));
    }
}
