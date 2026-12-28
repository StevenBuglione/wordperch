use wordperch_core::language::Language;

use super::API;
use super::wire::ApiRange;

pub(super) enum Refusal<'a> {
    Incomplete(Option<&'a str>),
    Api(&'a ApiRange),
    Reserved,
    FromAnotherRegistry,
    InstalledAnotherWay,
    Older(Option<&'a str>),
    Changed,
}

impl Refusal<'_> {
    pub(super) const fn code(&self) -> &'static str {
        match self {
            Self::Incomplete(_) => "invalid_listing",
            Self::Api(_) => "plugin_api_mismatch",
            Self::Reserved => "plugin_id_reserved",
            Self::FromAnotherRegistry | Self::InstalledAnotherWay => "plugin_id_taken",
            Self::Older(_) => "plugin_downgrade",
            Self::Changed => "package_changed",
        }
    }

    pub(super) fn words(&self, language: Language) -> String {
        match self {
            Self::Incomplete(first) => {
                let missing = language.pick(
                    "it needs a publisher, a digest and a size",
                    "le faltan el editor, la huella o el tamaño",
                );
                let listing = language.pick("The listing is incomplete", "A la ficha le faltan datos");
                format!("{listing}: {}.", first.unwrap_or(missing))
            }
            Self::Api(range) => mismatch(range, language),
            Self::Reserved => language
                .pick(
                    "Only the original publisher can supply this bundled plugin.",
                    "Solo el editor original puede ofrecer este complemento incluido.",
                )
                .into(),
            Self::FromAnotherRegistry => language
                .pick("Installed from another registry.", "Instalado desde otro registro.")
                .into(),
            Self::InstalledAnotherWay => language
                .pick(
                    "A plugin you installed another way already uses this id.",
                    "Un complemento que instalaste de otra forma ya usa este id.",
                )
                .into(),
            Self::Older(None) => language
                .pick(
                    "Older than the installed plugin.",
                    "Más antiguo que el complemento instalado.",
                )
                .into(),
            Self::Older(Some(installed)) => {
                let older = language.pick("Older than the installed", "Más antiguo que la versión instalada,");
                format!("{older} {installed}.")
            }
            Self::Changed => language
                .pick(
                    "The registry lists a different package for the installed version.",
                    "El registro ofrece un paquete distinto para la versión instalada.",
                )
                .into(),
        }
    }
}

fn mismatch(range: &ApiRange, language: Language) -> String {
    let (min, (major, minor)) = (&range.min, API);
    match language {
        Language::English => range.max.as_ref().map_or_else(
            || format!("Made for plugin API {min} and later; this server has {major}.{minor}."),
            |max| format!("Made for plugin API {min} to {max}; this server has {major}.{minor}."),
        ),
        Language::Spanish => range.max.as_ref().map_or_else(
            || format!("Hecho para la API de complementos {min} o posterior; este servidor tiene la {major}.{minor}."),
            |max| {
                format!(
                    "Hecho para la API de complementos de la {min} a la {max}; este servidor tiene la {major}.{minor}."
                )
            },
        ),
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
    fn the_mismatch_sentence_names_the_range() {
        assert_eq!(
            mismatch(&range("1.0", None), Language::English),
            "Made for plugin API 1.0 and later; this server has 2.10."
        );
        assert_eq!(
            mismatch(&range("1.0", Some("1.9")), Language::English),
            "Made for plugin API 1.0 to 1.9; this server has 2.10."
        );
        assert_eq!(
            mismatch(&range("1.0", Some("1.9")), Language::Spanish),
            "Hecho para la API de complementos de la 1.0 a la 1.9; este servidor tiene la 2.10."
        );
    }
}
