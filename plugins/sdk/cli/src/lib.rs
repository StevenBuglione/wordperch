use wordperch_plugin::manifest;

pub mod catalog;
pub mod package;
pub mod release;
pub mod repository;
pub mod scaffold;
pub mod shelf;
pub mod trial;

use wordperch_plugin::manifest::Report;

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
