use crate::manifest::{
    AGENT_HARNESS, BACKGROUND_MUSIC, BACKUP_STORAGE, FACTS, LIBRARY, Manifest, READING_ALOUD, VIDEO, VOICE_AGENT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Library,
    Assistant,
    ReadingAloud,
    Voice,
    Music,
    BackupStorage,
    Facts,
    Video,
}

const OTHERWISE: &str = "What it adds to WordPerch goes away. Everything else stays.";

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Library,
        Self::Assistant,
        Self::ReadingAloud,
        Self::Voice,
        Self::Music,
        Self::BackupStorage,
        Self::Facts,
        Self::Video,
    ];

    pub const fn contract(self) -> &'static str {
        match self {
            Self::Library => LIBRARY,
            Self::Assistant => AGENT_HARNESS,
            Self::ReadingAloud => READING_ALOUD,
            Self::Voice => VOICE_AGENT,
            Self::Music => BACKGROUND_MUSIC,
            Self::BackupStorage => BACKUP_STORAGE,
            Self::Facts => FACTS,
            Self::Video => VIDEO,
        }
    }

    const fn stops(self) -> &'static str {
        match self {
            Self::Library => {
                "Its books won't open until it's back, except copies already saved on this server. Reading progress, \
                 notes, accounts and the library's address are kept."
            }
            Self::Assistant => "Nobody can ask it anything. Chats already saved stay.",
            Self::ReadingAloud => "Its voices stop reading aloud. The other voices stay.",
            Self::Voice => "Live voice through it stops. The voice service's address and key are kept.",
            Self::Music => "Its music stops. What readers chose for their books is kept.",
            Self::BackupStorage => {
                "New backups won't be copied. The copies already made stay where they are, and so do the storage's \
                 details."
            }
            Self::Facts => {
                "What it found about authors and books isn't shown any more, and the next source fills in what it can. \
                 What your own library says and what you chose yourself stay."
            }
            Self::Video => "Its trailers stop playing. The films linked to your books stay linked.",
        }
    }
}

pub(crate) fn stops(manifest: &Manifest) -> String {
    let said: Vec<&str> = Kind::ALL
        .into_iter()
        .filter(|kind| manifest.provides(kind.contract()))
        .map(Kind::stops)
        .collect();
    if said.is_empty() {
        OTHERWISE.to_owned()
    } else {
        said.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{CONTRACTS, DRAFTS};

    #[test]
    fn every_contract_a_manifest_can_name_is_a_kind() {
        let named: Vec<&str> = CONTRACTS.iter().chain(&DRAFTS).map(|(name, _)| *name).collect();
        assert_eq!(named, Kind::ALL.map(Kind::contract));
    }
}
