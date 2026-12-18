//! The `wordperch-plugin` command's work, as a library for tests and tools: [`package::pack`] and
//! [`package::inspect`] for packages, [`keys`] for registry signatures.

pub mod keys;
pub mod package;

use wordperch_plugin::manifest::Report;

/// A report in the plugin kit's form: `ok: <path>` or `refused: <path>`, then a line for each problem and advice.
pub fn report_text(path: &str, report: &Report) -> String {
    let mut text = format!("{}: {path}", if report.ok() { "ok" } else { "refused" });
    for problem in &report.problems {
        text.push_str("\n  problem: ");
        text.push_str(problem);
    }
    for advice in &report.advice {
        text.push_str("\n  advice: ");
        text.push_str(advice);
    }
    text
}
