use wordperch_core::language::Language;
use wordperch_core::said;

const SAID: &[said::Pair] = &[
    ("Needs Podman on your server", "Necesita Podman en tu servidor"),
    (
        "Podman couldn't start. The server needs a systemd user session",
        "Podman no se pudo iniciar. El servidor necesita una sesión de usuario de systemd",
    ),
    (
        "Podman is installed but isn't answering on your server",
        "Podman está instalado, pero no responde en tu servidor",
    ),
    (
        "Podman must run as the server's own user, never as root",
        "Podman tiene que funcionar con el usuario propio del servidor, nunca como root",
    ),
    (
        "Podman must run rootless, as the server's own user and never as root",
        "Podman tiene que funcionar sin root, con el usuario propio del servidor y nunca como root",
    ),
    (
        "Podman {} is too old. WordPerch needs {} or newer",
        "Podman {} es demasiado antiguo. WordPerch necesita la versión {} o una más nueva",
    ),
    (
        "The one that comes with {} is too old. {} brings one that works",
        "El que trae {} es demasiado antiguo. {} trae uno que sirve",
    ),
    (
        "An administrator of that computer installs it with the system's package manager, and then WordPerch has to be restarted",
        "Un administrador de ese equipo lo instala con el gestor de paquetes del sistema, y después hay que reiniciar WordPerch",
    ),
    (
        "An administrator of that computer installs it with: {}",
        "Un administrador de ese equipo lo instala con: {}",
    ),
    (
        "AI programs run only in Podman on your server, and it isn't ready",
        "Los programas de IA solo funcionan en Podman, en tu servidor, y no está listo",
    ),
    (
        "AI programs now run only in Podman. Readers who signed in to one before need to sign in again",
        "Los programas de IA ahora solo funcionan en Podman. Quienes ya habían iniciado sesión en uno tienen que volver a hacerlo",
    ),
    (
        "Automatic downloads of this program aren't turned on yet",
        "Las descargas automáticas de este programa todavía no están activadas",
    ),
    (
        "This server can't build this program's image yet",
        "Este servidor todavía no puede preparar este programa",
    ),
    (
        "Place OpenAI's archive of the ChatGPT program {} on your server and set WORDPERCH_CODEX_ARCHIVE to it",
        "Pon en tu servidor el archivo de OpenAI con el programa de ChatGPT {} e indica su ruta en WORDPERCH_CODEX_ARCHIVE",
    ),
    (
        "Place the archive of the OpenRouter program {} on your server and set WORDPERCH_OPENCODE_ARCHIVE to it",
        "Pon en tu servidor el archivo del programa de OpenRouter {} e indica su ruta en WORDPERCH_OPENCODE_ARCHIVE",
    ),
    (
        "The image of {} has no build record. Update it from Admin",
        "El programa {} no tiene registro de cómo se preparó. Actualízalo desde Administración",
    ),
    (
        "Podman has no policy.json, the file that says which images it may use, so it can't build the sandbox",
        "Podman no tiene policy.json, el archivo que dice qué imágenes puede usar, así que no puede preparar el espacio aislado",
    ),
    ("The container engine did not answer", "Podman no respondió"),
    (
        "{} {} isn't available for this server's processor ({}): This recipe has no download for it",
        "{} {} no está disponible para el procesador de este servidor ({}): no hay descarga para él",
    ),
    (
        "{} {} isn't available for this server's processor ({}): The plugin names no download for it",
        "{} {} no está disponible para el procesador de este servidor ({}): el complemento no indica ninguna descarga para él",
    ),
    (
        "The plugin names no download for it",
        "El complemento no indica ninguna descarga para él",
    ),
    (
        "{} {} isn't available for this server's processor ({}): {}",
        "{} {} no está disponible para el procesador de este servidor ({}): {}",
    ),
    (
        "The program could not be fetched: {}",
        "El programa no se pudo descargar: {}",
    ),
    (
        "The image could not be built: {}",
        "El programa no se pudo preparar: {}",
    ),
    (
        "The program does not match the recipe's checksum",
        "El programa no coincide con la suma de comprobación de la receta",
    ),
    (
        "The recipe's base image is not on the approved list",
        "La imagen base de la receta no está en la lista aprobada",
    ),
    ("There is no image of {} yet", "Todavía no hay ninguna versión de {}"),
    (
        "There is no image of {} to roll back",
        "No hay ninguna versión de {} que deshacer",
    ),
    (
        "There is no earlier image of {} to go back to",
        "No hay ninguna versión anterior de {} a la que volver",
    ),
    ("There is no program called {}", "No hay ningún programa llamado {}"),
    (
        "{}'s terms are at {}. Read them there before you approve the download",
        "Las condiciones de {} están en {}. Léelas allí antes de aprobar la descarga",
    ),
    (
        "WordPerch hasn't reviewed this recipe. Turn on developer plugins in Admin, Plugins to use it",
        "WordPerch no ha revisado esta receta. Para usarla, activa los complementos de desarrollador en Administración, Complementos",
    ),
    (
        "WordPerch hasn't reviewed this recipe. To use it, turn on Developer plugins under Plugins, Custom plugins",
        "WordPerch no ha revisado esta receta. Para usarla, activa Complementos de desarrollador en Complementos, Complementos propios",
    ),
    (
        "This server can't keep recipe settings yet",
        "Este servidor todavía no puede guardar ajustes de recetas",
    ),
    (
        "Enter an OCI registry's address, like ghcr.io/example/recipes",
        "Escribe la dirección de un registro OCI, como ghcr.io/example/recipes",
    ),
    (
        "The registry's address is too long",
        "La dirección del registro es demasiado larga",
    ),
    (
        "The registry's address isn't valid",
        "La dirección del registro no es válida",
    ),
    (
        "Add between one and five public keys that sign its recipes",
        "Añade entre una y cinco claves públicas que firmen sus recetas",
    ),
    (
        "Paste the publisher's cosign public key, a P-256 key in PEM",
        "Pega la clave pública de cosign del editor, una clave P-256 en PEM",
    ),
    (
        "The recipe for {} {} needs WordPerch {} or newer. This server runs {}",
        "La receta de {} {} necesita WordPerch {} o una versión más nueva. Este servidor usa {}",
    ),
    (
        "The registry offers {} {}, revision {}, older than {}, revision {}, which this server already has. The newer recipe was kept",
        "El registro ofrece {} {}, revisión {}, más antigua que {}, revisión {}, que este servidor ya tiene. Se conservó la receta más nueva",
    ),
    (
        "The registry changed its recipe for {} {} without a new revision. The first one was kept",
        "El registro cambió su receta de {} {} sin una revisión nueva. Se conservó la primera",
    ),
    ("The recipe is larger than 64 KB", "La receta ocupa más de 64 KB"),
    ("The recipe isn't readable", "La receta no se puede leer"),
    (
        "The recipe uses format {}, and this WordPerch reads format {}. Update WordPerch to use it",
        "La receta usa el formato {}, y este WordPerch lee el formato {}. Actualiza WordPerch para usarla",
    ),
    ("The recipe is for {}, not {}", "La receta es para {}, no para {}"),
    (
        "The recipe's version numbers aren't valid",
        "Los números de versión de la receta no son válidos",
    ),
    (
        "The recipe names a platform this WordPerch doesn't know: {}",
        "La receta nombra una plataforma que este WordPerch no conoce: {}",
    ),
    (
        "The recipe must offer {} or say why it doesn't",
        "La receta tiene que ofrecer {} o decir por qué no",
    ),
    (
        "The recipe's reason for a missing platform isn't readable",
        "No se puede leer por qué a la receta le falta una plataforma",
    ),
    ("The recipe offers no download", "La receta no ofrece ninguna descarga"),
    (
        "The recipe asks for {} than this WordPerch allows {}",
        "La receta pide {} de lo que este WordPerch permite {}",
    ),
    (
        "The recipe starts {} or signs in to it in a way this WordPerch doesn't support",
        "La receta inicia {}, o inicia sesión en él, de una forma que este WordPerch no admite",
    ),
    (
        "The recipe's list of hosts isn't valid",
        "La lista de servidores de la receta no es válida",
    ),
    (
        "The recipe's limits are too low to start the program",
        "Los límites de la receta son demasiado bajos para iniciar el programa",
    ),
    (
        "The recipe's download isn't at {}'s official address",
        "La descarga de la receta no está en la dirección oficial de {}",
    ),
    (
        "The recipe has a checksum that isn't a SHA-256 or a SHA-512",
        "La receta tiene una suma de comprobación que no es SHA-256 ni SHA-512",
    ),
    (
        "The recipe adds a companion program {} doesn't use",
        "La receta añade un programa auxiliar que {} no usa",
    ),
    (
        "The recipe adds libraries {} doesn't use",
        "La receta añade bibliotecas que {} no usa",
    ),
    (
        "The recipe's libraries aren't packages from Debian's snapshot archive",
        "Las bibliotecas de la receta no son paquetes del archivo de instantáneas de Debian",
    ),
    (
        "The recipe's list of library files isn't valid",
        "La lista de archivos de biblioteca de la receta no es válida",
    ),
    (
        "The recipe has a field this WordPerch doesn't know: {}. Update WordPerch to use it",
        "La receta tiene un campo que este WordPerch no conoce: {}. Actualiza WordPerch para usarla",
    ),
    ("The recipe doesn't say its {}", "A la receta le falta {}"),
    (
        "The recipe isn't signed by a key you trust for this registry",
        "La receta no está firmada con una clave en la que confíes para este registro",
    ),
    (
        "The registry holds something other than a recipe this WordPerch reads",
        "El registro contiene algo que no es una receta que este WordPerch pueda leer",
    ),
    (
        "The registry has no recipe for this program",
        "El registro no tiene ninguna receta para este programa",
    ),
    (
        "The egress proxy is not running",
        "El proxy de salida no está en marcha",
    ),
    ("The server is stopping", "El servidor se está cerrando"),
    ("No hosts are declared for {}", "No hay servidores declarados para {}"),
    ("The proxy could not start: {}", "El proxy no se pudo iniciar: {}"),
    ("The proxy stopped", "El proxy se detuvo"),
    ("The proxy left its networks", "El proxy salió de sus redes"),
    ("The proxy's address changed", "La dirección del proxy cambió"),
];

