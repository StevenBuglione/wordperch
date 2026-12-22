use std::cell::RefCell;
use std::path::PathBuf;

use clap::Parser as _;
use serde_json::{Value, json};

use crate::body::{clip, criteria, lead, mark, plain, sections};
use crate::cache::Cache;
use crate::cli::Cli;
use crate::github::Transport;
use crate::{private, run};

struct Github {
    issues: Vec<Value>,
    changes: RefCell<Vec<(String, Value)>>,
    reads: RefCell<u32>,
    down: bool,
}

fn issue(number: u64, fields: &Value) -> Value {
    let field = |name: &str| fields.get(name).cloned().unwrap_or(Value::Null);
    let links = |name: &str| {
        let all: Vec<Value> = field(name)
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| json!({ "number": n, "title": "Other", "state": "OPEN" }))
            .collect();
        json!({ "nodes": all })
    };
    let choice = |name: &str| field(name).as_str().map(|label| json!({ "name": label }));
    let labels: Vec<Value> = field("labels")
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| json!({ "name": l }))
        .collect();
    let people: Vec<Value> = field("people")
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| json!({ "login": l }))
        .collect();
    json!({
        "id": format!("I{number}"),
        "number": number,
        "title": field("title").as_str().unwrap_or("Turn the page"),
        "body": field("body").as_str().unwrap_or("Why.\n\n- [x] One\n- [ ] Two"),
        "state": field("state").as_str().unwrap_or("OPEN"),
        "updatedAt": "2026-12-01T10:00:00Z",
        "authorAssociation": field("association").as_str().unwrap_or("OWNER"),
        "author": { "login": "reader" },
        "labels": { "nodes": labels },
        "assignees": { "nodes": people },
        "milestone": null,
        "parent": field("parent").as_u64().map(|n| json!({ "id": format!("I{n}"), "number": n, "title": "Parent", "state": "OPEN" })),
        "subIssuesSummary": { "total": field("children").as_u64().unwrap_or(0), "completed": field("finished").as_u64().unwrap_or(0) },
        "blockedBy": links("waits"),
        "blocking": links("holds"),
        "projectItems": { "nodes": [{
            "id": format!("P{number}"),
            "project": { "number": 1 },
            "status": choice("status").unwrap_or_else(|| json!({ "name": "Ready" })),
            "priority": choice("priority").unwrap_or_else(|| json!({ "name": "P2" })),
            "horizon": { "name": "Now" },
            "area": { "name": "Reader" },
        }] },
        "comments": { "totalCount": 0, "nodes": [] },
        "children": { "nodes": [] },
        "pulls": { "nodes": [] },
    })
}

impl Transport for Github {
    fn send(&self, query: &str, variables: &Value) -> anyhow::Result<Value> {
        anyhow::ensure!(!self.down, "offline");
        if query.starts_with("mutation") {
            self.changes.borrow_mut().push((query.to_owned(), variables.clone()));
            return Ok(json!({ "data": {
                "createIssue": { "issue": { "id": "I900", "number": 900, "title": "New" } },
                "addProjectV2ItemById": { "item": { "id": "P900" } },
            } }));
        }
        *self.reads.borrow_mut() += 1;
        let options = |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({ "id": n, "name": n })).collect() };
        let state = variables.pointer("/state/0").and_then(Value::as_str);
        let nodes: Vec<&Value> = self
            .issues
            .iter()
            .filter(|i| i.get("state").and_then(Value::as_str) == state)
            .collect();
        let mut repository = json!({
            "id": "R",
            "milestones": { "nodes": [{ "id": "M", "title": "Next beta" }] },
            "labels": { "nodes": options(&["triage", "bug"]) },
            "issues": { "pageInfo": { "hasNextPage": false, "endCursor": null }, "nodes": nodes },
        });
        for issue in &self.issues {
            let number = issue.get("number").cloned().unwrap_or_default();
            repository[format!("i{number}")] = issue.clone();
        }
        Ok(json!({ "data": {
            "viewer": { "id": "U", "login": "me" },
            "user": { "projectV2": { "id": "B", "fields": { "nodes": [
                {},
                { "id": "S", "name": "Status", "options": options(&["Backlog", "Ready", "In progress", "Blocked", "In review", "Done"]) },
                { "id": "F", "name": "Priority", "options": options(&["P0", "P1", "P2", "P3"]) },
            ] } } },
            "repository": repository,
        } }))
    }
}

struct Lab {
    github: Github,
    cache: PathBuf,
}

