use wordperch_core::language::Language;
use wordperch_intelligence_api::agent_tokens::Token;

pub(super) fn told(mut token: Token, language: Language) -> Token {
    if language == Language::Spanish {
        for one in &mut token.recent {
            if let Some(said) = spanish(&one.tool, &one.summary) {
                one.summary = said;
            }
        }
    }
    token
}

fn spanish(tool: &str, kept: &str) -> Option<String> {
    let after = |start: &str| kept.strip_prefix(start);
    Some(match tool {
        "create_note" => format!("Añadió una nota en {}", after("Added a note in ")?),
        "add_bookmark" => format!("Añadió un marcador en {}", after("Added a bookmark in ")?),
        "create_collection" => format!("Creó la colección {}", after("Made the collection ")?),
        "start_study_session" => format!("Empezó un cuestionario sobre {}", after("Started a quiz on ")?),
        "get_passage" => {
            let (size, title) = after("Quoted ")?.split_once(" characters from ")?;
            format!("Citó {size} caracteres de {title}")
        }
        "recap" => {
            let (title, read) = after("Read recap material of ")?.rsplit_once(": ")?;
            format!("Leyó material para un resumen de {title}: {}", part(read))
        }
        "add_to_collection" => match after("Added ")?.split(" to ").collect::<Vec<_>>()[..] {
            [title, name] => format!("Añadió {title} a {name}"),
            _ => "Añadió un libro a una colección".to_owned(),
        },
        "remove_from_collection" => match after("Took ")?.split(" out of ").collect::<Vec<_>>()[..] {
            [title, name] => format!("Quitó {title} de {name}"),
            _ => "Quitó un libro de una colección".to_owned(),
        },
        _ => return None,
    })
}

fn part(read: &str) -> String {
    let known = [
        ("Chapters ", "capítulos "),
        ("Chapter ", "capítulo "),
        (" parts", " partes"),
        (" part", " parte"),
    ];
    let found = known.iter().find(|(english, _)| read.contains(english));
    found.map_or_else(|| read.to_owned(), |(english, said)| read.replacen(english, said, 1))
}

#[cfg(test)]
mod tests {
    use super::spanish;

    #[test]
    fn what_a_connected_agent_did_is_told_in_spanish() {
        for (tool, kept, said) in [
            ("create_note", "Added a note in Emma", "Añadió una nota en Emma"),
            ("add_bookmark", "Added a bookmark in Emma", "Añadió un marcador en Emma"),
            (
                "get_passage",
                "Quoted 420 characters from Emma",
                "Citó 420 caracteres de Emma",
            ),
            (
                "recap",
                "Read recap material of Emma: Chapters 1\u{2013}4",
                "Leyó material para un resumen de Emma: capítulos 1\u{2013}4",
            ),
            (
                "recap",
                "Read recap material of Emma: 3 parts",
                "Leyó material para un resumen de Emma: 3 partes",
            ),
            (
                "start_study_session",
                "Started a quiz on Emma",
                "Empezó un cuestionario sobre Emma",
            ),
            (
                "create_collection",
                "Made the collection Winter",
                "Creó la colección Winter",
            ),
            ("add_to_collection", "Added Emma to Winter", "Añadió Emma a Winter"),
            (
                "add_to_collection",
                "Added To the Lighthouse to Books to keep",
                "Añadió un libro a una colección",
            ),
            (
                "remove_from_collection",
                "Took Emma out of Winter",
                "Quitó Emma de Winter",
            ),
        ] {
            assert_eq!(spanish(tool, kept).as_deref(), Some(said));
        }
        assert_eq!(spanish("get_passage", "Something older"), None);
    }
    #[test]
    fn every_act_kept_for_an_agent_has_its_spanish() {
        let sources = [
            include_str!("../../mcp/tools/marks.rs"),
            include_str!("../../mcp/tools/quote.rs"),
            include_str!("../../mcp/tools/shelves.rs"),
            include_str!("../../mcp/tools/study.rs"),
        ];
        let starts = ["let summary = format!(\"", "=> format!(\""];
        let kept: Vec<&str> = sources
            .into_iter()
            .flat_map(|source| starts.into_iter().flat_map(|start| source.split(start).skip(1)))
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(kept.len(), 8, "{kept:?}");
        let tools = [
            "create_note",
            "add_bookmark",
            "create_collection",
            "start_study_session",
            "get_passage",
            "recap",
            "add_to_collection",
            "remove_from_collection",
        ];
        for one in kept {
            assert!(tools.iter().any(|tool| spanish(tool, one).is_some()), "{one}");
        }
    }
}
