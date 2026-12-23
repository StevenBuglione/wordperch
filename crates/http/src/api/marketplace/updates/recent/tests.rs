use super::*;

fn change(kind: PluginUpdateKind, how: PluginChangeHow, at: i64) -> PluginChange {
    PluginChange {
        kind,
        id: match kind {
            PluginUpdateKind::Plugin => "wordperch-codex",
            PluginUpdateKind::Program => "codex",
        }
        .into(),
        name: "Codex".into(),
        icon: "plugin".into(),
        from: Some("1".into()),
        to: "2".into(),
        how,
        at,
        can_go_back: true,
    }
}

fn sizes(changes: Vec<PluginChange>) -> Vec<(usize, bool)> {
    let ai = Ai {
        plugin: "wordperch-codex".into(),
        program: "codex".into(),
        name: "ChatGPT".into(),
        icon: "chatgpt".into(),
    };
    let events = joined(changes, &[ai]);
    assert!(
        events
            .iter()
            .flat_map(|event| &event.parts)
            .all(|part| part.name == "ChatGPT")
    );
    events
        .iter()
        .map(|event| (event.parts.len(), event.shown().unwrap().can_go_back))
        .collect()
}

#[test]
fn a_plugin_and_its_program_changed_by_one_update_are_one_row() {
    use PluginChangeHow::{Automatic, Owner, WentBack};
    use PluginUpdateKind::{Plugin, Program};
    let both = vec![change(Program, Owner, 9010), change(Plugin, Owner, 9000)];
    assert_eq!(sizes(both), [(2, true)]);
    let far = vec![change(Program, Owner, 90_000), change(Plugin, Owner, 9000)];
    assert_eq!(sizes(far), [(1, true), (1, false)]);
    let differently = vec![change(Program, Owner, 9010), change(Plugin, Automatic, 9000)];
    assert_eq!(sizes(differently), [(1, true), (1, false)]);
    let twice = vec![
        change(Plugin, Owner, 9020),
        change(Plugin, Owner, 9010),
        change(Program, Owner, 9000),
    ];
    assert_eq!(sizes(twice), [(1, true), (2, false)]);
    let mut returned = vec![change(Program, WentBack, 9010), change(Plugin, WentBack, 9010)];
    returned.extend([change(Program, Owner, 9000), change(Plugin, Owner, 9000)]);
    assert_eq!(sizes(returned), [(2, false), (2, false)]);
}