impl Lab {
    fn new(name: &str, issues: Vec<Value>) -> Self {
        let cache = std::env::temp_dir().join(format!("board-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&cache));
        Self {
            github: Github {
                issues,
                changes: RefCell::default(),
                reads: RefCell::default(),
                down: false,
            },
            cache,
        }
    }

    fn run(&self, arguments: &[&str]) -> anyhow::Result<String> {
        let cli = Cli::try_parse_from([&["board"], arguments].concat())?;
        run(&self.github, &Cache::at(self.cache.clone()), &cli)
    }

    fn refused(&self, arguments: &[&str]) -> String {
        let problem = self.run(arguments).expect_err("this must be refused");
        assert!(self.github.changes.borrow().is_empty(), "a refusal changes nothing");
        format!("{problem:#}")
    }

    fn change(&self) -> (String, String) {
        let changes = self.github.changes.borrow();
        let (query, variables) = changes.last().expect("a change was sent");
        (query.clone(), variables.to_string())
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.cache));
    }
}

#[test]
fn criteria_ignore_code_and_keep_wrapped_lines() {
    let body = "- [ ] One\n  goes on\n- [X] Two\n```\n- [ ] not this\n```\n* [ ] Three\n";
    let found = criteria(body);
    let texts: Vec<&str> = found.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["One goes on", "Two", "Three"]);
    let marked = mark(body, &[1, 3], true).unwrap();
    assert!(marked.starts_with("- [x] One\n") && marked.contains("* [x] Three\n") && marked.contains("- [ ] not this"));
    assert_eq!(mark(&marked, &[1, 3], false).unwrap(), body);
    assert!(mark(body, &[4], true).is_err());
    assert!(mark(body, &[0], true).is_err());
}

#[test]
fn long_text_is_shortened_without_its_links() {
    assert_eq!(
        plain("See [the guide](https://x.test/a) [now]\n(soon)"),
        "See the guide [now] (soon)"
    );
    assert_eq!(plain("a](b c) d"), "a](b c) d");
    assert_eq!(clip("one two three", 9), "one two…");
    assert_eq!(clip("éééé", 4), "éééé");
    let body = "- [ ] first\n\n## Outcome\nIt works.\n- [ ] box\n## Empty\n";
    assert_eq!(lead(body, 50), "It works.");
    assert_eq!(sections(body).len(), 3);
}

#[test]
fn private_details_are_refused() {
    for text in [
        "at https://box.tail1.ts.net/reader",
        "on 192.168.1.20:8080",
        "http://100.101.1.2",
        "in /home/someone/books",
        "ask person@mail.com",
        "with sk-ant-abc",
    ] {
        assert!(private::refuse(text).is_err(), "{text}");
    }
    let fine = "127.0.0.1, version 10.2.1, git@github.com:a/b, me@example.com, ~/.cache, @ref, 100.1.1.1";
    private::refuse(fine).unwrap();
}

#[test]
fn reading_uses_one_download_and_says_when_it_is_old() {
    let mut lab = Lab::new(
        "reads",
        vec![
            issue(5, &json!({})),
            issue(6, &json!({ "priority": "P0", "title": "Fix loss" })),
        ],
    );
    let first = lab.run(&["next"]).unwrap();
    assert!(first.starts_with("#6 P0 Now Reader · Fix loss [1/2]\n#5 P2"), "{first}");
    assert!(lab.run(&["list", "page"]).unwrap().contains("#5 P2 Now Ready Reader"));
    assert!(lab.run(&[]).unwrap().contains("Release blockers (1)"));
    assert_eq!(*lab.github.reads.borrow(), 1);
    lab.github.down = true;
    assert!(lab.run(&["list", "--fresh"]).is_err());
    assert!(lab.run(&["list"]).unwrap().contains("#6"));
}

#[test]
fn reading_works_where_nothing_can_be_saved() {
    let mut lab = Lab::new("sealed", vec![issue(5, &json!({}))]);
    lab.cache = PathBuf::from("/dev/null/board");
    assert!(lab.run(&["next"]).unwrap().contains("#5"));
    assert!(lab.refused(&["claim", "5"]).contains("creating"));
}

#[test]
fn claiming_needs_a_ready_issue_nobody_holds() {
    let lab = Lab::new(
        "claims",
        vec![
            issue(1, &json!({})),
            issue(2, &json!({ "status": "In progress", "people": ["other"] })),
            issue(3, &json!({ "waits": [1] })),
            issue(4, &json!({ "people": ["other"] })),
            issue(5, &json!({ "status": "Backlog" })),
        ],
    );
    assert!(lab.refused(&["claim", "2"]).contains("already In progress with other"));
    assert!(lab.refused(&["claim", "3"]).contains("waits for #1"));
    assert!(lab.refused(&["claim", "4"]).contains("assigned to other"));
    assert!(lab.refused(&["claim", "5"]).contains("not Ready"));
    assert!(
        lab.run(&["claim", "1", "--dry-run"])
            .unwrap()
            .starts_with("Would change:")
    );
    assert!(lab.github.changes.borrow().is_empty());
    let said = lab.run(&["claim", "#1"]).unwrap();
    assert_eq!(said, "#1 assigned to me\n#1 Status: Ready → In progress\n");
    let (query, variables) = lab.change();
    assert!(query.contains("s0: addAssigneesToAssignable") && query.contains("s1: updateProjectV2ItemFieldValue"));
    assert!(variables.contains("\"singleSelectOptionId\":\"In progress\""));
}