pub fn said(kept: &str, language: Language) -> String {
    let again = |text: &str| said::again(SAID, text, language);
    let both = || {
        kept.match_indices(". ").find_map(|(at, stop)| {
            let (first, second) = (again(&kept[..at])?, again(&kept[at + stop.len()..])?);
            Some(format!("{first}. {second}"))
        })
    };
    let exact = SAID.iter().any(|(english, _)| *english == kept);
    let known = if exact {
        again(kept)
    } else {
        both().or_else(|| again(kept))
    };
    known.unwrap_or_else(|| kept.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{discovery, getting, host};

    #[test]
    fn what_stops_an_ai_program_is_said_in_the_readers_language() {
        for kept in [
            discovery::NONE,
            discovery::NOT_RUNNING,
            discovery::NOT_ROOTLESS,
            host::NO_ENGINE,
            host::SIGN_IN_AGAIN,
            host::VENDOR_WAITING,
            host::NOT_PORTED,
        ] {
            assert_eq!(said(kept, Language::English), kept);
            assert_ne!(said(kept, Language::Spanish), kept);
        }
        assert_eq!(
            said(
                "Podman 3.4.4 is too old. WordPerch needs 4.9 or newer",
                Language::Spanish
            ),
            "Podman 3.4.4 es demasiado antiguo. WordPerch necesita la versión 4.9 o una más nueva"
        );
    }

    #[test]
    fn the_way_to_get_podman_is_said_after_what_is_missing() {
        let found = getting::Getting {
            says: "An administrator of that computer installs it with: apt install podman".to_owned(),
            command: None,
        };
        let kept = getting::with(discovery::NONE, Some(&found));
        let spanish = said(&kept, Language::Spanish);
        assert_eq!(
            spanish,
            "Necesita Podman en tu servidor. Un administrador de ese equipo lo instala con: apt install podman"
        );
    }

    #[test]
    fn a_missing_download_keeps_the_programs_name() {
        let kept = "Claude 9.0.0 isn't available for this server's processor (linux/arm64): This recipe has no download for it";
        assert_eq!(
            said(kept, Language::Spanish),
            "Claude 9.0.0 no está disponible para el procesador de este servidor (linux/arm64): no hay descarga para él"
        );
    }

    #[test]
    fn both_languages_carry_the_same_values() {
        assert_eq!(said::uneven(SAID), Vec::<&str>::new());
    }
}
