use super::{Agent, Described, Kind, named};

const BROWSERS: [(&str, &str); 11] = [
    ("EdgiOS/", "Edge"),
    ("EdgA/", "Edge"),
    ("Edg/", "Edge"),
    ("OPR/", "Opera"),
    ("SamsungBrowser/", "Samsung Internet"),
    ("FxiOS/", "Firefox"),
    ("Firefox/", "Firefox"),
    ("CriOS/", "Chrome"),
    ("Chrome/", "Chrome"),
    ("Chromium/", "Chromium"),
    ("Safari/", "Safari"),
];

const SYSTEMS: [(&str, &str); 7] = [
    ("iPhone", "iPhone"),
    ("iPad", "iPad"),
    ("Android", "Android"),
    ("CrOS", "Chromebook"),
    ("Windows", "Windows"),
    ("Macintosh", "Mac"),
    ("Linux", "Linux"),
];

fn found(agent: &str, known: &[(&str, &'static str)]) -> Option<&'static str> {
    known
        .iter()
        .find(|(mark, _)| agent.contains(mark))
        .map(|(_, name)| *name)
}

pub fn describe(agent: Agent<'_>) -> Described {
    let kind = match agent.kind {
        Some("phone") => Kind::Phone,
        Some("tablet") => Kind::Tablet,
        Some("tv") => Kind::Tv,
        _ => return browser(agent.user_agent.unwrap_or_default()),
    };
    Described {
        kind,
        name: agent.name.and_then(named),
    }
}

fn browser(agent: &str) -> Described {
    if !agent.starts_with("Mozilla/") {
        return Described::default();
    }
    let name = match (found(agent, &BROWSERS), found(agent, &SYSTEMS)) {
        (Some(browser), Some(system)) => Some(format!("{browser} on {system}")),
        (Some(name), None) | (None, Some(name)) => Some(name.to_owned()),
        (None, None) => None,
    };
    Described {
        kind: Kind::Browser,
        name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(user_agent: &str) -> (Kind, Option<String>) {
        let found = describe(Agent {
            user_agent: Some(user_agent),
            ..Agent::default()
        });
        (found.kind, found.name)
    }

    #[test]
    fn a_browser_is_named_from_its_user_agent() {
        for (agent, name) in [
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1",
                "Safari on iPhone",
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0",
                "Edge on Windows",
            ),
            (
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36",
                "Chrome on Linux",
            ),
            (
                "Mozilla/5.0 (Android 16; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0",
                "Firefox on Android",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
                "Safari on Mac",
            ),
        ] {
            assert_eq!(seen(agent), (Kind::Browser, Some(name.to_owned())));
        }
        assert_eq!(seen("Mozilla/5.0"), (Kind::Browser, None));
        assert_eq!(seen("Dart/3.12 (dart:io)"), (Kind::Unknown, None));
        assert_eq!(seen(""), (Kind::Unknown, None));
    }

    #[test]
    fn the_app_names_its_own_device_and_an_unusable_name_is_dropped() {
        let long = "n".repeat(61);
        let told = |kind, name| {
            describe(Agent {
                kind: Some(kind),
                name: Some(name),
                user_agent: Some("Mozilla/5.0 (iPhone) Safari/604.1"),
            })
        };
        let phone = told("phone", "  Ada\u{2019}s iPhone ");
        assert_eq!(
            (phone.kind, phone.name.as_deref()),
            (Kind::Phone, Some("Ada\u{2019}s iPhone"))
        );
        assert_eq!(told("tablet", "a\nb").name, None);
        assert_eq!(told("phone", "\u{202e}enohPi").name, None);
        assert_eq!(told("tv", &long).name, None);
        assert_eq!(told("server", "Server").kind, Kind::Browser);
    }
}
