use wordperch_core::language::Language;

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

    fn stops(self, language: Language) -> &'static str {
        match self {
            Self::Library => language.pick(
                "Its books won't open until it's back, except copies already saved on this server. Reading progress, \
                 notes, accounts and the library's address are kept.",
                "Sus libros no se abrirán hasta que vuelva, salvo las copias ya guardadas en este servidor. Se \
                 conservan el progreso de lectura, las notas, las cuentas y la dirección de la biblioteca.",
            ),
            Self::Assistant => language.pick(
                "Nobody can ask it anything. Chats already saved stay.",
                "Nadie podrá preguntarle nada. Los chats ya guardados se conservan.",
            ),
            Self::ReadingAloud => language.pick(
                "Its voices stop reading aloud. The other voices stay.",
                "Sus voces dejan de leer en voz alta. Las demás voces se quedan.",
            ),
            Self::Voice => language.pick(
                "Live voice through it stops. The voice service's address and key are kept.",
                "La voz en directo que pasa por él deja de funcionar. Se conservan la dirección y la clave del \
                 servicio de voz.",
            ),
            Self::Music => language.pick(
                "Its music stops. What readers chose for their books is kept.",
                "Su música deja de sonar. Se conserva lo que los lectores eligieron para sus libros.",
            ),
            Self::BackupStorage => language.pick(
                "New backups won't be copied. The copies already made stay where they are, and so do the storage's \
                 details.",
                "Las copias de seguridad nuevas no se copiarán. Las ya hechas se quedan donde están, y también los \
                 datos del almacenamiento.",
            ),
            Self::Facts => language.pick(
                "What it found about authors and books isn't shown any more, and the next source fills in what it \
                 can. What your own library says and what you chose yourself stay.",
                "Deja de mostrarse lo que encontró sobre autores y libros, y la siguiente fuente completa lo que \
                 pueda. Se conserva lo que dice tu propia biblioteca y lo que elegiste tú.",
            ),
            Self::Video => language.pick(
                "Its trailers stop playing. The films linked to your books stay linked.",
                "Sus tráileres dejan de reproducirse. Las películas vinculadas a tus libros siguen vinculadas.",
            ),
        }
    }
}

pub(crate) fn stops(manifest: &Manifest, language: Language) -> String {
    let said: Vec<&str> = Kind::ALL
        .into_iter()
        .filter(|kind| manifest.provides(kind.contract()))
        .map(|kind| kind.stops(language))
        .collect();
    if said.is_empty() {
        let otherwise = language.pick(
            "What it adds to WordPerch goes away. Everything else stays.",
            "Desaparece lo que añade a WordPerch. Todo lo demás se queda.",
        );
        otherwise.to_owned()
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
