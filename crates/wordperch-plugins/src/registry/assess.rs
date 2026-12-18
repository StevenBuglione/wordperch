//! Whether a listed package may be installed here (`PluginRegistries.assess`), the plugin API range check and the
//! version order (`compareVersions`).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use wordperch_domain::kotlin;

use super::wire::{ApiRange, RegistryEntry};
use super::{API, Installed, ListingFields, Origin};
use crate::signing;

/// The verdict on one entry: the listing's `action`, the key that signed it, whether this server's plugin API fits,
/// and the refusal's code and text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Check {
    pub action: &'static str,
    pub signed_by: Option<String>,
    pub compatible: bool,
    pub code: Option<&'static str>,
    pub problem: Option<String>,
}

/// What the entry is checked against: the registry's trusted keys by id, the installed plugin with this id and where
/// it came from, and the registry's own id.
pub(super) struct Context<'a> {
    pub keys: &'a BTreeMap<String, Vec<u8>>,
    pub installed: Option<&'a Installed>,
    pub origin: Option<&'a Origin>,
    pub registry: &'a str,
}

/// `assess`: signature, fields, API range, and what is already installed, in Kotlin's order.
pub(super) fn assess(
    entry: &RegistryEntry,
    cx: &Context<'_>,
    problems: impl FnOnce(&ListingFields<'_>) -> Vec<String>,
) -> Check {
    let signed_by = signed_by(entry, cx.keys);
    let compatible = compatible(&entry.plugin_api);
    let refuse = |code: &'static str, problem: String| Check {
        action: "unavailable",
        signed_by: signed_by.clone(),
        compatible,
        code: Some(code),
        problem: Some(problem),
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
        || kotlin::is_blank(&entry.publisher)
        || !is_sha256(&entry.package.sha256)
        || entry.package.size <= 0
    {
        let first = fields
            .first()
            .map_or("it needs a publisher, a digest and a size", String::as_str);
        return refuse("invalid_listing", format!("The listing is incomplete: {first}."));
    }
    if signed_by.is_none() {
        return refuse(
            "package_unsigned",
            "Not signed by a key you trust for this registry.".into(),
        );
    }
    if !compatible {
        return refuse("plugin_api_mismatch", mismatch(&entry.plugin_api));
    }
    let ok = |action: &'static str, code: Option<&'static str>| Check {
        action,
        signed_by: signed_by.clone(),
        compatible: true,
        code,
        problem: None,
    };
    let Some(installed) = cx.installed else {
        return ok("install", None);
    };
    match cx.origin {
        Some(origin) if origin.registry == cx.registry => {}
        Some(_) => return refuse("plugin_id_taken", "Installed from another registry.".into()),
        None => {
            return refuse(
                "plugin_id_taken",
                "A plugin you installed another way already uses this id.".into(),
            );
        }
    }
    match compare_versions(&entry.version, &installed.version) {
        Ordering::Less => refuse(
            "plugin_downgrade",
            format!("Older than the installed {}.", installed.version),
        ),
        Ordering::Greater => ok("update", None),
        Ordering::Equal
            if installed
                .sha256
                .as_ref()
                .is_some_and(|sha| !sha.eq_ignore_ascii_case(&entry.package.sha256)) =>
        {
            refuse(
                "package_changed",
                "The registry lists a different package for the installed version.".into(),
            )
        }
        Ordering::Equal => ok("installed", Some("plugin_installed")),
    }
}

/// The id of the trusted key whose signature the entry carries, if it verifies.
fn signed_by(entry: &RegistryEntry, keys: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let signature = entry.signature.as_ref()?;
    let key = keys.get(&signature.key)?;
    let bytes = signing::decode_base64(&signature.ed25519)?;
    (is_sha256(&entry.package.sha256) && signing::verify(key, &entry.package.sha256, &bytes))
        .then(|| signature.key.clone())
}

/// The `plugin_api_mismatch` sentence.
fn mismatch(range: &ApiRange) -> String {
    let upper = range
        .max
        .as_ref()
        .map_or_else(|| " and later".to_owned(), |max| format!(" to {max}"));
    format!(
        "Made for plugin API {}{upper}; this server has {}.{}.",
        range.min, API.0, API.1
    )
}

/// Sixty-four hex digits, in either case (`[0-9a-fA-F]{64}`).
pub(super) fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether this server's plugin API is in `range`: `min`'s major is ours and `min ≤ ours ≤ max`.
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

/// `major.minor`, each one to four ASCII digits.
fn parse_api(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.split_once('.')?;
    let number = |part: &str| {
        ((1..=4).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    Some((number(major)?, number(minor)?))
}

/// Semantic version order; a prerelease sorts before its release (`compareVersions`). Each part before `-` is a
/// number, or 0 when it isn't one; parts beyond the shorter version are ignored; prereleases compare as Kotlin
/// strings, by UTF-16 code unit.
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
    fn the_api_range_fits_this_server_as_kotlin_decides() {
        assert!(compatible(&range("2.0", None)));
        assert!(compatible(&range("2.0", Some("2.0"))));
        assert!(compatible(&range("2.0", Some("3.5"))));
        assert!(!compatible(&range("1.0", None)), "another major");
        assert!(!compatible(&range("2.1", None)), "a newer minor");
        assert!(!compatible(&range("2.0", Some("x"))), "an unreadable max");
        assert!(!compatible(&range("2", None)));
        assert!(!compatible(&range("2.00000", None)), "five digits");
        assert!(!compatible(&range("+2.0", None)));
        assert!(compatible(&range("0002.0000", None)));
    }

    #[test]
    fn the_mismatch_sentence_names_the_range() {
        assert_eq!(
            mismatch(&range("1.0", None)),
            "Made for plugin API 1.0 and later; this server has 2.0."
        );
        assert_eq!(
            mismatch(&range("1.0", Some("1.9"))),
            "Made for plugin API 1.0 to 1.9; this server has 2.0."
        );
    }
}
