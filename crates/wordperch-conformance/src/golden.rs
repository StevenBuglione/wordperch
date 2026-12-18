//! Golden recordings (#270, M10): what one server answered and wrote in a run of the suite, kept in a file so a later
//! run can be compared with it once the Kotlin server is gone (inventory decision D3: golden files recorded from the
//! last Kotlin run, plus `--compare rust,rust`).
//!
//! This is the groundwork (slice S0): a run becomes a [`Recording`], which saves and reads back unchanged, and the
//! comparison takes two recordings ([`crate::compare::recordings`]). Writing the normalised golden files
//! (`record --server kotlin`) and comparing a server with them (`compare --against`) come with slice S6.

use std::path::Path;

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::client::Exchange;
use crate::database::Dump;

/// One server's side of a run: its name, every exchange in order and its database afterwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub server: String,
    pub exchanges: Vec<Exchange>,
    pub database: Dump,
}

impl Recording {
    /// Writes the recording as indented JSON, creating its folder.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
        }
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::*;

    fn recording() -> Recording {
        let row: Map<String, serde_json::Value> = json!({"id": "a", "n": 1, "blob": null})
            .as_object()
            .cloned()
            .unwrap_or_default();
        Recording {
            server: "kotlin".into(),
            exchanges: vec![Exchange {
                scenario: "health and release".into(),
                method: "GET".into(),
                target: "/api/v2/release".into(),
                operation: Some("release".into()),
                status: 200,
                headers: vec![
                    ("cache-control".into(), "no-cache".into()),
                    ("set-cookie".into(), "a=1".into()),
                    ("set-cookie".into(), "b=2".into()),
                ],
                body: Some(json!({"version": "0.1.0", "build": 0})),
                raw: Some((12, u64::MAX)),
                problems: vec![],
            }],
            database: [("reader_note".to_owned(), vec![row])].into_iter().collect(),
        }
    }

    #[test]
    fn a_recording_reads_back_unchanged() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(format!("wordperch-golden-{}", std::process::id()));
        let path = dir.join("golden/kotlin.json");
        let recording = recording();
        recording.save(&path)?;
        let read = Recording::load(&path);
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(read?, recording);
        Ok(())
    }

    #[test]
    fn headers_keep_their_order_and_repeats() -> anyhow::Result<()> {
        let value = serde_json::to_value(recording())?;
        assert_eq!(
            value["exchanges"][0]["headers"],
            json!([
                ["cache-control", "no-cache"],
                ["set-cookie", "a=1"],
                ["set-cookie", "b=2"]
            ])
        );
        assert_eq!(value["exchanges"][0]["raw"], json!([12, u64::MAX]));
        Ok(())
    }
}
