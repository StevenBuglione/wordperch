use std::collections::BTreeSet;

use wordperch_core::language::Language;

use crate::manifest::declared::{DataUse, Payer};
use crate::manifest::{
    EVENTS_PREFIX, FOLDERS, FactsAbout, FactsSpec, LIBRARY_READ, MODIFY, Manifest, PROVIDE, SERVICE, STORAGE,
    TEXT_READ, network_host,
};
use crate::shelf::said;

pub(crate) struct Now<'a> {
    pub manifest: &'a Manifest,
    pub granted: &'a BTreeSet<String>,
}

fn permission(asked: &str, language: Language) -> String {
    if let Some(host) = network_host(asked) {
        return format!("{} {host}", language.pick("Connect to", "Conectarse a"));
    }
    if let Some(event) = asked.strip_prefix(EVENTS_PREFIX) {
        let event = event.replace('.', " ");
        return format!(
            "{} {event}",
            language.pick("Know when this happens:", "Saber cuándo ocurre esto:")
        );
    }
    let said = match asked {
        STORAGE => language.pick(
            "Keep its own data on your server",
            "Guardar sus propios datos en tu servidor",
        ),
        LIBRARY_READ => language.pick(
            "See your books' titles, authors and details",
            "Ver los títulos, los autores y los datos de tus libros",
        ),
        TEXT_READ => language.pick("Read the text of your books", "Leer el texto de tus libros"),
        PROVIDE => language.pick("Add a library", "Añadir una biblioteca"),
        MODIFY => language.pick(
            "Change books and details in a library",
            "Cambiar los libros y los datos de una biblioteca",
        ),
        FOLDERS => language.pick(
            "Read the folders you choose on your server",
            "Leer las carpetas que elijas en tu servidor",
        ),
        SERVICE => language.pick(
            "Use a service you give it the address of",
            "Usar un servicio en la dirección que indiques",
        ),
        other => return format!("{} {other}", language.pick("Use", "Usar")),
    };
    said.to_owned()
}

fn data(old: Option<&DataUse>, new: &DataUse, language: Language) -> Vec<String> {
    let mut out = Vec::new();
    if old.is_none_or(|old| old.to != new.to) {
        let send = language.pick("Send what it uses to", "Enviar lo que usa a");
        out.push(format!("{send} {}", said(new.to.clone(), language)));
    }
    if old.is_none_or(|old| old.sends != new.sends) {
        let sends = language.pick("Send this:", "Enviar esto:");
        out.push(format!("{sends} {}", said(new.sends.clone(), language)));
    }
    if new.paid_by != Payer::Nobody && old.is_none_or(|old| old.paid_by != new.paid_by) {
        let pays = match new.paid_by {
            Payer::Owner => language.pick("Have you pay for what it uses", "Que tú pagues lo que usa"),
            Payer::Reader | Payer::Nobody => language.pick(
                "Have each reader pay for what they use",
                "Que cada lector pague lo que usa",
            ),
        };
        out.push(pays.to_owned());
    }
    out
}

fn field(name: &str, language: Language) -> &str {
    match name {
        "sortName" => language.pick("names to sort by", "nombres para ordenar"),
        "firstPublished" => language.pick("first years of publication", "años de primera publicación"),
        "published" => language.pick("dates of publication", "fechas de publicación"),
        "facts" => language.pick("other details", "otros datos"),
        "years" => language.pick("years of birth and death", "años de nacimiento y muerte"),
        "language" => language.pick("languages", "idiomas"),
        "biography" => language.pick("biographies", "biografías"),
        "portrait" => language.pick("portraits", "retratos"),
        "title" => language.pick("titles", "títulos"),
        "subtitle" => language.pick("subtitles", "subtítulos"),
        "description" => language.pick("descriptions", "descripciones"),
        "publisher" => language.pick("publishers", "editoriales"),
        "pages" => language.pick("page counts", "número de páginas"),
        other => other,
    }
}