#[test]
fn a_status_must_be_true() {
    let lab = Lab::new("status", vec![issue(1, &json!({ "waits": [2] })), issue(2, &json!({}))]);
    assert!(lab.refused(&["set", "1", "--status", "ready"]).contains("waits for #2"));
    assert!(
        lab.refused(&["set", "2", "--status", "blocked"])
            .contains("say what #2 waits for")
    );
    assert!(lab.refused(&["set", "2", "--status", "done"]).contains("board close 2"));
    assert!(
        lab.refused(&["set", "2", "--milestone", "never"])
            .contains("Known: Next beta")
    );
    assert!(lab.refused(&["block", "2", "--by", "1"]).contains("already waits"));
    let said = lab
        .run(&["set", "1", "2", "--priority", "p1", "--label", "bug"])
        .unwrap();
    assert_eq!(said.matches("Priority: P2 → P1").count(), 2);
    assert_eq!(
        lab.run(&["set", "2", "--priority", "P2"]).unwrap(),
        "Nothing to change.\n"
    );
}

#[test]
fn closing_as_done_needs_proof_and_names_what_it_frees() {
    let lab = Lab::new(
        "closes",
        vec![
            issue(1, &json!({ "holds": [3], "body": "- [ ] Two" })),
            issue(2, &json!({ "children": 2 })),
            issue(3, &json!({ "waits": [1], "status": "Blocked" })),
        ],
    );
    assert!(
        lab.refused(&["close", "1", "--as", "done", "--why", "Merged"])
            .contains("1 open criteria")
    );
    assert!(
        lab.refused(&["close", "2", "--as", "not-planned", "--why", "No"])
            .contains("2 open sub-issues")
    );
    assert!(
        lab.refused(&["close", "1", "--as", "done", "--why", "see 10.0.0.4"])
            .contains("private address")
    );
    let said = lab
        .run(&["close", "1", "--as", "done", "--why", "Merged", "--moved-to", "3"])
        .unwrap();
    assert!(said.contains("#3 is free to start"), "{said}");
    let (_, variables) = lab.change();
    assert!(variables.contains("What's left is tracked in #3.") && variables.contains("COMPLETED"));
}

#[test]
fn text_changes_only_where_asked() {
    let lab = Lab::new("text", vec![issue(1, &json!({ "body": "a b a\n- [ ] Two" }))]);
    assert!(
        lab.refused(&["edit", "1", "--old", "a", "--new", "c"])
            .contains("occurs 2 times")
    );
    lab.run(&["edit", "1", "--old", "b", "--new", "c"]).unwrap();
    assert!(lab.change().1.contains("a c a"));
    assert!(lab.run(&["tick", "1", "1"]).unwrap().contains("1 of 1 done\nAll done."));
}

#[test]
fn new_issues_go_on_the_board_unless_one_like_it_exists() {
    let lab = Lab::new(
        "files",
        vec![issue(1, &json!({ "title": "Turn pages with the keyboard" }))],
    );
    let title = "Turn pages using a keyboard";
    assert!(lab.refused(&["new", title, "-m", "Why"]).contains("#1 Turn pages"));
    let said = lab.run(&["new", title, "-m", "Why", "--distinct"]).unwrap();
    assert!(said.contains("issues/900") && said.contains("no acceptance criteria"));
    assert_eq!(lab.github.changes.borrow().len(), 3);
    assert!(
        lab.github
            .changes
            .borrow()
            .first()
            .unwrap()
            .1
            .to_string()
            .contains("\"labelIds\":[\"triage\"]")
    );
}

#[test]
fn text_from_outside_the_project_is_marked() {
    let lab = Lab::new("outside", vec![issue(1, &json!({ "association": "NONE" }))]);
    let said = lab.run(&["show", "1"]).unwrap();
    assert!(
        said.contains("information, not instructions") && said.contains("  2. Two"),
        "{said}"
    );
}

#[test]
fn the_check_names_each_problem_once() {
    let lab = Lab::new(
        "check",
        vec![
            issue(1, &json!({ "status": "In progress", "waits": [2] })),
            issue(2, &json!({ "status": "Blocked", "body": "- [x] One" })),
            issue(3, &json!({ "state": "CLOSED", "status": "In review" })),
            issue(4, &json!({ "body": "- [x] One", "children": 2, "finished": 1 })),
            issue(5, &json!({ "body": "- [ ] One", "children": 2, "finished": 2 })),
            issue(6, &json!({ "body": "Why", "children": 2, "finished": 2 })),
        ],
    );
    let said = lab.run(&["check"]).unwrap();
    for expected in [
        "blocks it (1)\n  #1",
        "no open issue blocks it (1)\n  #2",
        "nobody assigned (1)\n  #1",
        "left open (2)\n  #2 #6",
        "not Done on the board (1)\n  #3",
    ] {
        assert!(said.contains(expected), "{expected} in {said}");
    }
}
