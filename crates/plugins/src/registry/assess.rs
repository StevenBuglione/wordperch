use std::cmp::Ordering;

use wordperch_core::language::Language;
use wordperch_core::utf16;

use super::refused::Refusal;
use super::wire::{ApiRange, CatalogEntry};
use super::{API, Installed, ListingFields, Origin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Check {
    pub action: &'static str,
    pub compatible: bool,
    pub code: Option<&'static str>,
    pub problem: Option<String>,
}

pub(super) struct Context<'a> {
    pub installed: Option<&'a Installed>,
    pub origin: Option<&'a Origin>,
    pub registry: &'a str,
    pub official: bool,
    pub shipped: bool,
    pub language: Language,
}

pub(super) fn assess(
    entry: &CatalogEntry,
    cx: &Context<'_>,
    problems: impl FnOnce(&ListingFields<'_>) -> Vec<String>,
) -> Check {
    let compatible = compatible(&entry.plugin_api);
    let refuse = |refusal: &Refusal<'_>| Check {
        action: "unavailable",
        compatible,
        code: Some(refusal.code()),
        problem: Some(refusal.words(cx.language)),
    };
    let ok = |action: &'static str, code: Option<&'static str>| Check {
        action,
        compatible: true,
        code,
        problem: None,
    };
    let fields = problems(&ListingFields {
        id: &entry.id,
        name: &entry.name,
        version: &entry.version,
        description: &entry.description,
        publisher: &entry.publisher,
        permissions: &entry.permissions,
    });
    if !fields.is_empty()
        || utf16::is_blank(&entry.publisher)
        || !is_digest(&entry.package.digest)
        || entry.package.size <= 0
    {
        return refuse(&Refusal::Incomplete(fields.first().map(String::as_str)));
    }
    if !compatible {
        return refuse(&Refusal::Api(&entry.plugin_api));
    }
    let reserved = crate::shelf::known(&entry.id).is_some();
    if reserved && !cx.official {
        return refuse(&Refusal::Reserved);
    }
    let Some(installed) = cx.installed else {
        return ok("install", None);
    };
    if reserved && cx.official && cx.shipped && cx.origin.is_none() {
        return match compare_versions(&entry.version, &installed.version) {
            Ordering::Greater => ok("update", None),
            Ordering::Equal => ok("installed", Some("plugin_installed")),
            Ordering::Less => refuse(&Refusal::Older(None)),
        };
    }
    let origin = match cx.origin {
        Some(origin) if origin.registry == cx.registry => origin,
        Some(_) => return refuse(&Refusal::FromAnotherRegistry),
        None => return refuse(&Refusal::InstalledAnotherWay),
    };
    let changed = || {
        let kept = origin.digest.as_ref();
        kept.is_some_and(|digest| *digest != entry.package.digest)
    };
    match compare_versions(&entry.version, &installed.version) {
        Ordering::Less => refuse(&Refusal::Older(Some(&installed.version))),
        Ordering::Greater => ok("update", None),
        Ordering::Equal if changed() => refuse(&Refusal::Changed),
        Ordering::Equal => ok("installed", Some("plugin_installed")),
    }
}

fn is_digest(text: &str) -> bool {
    text.strip_prefix("sha256:")
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

pub(super) fn compatible(range: &ApiRange) -> bool {
    let Some(min) = parse_api(&range.min) else {
        return false;
    };
    let max = match &range.max {
        Some(max) => match parse_api(max) {
            Some(max) => Some(max),
            None => return false,
        },
        None => None,
    };
    min.0 == API.0 && min <= API && max.is_none_or(|max| API <= max)
}

fn parse_api(text: &str) -> Option<(i32, i32)> {
    let (major, minor) = text.split_once('.')?;
    let number = |part: &str| {
        ((1..=4).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    Some((number(major)?, number(minor)?))
}

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    fn parts(version: &str) -> impl Iterator<Item = i32> + '_ {
        let release = version.split_once('-').map_or(version, |(release, _)| release);
        release.split('.').map(|part| part.parse().unwrap_or(0))
    }
    if let Some(order) = parts(a).zip(parts(b)).map(|(x, y)| x.cmp(&y)).find(|o| o.is_ne()) {
        return order;
    }
    let pre = |v: &'_ str| v.split_once('-').map_or("", |(_, pre)| pre).to_owned();
    let (pa, pb) = (pre(a), pre(b));
    match (pa.is_empty(), pb.is_empty()) {
        _ if pa == pb => Ordering::Equal,
        (true, _) => Ordering::Greater,
        (_, true) => Ordering::Less,
        _ => pa.encode_utf16().cmp(pb.encode_utf16()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(min: &str, max: Option<&str>) -> ApiRange {
        ApiRange {
            min: min.into(),
            max: max.map(Into::into),
        }
    }

    #[test]
    fn the_api_range_must_include_this_servers_api() {
        assert!(compatible(&range("2.0", None)));
        assert!(compatible(&range("2.10", Some("2.10"))));
        assert!(!compatible(&range("2.0", Some("2.8"))));
        assert!(compatible(&range("2.0", Some("3.5"))));
        assert!(!compatible(&range("1.0", None)), "another major");
        assert!(compatible(&range("2.8", None)), "an earlier minor");
        assert!(!compatible(&range("2.11", None)), "a newer minor");
        assert!(!compatible(&range("2.0", Some("x"))), "an unreadable max");
        assert!(!compatible(&range("2", None)));
        assert!(!compatible(&range("2.00000", None)), "five digits");
        assert!(!compatible(&range("+2.0", None)));
        assert!(compatible(&range("0002.0000", None)));
    }
}