fn supplies(old: Option<&FactsSpec>, new: Option<&FactsSpec>, language: Language) -> Vec<String> {
    let listed = |about: Option<&FactsAbout>| about.map_or_else(Vec::new, |about| about.supplies.clone());
    let Some(new) = new else {
        return Vec::new();
    };
    let subjects = [
        (
            language.pick("Fill in details about authors:", "Completar los datos de los autores:"),
            old.and_then(|old| old.people.as_ref()),
            new.people.as_ref(),
        ),
        (
            language.pick("Fill in details about books:", "Completar los datos de los libros:"),
            old.and_then(|old| old.books.as_ref()),
            new.books.as_ref(),
        ),
    ];
    subjects
        .into_iter()
        .filter_map(|(fills, old, new)| {
            let known = listed(old);
            let added: Vec<&str> = new?
                .supplies
                .iter()
                .filter(|one| !known.contains(one))
                .map(|one| field(one, language))
                .collect();
            (!added.is_empty()).then(|| format!("{fills} {}", added.join(", ")))
        })
        .collect()
}

fn terms(vendor: &str, terms: &str, language: Language) -> String {
    match language {
        Language::English => format!("Accept {vendor}'s terms: {terms}"),
        Language::Spanish => format!("Aceptar las condiciones de {vendor}: {terms}"),
    }
}

fn program(old: Option<&Manifest>, new: &Manifest, language: Language) -> Vec<String> {
    let Some(spec) = &new.harness else {
        return Vec::new();
    };
    let old = old.and_then(|old| old.harness.as_ref());
    let mut out = Vec::new();
    let before = old.and_then(|old| old.supply.as_ref());
    if old.is_some_and(|old| old.program != spec.program) {
        let runs = language.pick("Run another program:", "Ejecutar otro programa:");
        out.push(format!("{runs} {}", spec.program));
    }
    if let Some(supply) = &spec.supply {
        if before.is_none_or(|before| before.terms != supply.terms) {
            out.push(terms(&supply.vendor, &supply.terms, language));
        }
        let known: &[String] = before.map_or(&[], |before| &before.hosts);
        let lets = language.pick("Let its program connect to", "Permitir que su programa se conecte a");
        let added = supply.hosts.iter().filter(|host| !known.contains(host));
        out.extend(added.map(|host| format!("{lets} {host}")));
        if before.is_some_and(|before| before.sign_in != supply.sign_in) {
            let signs = language.pick(
                "Sign readers in another way",
                "Iniciar la sesión de los lectores de otra forma",
            );
            out.push(signs.to_owned());
        }
    }
    out
}

pub(crate) fn asks(now: &Now<'_>, new: &Manifest, language: Language) -> Vec<String> {
    let mut out: Vec<String> = new
        .permissions
        .iter()
        .filter(|asked| !now.granted.contains(*asked))
        .map(|asked| permission(asked, language))
        .collect();
    if let Some(used) = &new.data {
        out.extend(data(now.manifest.data.as_ref(), used, language));
    }
    out.extend(program(Some(now.manifest), new, language));
    out.extend(supplies(now.manifest.facts.as_ref(), new.facts.as_ref(), language));
    let fills = language.pick("Fill in a new setting:", "Rellenar un ajuste nuevo:");
    let unknown = |key: &str| now.manifest.setting(key).is_none();
    let added = new
        .settings
        .iter()
        .filter(|setting| setting.required && unknown(&setting.key));
    out.extend(added.map(|setting| format!("{fills} {}", said(setting.label.clone(), language))));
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
        asked_in(Language::English, change)
    }

    fn asked_in(language: Language, change: impl FnOnce(&mut serde_json::Value)) -> Vec<String> {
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
            language,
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
    fn what_our_own_plugins_ask_for_is_wholly_in_spanish() {
        let spanish = |change: fn(&mut serde_json::Value)| asked_in(Language::Spanish, change);
        assert_eq!(
            spanish(|new| new["data"]["to"] = "Google, through Antigravity".into()),
            ["Enviar lo que usa a Google, a través de Antigravity"]
        );
        assert_eq!(
            spanish(|new| new["data"]["sends"] = "Your question and the passages it needs".into()),
            ["Enviar esto: Tu pregunta y los pasajes que necesita"]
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

    #[test]
    fn a_spanish_app_is_told_in_spanish_and_keeps_what_the_author_wrote() {
        let said = asked_in(Language::Spanish, |new| {
            new["permissions"] = serde_json::json!(["storage", "text:read", "network:api.example.org"]);
            new["data"]["sends"] = "Titles and passages".into();
            new["facts"] = serde_json::json!({"perMinute": 1, "books": {"finds": true, "supplies": ["pages"]}});
        });
        assert_eq!(
            said,
            [
                "Leer el texto de tus libros",
                "Conectarse a api.example.org",
                "Enviar esto: Titles and passages",
                "Completar los datos de los libros: número de páginas",
            ]
        );
    }
}
