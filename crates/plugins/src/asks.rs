use std::collections::BTreeSet;

use crate::manifest::declared::{DataUse, Payer};
use crate::manifest::{
    EVENTS_PREFIX, FOLDERS, FactsAbout, FactsSpec, LIBRARY_READ, MODIFY, Manifest, PROVIDE, SERVICE, STORAGE,
    TEXT_READ, network_host,
};

pub(crate) struct Now<'a> {
    pub manifest: &'a Manifest,
    pub granted: &'a BTreeSet<String>,
}

fn permission(asked: &str) -> String {
    if let Some(host) = network_host(asked) {
        return format!("Connect to {host}");
    }
    if let Some(event) = asked.strip_prefix(EVENTS_PREFIX) {
        return format!("Know when this happens: {}", event.replace('.', " "));
    }
    match asked {
        STORAGE => "Keep its own data on your server".into(),
        LIBRARY_READ => "See your books' titles, authors and details".into(),
        TEXT_READ => "Read the text of your books".into(),
        PROVIDE => "Add a library".into(),
        MODIFY => "Change books and details in a library".into(),
        FOLDERS => "Read the folders you choose on your server".into(),
        SERVICE => "Use a service you give it the address of".into(),
        other => format!("Use {other}"),
    }
}

fn data(old: Option<&DataUse>, new: &DataUse) -> Vec<String> {
    let mut out = Vec::new();
    if old.is_none_or(|old| old.to != new.to) {
        out.push(format!("Send what it uses to {}", new.to));
    }
    if old.is_none_or(|old| old.sends != new.sends) {
        out.push(format!("Send this: {}", new.sends));
    }
    if new.paid_by != Payer::Nobody && old.is_none_or(|old| old.paid_by != new.paid_by) {
        out.push(match new.paid_by {
            Payer::Owner => "Have you pay for what it uses".into(),
            Payer::Reader | Payer::Nobody => "Have each reader pay for what they use".into(),
        });
    }
    out
}

fn field(name: &str) -> &str {
    match name {
        "sortName" => "names to sort by",
        "firstPublished" => "first years of publication",
        "published" => "dates of publication",
        "facts" => "other details",
        "years" => "years of birth and death",
        "language" => "languages",
        "biography" => "biographies",
        "portrait" => "portraits",
        "title" => "titles",
        "subtitle" => "subtitles",
        "description" => "descriptions",
        "publisher" => "publishers",
        "pages" => "page counts",
        other => other,
    }
}

fn supplies(old: Option<&FactsSpec>, new: Option<&FactsSpec>) -> Vec<String> {
    let listed = |about: Option<&FactsAbout>| about.map_or_else(Vec::new, |about| about.supplies.clone());
    let Some(new) = new else {
        return Vec::new();
    };
    let subjects = [
        ("authors", old.and_then(|old| old.people.as_ref()), new.people.as_ref()),
        ("books", old.and_then(|old| old.books.as_ref()), new.books.as_ref()),
    ];
    subjects
        .into_iter()
        .filter_map(|(subject, old, new)| {
            let known = listed(old);
            let added: Vec<&str> = new?
                .supplies
                .iter()
                .filter(|one| !known.contains(one))
                .map(|one| field(one))
                .collect();
            (!added.is_empty()).then(|| format!("Fill in details about {subject}: {}", added.join(", ")))
        })
        .collect()
}

fn program(old: Option<&Manifest>, new: &Manifest) -> Vec<String> {
    let Some(spec) = &new.harness else {
        return Vec::new();
    };
    let old = old.and_then(|old| old.harness.as_ref());
    let mut out = Vec::new();
    let before = old.and_then(|old| old.supply.as_ref());
    if old.is_some_and(|old| old.program != spec.program) {
        out.push(format!("Run another program: {}", spec.program));
    }
    if let Some(supply) = &spec.supply {
        if before.is_none_or(|before| before.terms != supply.terms) {
            out.push(format!("Accept {}'s terms: {}", supply.vendor, supply.terms));
        }
        let known: &[String] = before.map_or(&[], |before| &before.hosts);
        out.extend(
            supply
                .hosts
                .iter()
                .filter(|host| !known.contains(host))
                .map(|host| format!("Let its program connect to {host}")),
        );
        if before.is_some_and(|before| before.sign_in != supply.sign_in) {
            out.push("Sign readers in another way".into());
        }
    }
    out
}

pub(crate) fn asks(now: &Now<'_>, new: &Manifest) -> Vec<String> {
    let mut out: Vec<String> = new
        .permissions
        .iter()
        .filter(|asked| !now.granted.contains(*asked))
        .map(|asked| permission(asked))
        .collect();
    if let Some(used) = &new.data {
        out.extend(data(now.manifest.data.as_ref(), used));
    }
    out.extend(program(Some(now.manifest), new));
    out.extend(supplies(now.manifest.facts.as_ref(), new.facts.as_ref()));
    out.extend(
        new.settings
            .iter()
            .filter(|setting| setting.required && now.manifest.setting(&setting.key).is_none())
            .map(|setting| format!("Fill in a new setting: {}", setting.label)),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &serde_json::Value) -> Manifest {
        serde_json::from_value(json.clone()).unwrap()
    }

    fn base() -> serde_json::Value {
        serde_json::json!({
            "id": "fixture.asks", "name": "Asks", "version": "1.0.0", "api": 2, "permissions": ["storage"],
            "data": {"sends": "Titles", "to": "Example", "kept": "Nothing", "paidBy": "NOBODY", "signIn": "NONE"}
        })
    }

    fn asked(change: impl FnOnce(&mut serde_json::Value)) -> Vec<String> {
        let old = manifest(&base());
        let mut new = base();
        change(&mut new);
        let granted = old.permissions.iter().cloned().collect();
        asks(
            &Now {
                manifest: &old,
                granted: &granted,
            },
            &manifest(&new),
        )
    }

    #[test]
    fn a_plain_new_version_asks_for_nothing() {
        assert_eq!(asked(|new| new["version"] = "1.1.0".into()), Vec::<String>::new());
        assert_eq!(
            asked(|new| new["permissions"] = serde_json::json!([])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_new_permission_host_recipient_payer_or_setting_is_asked_for() {
        assert_eq!(
            asked(|new| new["permissions"] = serde_json::json!(["storage", "text:read", "network:api.example.org"])),
            ["Read the text of your books", "Connect to api.example.org"]
        );
        assert_eq!(
            asked(|new| new["data"]["to"] = "Another Company".into()),
            ["Send what it uses to Another Company"]
        );
        assert_eq!(
            asked(|new| {
                new["facts"] =
                    serde_json::json!({"perMinute": 1, "people": {"finds": true, "supplies": ["portrait", "years"]}});
            }),
            ["Fill in details about authors: portraits, years of birth and death"]
        );
        assert_eq!(
            asked(|new| new["data"]["paidBy"] = "OWNER".into()),
            ["Have you pay for what it uses"]
        );
        assert_eq!(
            asked(|new| new["data"]["sends"] = "Titles and passages".into()),
            ["Send this: Titles and passages"]
        );
        assert_eq!(
            asked(|new| new["settings"] = serde_json::json!([{"key": "token", "label": "Token", "required": true}])),
            ["Fill in a new setting: Token"]
        );
    }
}
