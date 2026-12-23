use super::{Checked, READER, everything, named, wrong};
use crate::Plugin;
use crate::music::{Metadata, Music};
use crate::test_host::TestHost;

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    named(&host(), "music-metadata", r#""METADATA" in "capabilities""#)
}

pub fn details_belong_to_what_was_asked<P: Plugin + Music + Metadata + Default>(host: fn() -> TestHost<P>) -> Checked {
    let ids: Vec<String> = everything(host)?.into_iter().map(|item| item.id).collect();
    let details = host().listener(READER).describe(&ids).or_else(|failure| {
        wrong(
            &format!("describe() failed for the items the plugin listed: {failure:?}"),
            "Return what you know about these items, and record your service's answers.",
        )
    })?;
    if details.is_empty() {
        return wrong(
            "the plugin declares METADATA, and knows nothing about anything it lists",
            "Return an artist, a length or another detail, or leave METADATA out of plugin.json.",
        );
    }
    for (index, one) in details.iter().enumerate() {
        if !ids.contains(&one.id) || details.iter().take(index).any(|other| other.id == one.id) {
            return wrong(
                &format!("describe() returned '{}' twice, or without being asked", one.id),
                "Return at most one Details for each id you are given.",
            );
        }
    }
    Ok(())
}
