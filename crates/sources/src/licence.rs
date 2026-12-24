use wordperch_sources_api::records::Credit;

const OPEN: [&str; 6] = ["cc0", "pd", "pdm", "public domain", "cc zero", "cc pd mark"];
const VERSIONED: [&str; 5] = ["1.0", "2.0", "2.5", "3.0", "4.0"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Terms {
    Free,
    Credited,
}

fn named(licence: &str) -> Option<Terms> {
    let plain = licence.trim().to_lowercase().replace(['-', '_'], " ");
    let words: Vec<&str> = plain.split_whitespace().collect();
    let (["cc", "by", "sa", rest @ ..] | ["cc", "by", rest @ ..]) = words.as_slice() else {
        let bare = words.join(" ");
        let bare = VERSIONED.iter().find_map(|v| bare.strip_suffix(v)).unwrap_or(&bare);
        return OPEN.contains(&bare.trim_end()).then_some(Terms::Free);
    };
    match rest {
        [] => Some(Terms::Credited),
        [version, port @ ..] => {
            let ported = match port {
                [] => true,
                [country] => country.len() == 2 || matches!(*country, "igo" | "unported" | "international"),
                _ => false,
            };
            (VERSIONED.contains(version) && ported).then_some(Terms::Credited)
        }
    }
}

fn linked(link: &str) -> Option<Terms> {
    let link = link.trim().to_lowercase();
    let link = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"))?;
    let path = link
        .strip_prefix("creativecommons.org/")
        .or_else(|| link.strip_prefix("www.creativecommons.org/"))?;
    let mut parts = path.split('/');
    match (parts.next()?, parts.next()?) {
        ("licenses", "by" | "by-sa") => Some(Terms::Credited),
        ("publicdomain", "zero" | "mark") => Some(Terms::Free),
        _ => None,
    }
}

pub(crate) fn may_be_shown(credit: &Credit) -> bool {
    let about_licences = |link: &&String| link.to_lowercase().contains("creativecommons.org");
    let name = credit.licence.as_deref().map(named);
    let link = credit
        .licence_link
        .as_ref()
        .filter(about_licences)
        .map(|link| linked(link));
    let terms = match (name, link) {
        (Some(Some(name)), Some(Some(link))) if name == link => name,
        (Some(Some(name)), None) => name,
        (None, Some(Some(link))) => link,
        _ => return false,
    };
    terms == Terms::Free || credit.creator.is_some() || credit.link.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credit(licence: Option<&str>, link: Option<&str>) -> Credit {
        Credit {
            licence: licence.map(str::to_owned),
            licence_link: link.map(str::to_owned),
            creator: Some("A painter".to_owned()),
            link: None,
        }
    }

    #[test]
    fn free_licences_are_known_by_name_or_by_link() {
        for name in [
            "CC0",
            "CC0 1.0",
            "Public domain",
            "CC BY 4.0",
            "CC BY-SA 3.0",
            "cc-by-sa-2.0",
            "CC BY-SA 3.0 de",
            "CC BY-SA 3.0 IGO",
        ] {
            assert!(may_be_shown(&credit(Some(name), None)), "{name}");
        }
        for link in [
            "https://creativecommons.org/licenses/by-sa/4.0/deed.en",
            "http://creativecommons.org/publicdomain/zero/1.0/",
        ] {
            assert!(may_be_shown(&credit(None, Some(link))), "{link}");
        }
        let both = credit(
            Some("CC BY-SA 4.0"),
            Some("https://creativecommons.org/licenses/by-sa/4.0"),
        );
        assert!(may_be_shown(&both));
    }

    #[test]
    fn anything_else_is_refused() {
        for name in [
            "CC BY-NC 4.0",
            "CC BY-ND 4.0",
            "CC BY-NC-SA 4.0",
            "CC BY-SA-NC 4.0",
            "CC BY 4.0 or fair use",
            "Fair use",
            "All rights reserved",
            "GFDL",
            "Not public domain",
            "",
        ] {
            assert!(!may_be_shown(&credit(Some(name), None)), "{name}");
        }
        assert!(!may_be_shown(&credit(None, None)));
        assert!(!may_be_shown(&credit(None, Some("https://licences.example/free"))));
        let disagreeing = credit(
            Some("CC BY 4.0"),
            Some("https://creativecommons.org/licenses/by-nc/4.0/"),
        );
        assert!(!may_be_shown(&disagreeing));
    }

    #[test]
    fn a_licence_that_asks_for_credit_needs_somebody_to_credit() {
        let mut nobody = credit(Some("CC BY 4.0"), None);
        nobody.creator = None;
        assert!(!may_be_shown(&nobody));
        nobody.link = Some("https://source.example/picture".to_owned());
        assert!(may_be_shown(&nobody));
        let mut free = credit(Some("CC0"), None);
        free.creator = None;
        assert!(may_be_shown(&free));
    }
}
