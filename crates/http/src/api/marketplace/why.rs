use serde::{Deserialize, Serialize};
use wordperch_agents::updates::{Outcome, UpdateRecord};
use wordperch_core::language::Language;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Why {
    NotDownloaded { vendor: Option<String> },
    NotAsPublished { vendor: Option<String> },
    NotPrepared,
    NotSound,
    Interrupted,
    Unready,
    Unfinished,
    Cancelled,
    Stopped,
    NotSaved,
    Refused { detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Trouble {
    pub(super) why: Why,
    pub(super) still_works: bool,
}

impl From<Why> for Trouble {
    fn from(why: Why) -> Self {
        Self {
            why,
            still_works: false,
        }
    }
}

impl Trouble {
    pub(super) const fn but_it_works(why: Why) -> Self {
        Self { why, still_works: true }
    }

    pub(super) fn words(&self, language: Language) -> String {
        let why = self.why.words(language);
        if !self.still_works {
            return why;
        }
        let works = language.pick(
            "The version you have still works.",
            "La versión que tienes sigue funcionando.",
        );
        format!("{why} {works}")
    }
}

impl Why {
    pub(super) fn of(record: &UpdateRecord, vendor: Option<String>) -> Option<Self> {
        if record.outcome != Outcome::Failed {
            return None;
        }
        let first = record.reasons.first().map_or("", String::as_str);
        Some(if first.contains("recipe's checksum") {
            Self::NotAsPublished { vendor }
        } else if first.starts_with("The program could not be fetched") {
            Self::NotDownloaded { vendor }
        } else if first.starts_with("The image could not be built") {
            Self::NotPrepared
        } else {
            Self::NotSound
        })
    }

    pub(super) fn kept(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    pub(super) fn read(kept: &str, language: Language) -> String {
        serde_json::from_str::<Self>(kept).map_or_else(|_| kept.to_owned(), |why| why.words(language))
    }

    pub(super) fn words(&self, language: Language) -> String {
        let said = match self {
            Self::NotDownloaded { vendor } => return not_downloaded(vendor.as_deref(), language),
            Self::NotAsPublished { vendor } => return not_as_published(vendor.as_deref(), language),
            Self::Refused { detail } => {
                let detail = wordperch_agents::words::said(detail, language);
                return wordperch_plugins_api::words::said(&detail, language);
            }
            Self::NotPrepared => language.pick(
                "The program couldn't be prepared on this server. Try again, and check that the disk isn't full.",
                "El programa no se pudo preparar en este servidor. Vuelve a intentarlo y comprueba que el disco no \
                 esté lleno.",
            ),
            Self::NotSound => language.pick(
                "The program didn't pass WordPerch's check, so it wasn't turned on.",
                "El programa no pasó la comprobación de WordPerch, así que no se activó.",
            ),
            Self::Interrupted => language.pick(
                "It stopped before it finished. Try again.",
                "Se detuvo antes de terminar. Vuelve a intentarlo.",
            ),
            Self::Unready => language.pick(
                "Its program has to be prepared again before it can answer.",
                "Hay que volver a preparar su programa antes de que pueda responder.",
            ),
            Self::Unfinished => language.pick("The update didn't finish.", "La actualización no terminó."),
            Self::Cancelled => language.pick("The update was cancelled.", "La actualización se canceló."),
            Self::Stopped => language.pick("The update stopped.", "La actualización se detuvo."),
            Self::NotSaved => language.pick("The update couldn't be saved.", "No se pudo guardar la actualización."),
        };
        said.to_owned()
    }
}

fn not_as_published(vendor: Option<&str>, language: Language) -> String {
    match language {
        Language::English => {
            let vendor = vendor.unwrap_or("the vendor");
            format!("The file from {vendor} wasn't the one WordPerch expected, so it was thrown away. Try again later.")
        }
        Language::Spanish => {
            let vendor = vendor.map_or_else(|| "del proveedor".to_owned(), |vendor| format!("de {vendor}"));
            format!(
                "El archivo {vendor} no era el que WordPerch esperaba, así que se descartó. Vuelve a intentarlo más \
                 tarde."
            )
        }
    }
}

fn not_downloaded(vendor: Option<&str>, language: Language) -> String {
    match language {
        Language::English => {
            let vendor = vendor.unwrap_or("the vendor");
            format!(
                "The download from {vendor} didn't finish. Check this server's internet connection, then try again."
            )
        }
        Language::Spanish => {
            let vendor = vendor.map_or_else(|| "del proveedor".to_owned(), |vendor| format!("de {vendor}"));
            format!(
                "La descarga {vendor} no terminó. Revisa la conexión a internet de este servidor y vuelve a intentarlo."
            )
        }
    }
}

pub(super) fn no_sandbox(language: Language) -> &'static str {
    language.pick(
        "This server can't run AI programs yet. Its sandbox isn't available.",
        "Este servidor todavía no puede ejecutar programas de IA. Su entorno aislado no está disponible.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_install_is_told_in_the_language_of_whoever_looks() {
        let vendor = Some("OpenAI".to_owned());
        let kept = Why::NotDownloaded { vendor }.kept().unwrap();
        assert_eq!(
            Why::read(&kept, Language::English),
            "The download from OpenAI didn't finish. Check this server's internet connection, then try again."
        );
        assert_eq!(
            Why::read(&kept, Language::Spanish),
            "La descarga de OpenAI no terminó. Revisa la conexión a internet de este servidor y vuelve a intentarlo."
        );
    }

    #[test]
    fn a_sentence_kept_by_an_earlier_version_stays_as_it_is() {
        let before = "It stopped before it finished. Try again.";
        assert_eq!(Why::read(before, Language::Spanish), before);
    }
}
