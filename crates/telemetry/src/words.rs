use wordperch_core::language::Language;
use wordperch_signals::event::SLOW;
use wordperch_signals::record::{Field, Record, Severity};
use wordperch_signals::{Label, device};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Trouble {
    pub(crate) happened: bool,
    pub(crate) what: Option<String>,
    pub(crate) reason: Option<String>,
}

const WHAT: [&str; 7] = [
    "http.route",
    "wordperch.job",
    "wordperch.plugin",
    "wordperch.library.action",
    "gen_ai.tool.name",
    "gen_ai.operation.name",
    "exception.type",
];

const REASON: [&str; 3] = ["error.type", "http.response.status_code", "wordperch.outcome"];

const LIMITS: [&str; 4] = ["blank", "too_many_steps", "too_much_text", "out_of_time"];

fn plain(field: &Field) -> Option<String> {
    match field {
        Field::Label(label) => Some(label.as_str().to_owned()),
        Field::Name(name) => Some(name.as_str().to_owned()),
        Field::Number(number) => Some(number.to_string()),
        Field::Flag(_) | Field::Stack(_) | Field::Id(_) | Field::Content(_) => None,
    }
}

fn named(record: &Record, name: &str) -> Option<String> {
    let (_, field) = record.fields().iter().find(|(label, _)| label.as_str() == name)?;
    plain(field)
}

fn frames(record: &Record) -> bool {
    named(record, "wordperch.frames.slow").is_some_and(|slow| slow != "0")
}

fn counted_under_reader(record: &Record) -> bool {
    record.kind() == Label::new("device_frames")
        && named(record, "app.screen.name").is_some_and(|screen| device::part_of_reader(&screen))
}

fn limit(record: &Record) -> Option<String> {
    named(record, "wordperch.outcome").filter(|outcome| LIMITS.contains(&outcome.as_str()))
}

pub(crate) fn trouble(record: &Record) -> Trouble {
    if counted_under_reader(record) {
        return Trouble::default();
    }
    let refused = named(record, "wordperch.outcome").as_deref() == Some("refused");
    if refused && record.kind() == Label::new("agent_tool") {
        return Trouble::default();
    }
    let slow = record.took().is_some_and(|took| took >= SLOW);
    if limit(record).is_some() && named(record, "gen_ai.operation.name").as_deref() == Some("talk") {
        return Trouble::default();
    }
    let bad = matches!(record.shown_severity(), Severity::Warn | Severity::Error);
    if !(bad || frames(record) || (slow && record.kind() != Label::new("turn"))) {
        return Trouble::default();
    }
    let place = || {
        let file = named(record, "code.file.path")?;
        Some(format!("{file}:{}", named(record, "code.line.number")?))
    };
    Trouble {
        happened: true,
        what: WHAT.iter().find_map(|name| named(record, name)).or_else(place),
        reason: if bad {
            limit(record)
                .or_else(|| REASON.iter().find_map(|name| named(record, name)))
                .or_else(|| named(record, "message"))
        } else {
            Some("slow".to_owned())
        },
    }
}

type Both = (&'static str, &'static str);

const DIDNT_WORK: Both = ("didn’t work", "no funcionó");

const fn said((english, spanish): Both, language: Language) -> &'static str {
    match language {
        Language::English => english,
        Language::Spanish => spanish,
    }
}

fn place(route: &str) -> Both {
    let local = route.strip_prefix("/api/v2/").unwrap_or(route);
    let local = local.strip_prefix("display/").unwrap_or(local);
    let mut parts = local.trim_start_matches('/').split('/');
    let first = parts.next().unwrap_or_default();
    let area = if first == "me" {
        parts.next().unwrap_or("me")
    } else {
        first
    };
    match (area, parts.next()) {
        ("search", _) | ("notes", Some("search")) => ("A search", "Una búsqueda"),
        ("home" | "up-next" | "showcase", _) => ("Loading Home", "Cargar Inicio"),
        ("books", None) | ("libraries" | "authors" | "series" | "lists" | "shelves" | "covers", _) => {
            ("Loading the library", "Cargar la biblioteca")
        }
        ("books" | "editions" | "reading" | "loans", _) => ("Loading a book", "Cargar un libro"),
        ("notes" | "note-drafts" | "notebook" | "highlights" | "bookmarks", _) => {
            ("Loading or saving a note", "Cargar o guardar una nota")
        }
        ("ai" | "intelligence" | "assistant" | "ask-history", _) => ("An AI request", "Una petición a la IA"),
        ("voice", _) => ("Live voice", "La voz en directo"),
        ("speech", _) => ("Reading aloud", "La lectura en voz alta"),
        ("music", _) => ("Music", "La música"),
        ("auth" | "setup" | "pairings" | "agent-requests" | "sign-in" | "session", _) => {
            ("Signing in", "Iniciar sesión")
        }
        ("admin", _) => ("A page of Your server", "Una página de Tu servidor"),
        ("reader", _) => ("Loading the web reader", "Cargar el lector web"),
        _ => ("A request to your server", "Una petición a tu servidor"),
    }
}

fn work(job: &str) -> Both {
    match job {
        "backup" => ("A backup", "Una copia de seguridad"),
        "backup_copy" => (
            "Copying a backup to your storage",
            "Enviar una copia a tu almacenamiento",
        ),
        "backup_fetch" => (
            "Fetching a backup from your storage",
            "Traer una copia de tu almacenamiento",
        ),
        "restore" => ("Restoring a backup", "Restaurar una copia"),
        "catalog_sync" => ("Checking your library for changes", "Buscar cambios en tu biblioteca"),
        "prepare_book" => ("Getting a book ready", "Preparar un libro"),
        "sign_in_provider" => (
            "Checking the sign-in service",
            "Comprobar el servicio de inicio de sesión",
        ),
        "home_edition" => ("Preparing Home", "Preparar Inicio"),
        "push" => ("Sending notifications", "Enviar notificaciones"),
        "study_sweep" => ("Tidying up study cards", "Ordenar las tarjetas de estudio"),
        "automations" => ("Running automations", "Ejecutar automatizaciones"),
        _ => ("Work in the background", "Una tarea en segundo plano"),
    }
}

fn cause(reason: &str) -> Option<Both> {
    Some(match reason {
        "disk_full" | "backup_no_space" | "restore_no_space" => ("the disk is full", "el disco está lleno"),
        "backup_write_failed" | "restore_write_failed" => {
            ("the file couldn’t be written", "no se pudo escribir el archivo")
        }
        "backup_check_failed" => ("the file didn’t pass its check", "el archivo no superó la comprobación"),
        "database_busy" => ("the server was busy", "el servidor estaba ocupado"),
        "database_damaged" => ("the database is damaged", "la base de datos está dañada"),
        "timed_out" => ("it took too long", "tardó demasiado"),
        "connection_refused" | "connection_lost" | "name_not_found" | "unreachable" => {
            ("it couldn’t connect", "no se pudo conectar")
        }
        "certificate_refused" => ("the connection wasn’t secure", "la conexión no era segura"),
        "permission_denied" => ("it wasn’t allowed to", "no tenía permiso"),
        "unauthorized" => ("the sign-in or key was refused", "se rechazó la sesión o la clave"),
        "rate_limited" => ("it was asked for too often", "se pidió demasiadas veces"),
        "out_of_memory" => ("memory ran out", "se agotó la memoria"),
        "superseded" => ("a newer one took over", "otra más reciente la sustituyó"),
        "library_unavailable" => ("your library didn’t answer", "tu biblioteca no respondió"),
        "storage_key_refused" => ("the storage refused the key", "el almacenamiento rechazó la clave"),
        "storage_full" => ("the storage is full", "el almacenamiento está lleno"),
        "storage_busy" => ("the storage was busy", "el almacenamiento estaba ocupado"),
        "storage_unreachable" => ("the storage didn’t answer", "el almacenamiento no respondió"),
        "storage_changed" => ("what came back wasn’t what was sent", "lo recibido no era lo enviado"),
        "storage_failed" => ("the storage couldn’t do it", "el almacenamiento no pudo hacerlo"),
        "copy_key_locked" => ("the server couldn’t open its key", "el servidor no pudo abrir su clave"),
        "copy_unreadable" => ("the backup couldn’t be read", "no se pudo leer la copia"),
        "copy_damaged" | "backup_damaged" => ("the backup is damaged", "la copia está dañada"),
        "copy_newer" | "backup_newer" => (
            "it was made by a newer WordPerch",
            "la hizo una versión más reciente de WordPerch",
        ),
        "no_copies" => ("no backups were found there", "allí no se encontraron copias"),
        "restore_key_not_added" => (
            "the server’s key file couldn’t be changed",
            "no se pudo cambiar el archivo de claves del servidor",
        ),
        "restore_backup_failed" => (
            "what you have now couldn’t be backed up first",
            "antes no se pudo hacer una copia de lo que tienes ahora",
        ),
        "backup_not_upgraded" => ("it couldn’t be brought up to date", "no se pudo actualizar"),
        "restore_not_started" => (
            "the server couldn’t start with it",
            "el servidor no pudo arrancar con ella",
        ),
        "restore_interrupted" => ("the server stopped in the middle", "el servidor se detuvo a mitad"),
        _ => return None,
    })
}

fn answer(severity: &str, reason: Option<&str>) -> Both {
    match reason {
        Some("blank") => ("An AI answer came back empty", "Una respuesta de la IA llegó vacía"),
        Some("too_many_steps") => (
            "An AI answer stopped after looking up too much",
            "Una respuesta de la IA se detuvo tras consultar demasiado",
        ),
        Some("too_much_text") => (
            "An AI answer stopped after reading too much",
            "Una respuesta de la IA se detuvo tras leer demasiado",
        ),
        Some("out_of_time" | "slow") => ("An AI answer took too long", "Una respuesta de la IA tardó demasiado"),
        _ if severity == "warn" => (
            "An AI question wasn’t answered",
            "Una pregunta a la IA quedó sin respuesta",
        ),
        _ => ("An AI answer didn’t finish", "Una respuesta de la IA no terminó"),
    }
}

fn device(kind: &str) -> Both {
    match kind {
        "device_crash" => ("The app closed unexpectedly", "La app se cerró de forma inesperada"),
        "device_hang" => ("The app stopped responding", "La app dejó de responder"),
        "device_memory" => (
            "The app closed because the device ran out of memory",
            "La app se cerró porque el dispositivo se quedó sin memoria",
        ),
        "device_frames" => ("Scrolling wasn’t smooth", "El desplazamiento no fue fluido"),
        "device_start" => ("The app took too long to start", "La app tardó demasiado en abrirse"),
        "device_book" => ("Opening a book took too long", "Abrir un libro tardó demasiado"),
        "device_voice" => ("Live voice cut out", "La voz en directo se cortó"),
        _ => ("Something went wrong in the app", "Algo falló en la app"),
    }
}

pub(crate) fn told(
    (kind, severity): (&str, &str),
    what: Option<&str>,
    reason: Option<&str>,
    language: Language,
) -> String {
    let slow = reason == Some("slow");
    let ended = |who: Both, failed: Both| {
        let (who, failed) = (said(who, language), said(failed, language));
        if slow {
            return format!("{who} {}", said(("took too long", "tardó demasiado"), language));
        }
        match reason.and_then(cause) {
            Some(cause) => format!("{who} {failed}: {}", said(cause, language)),
            None => format!("{who} {failed}"),
        }
    };
    let whole = |words: Both| said(words, language).to_owned();
    let what = what.unwrap_or_default();
    match kind {
        "request" | "device_request" => ended(place(what), DIDNT_WORK),
        "job" => ended(work(what), ("didn’t finish", "no terminó")),
        "plugin" => ended(("A plugin", "Un complemento"), DIDNT_WORK),
        "library" => ended(("Your library", "Tu biblioteca"), ("didn’t answer", "no respondió")),
        "turn" => whole(answer(severity, reason)),
        "tool" => ended(
            ("A step of an AI answer", "Un paso de una respuesta de la IA"),
            DIDNT_WORK,
        ),
        "agent_tool" => ended(
            (
                "A request from a connected agent",
                "Una petición de un agente conectado",
            ),
            DIDNT_WORK,
        ),
        "panic" => whole(("Your server ran into a fault", "Tu servidor tuvo un fallo")),
        "log" => ended(
            ("Something on your server", "Algo en tu servidor"),
            ("went wrong", "falló"),
        ),
        kind if kind.starts_with("device_") => whole(device(kind)),
        _ => whole(("Something went wrong", "Algo falló")),
    }
}

pub(crate) fn step(kind: &str, language: Language) -> &'static str {
    let words = match kind {
        "started" => ("Your server started", "Tu servidor arrancó"),
        "device_start" => ("The app started", "La app se abrió"),
        "device_book" => ("A book was opened", "Se abrió un libro"),
        "device_frames" => ("The app was in use", "La app estaba en uso"),
        "device_voice" => ("Live voice was used", "Se usó la voz en directo"),
        "turn" => ("AI answered a question", "La IA respondió a una pregunta"),
        "agent_tool" => (
            "A connected agent asked for something",
            "Un agente conectado pidió algo",
        ),
        _ => ("Your server did some work", "Tu servidor hizo una tarea"),
    };
    said(words, language)
}

pub(crate) fn system(name: String, language: Language) -> String {
    match name.as_str() {
        "ios" => "iOS".to_owned(),
        "android" => "Android".to_owned(),
        "web" => said(("Browser", "Navegador"), language).to_owned(),
        _ => name,
    }
}

pub(crate) fn code(parts: &[Option<&str>]) -> String {
    let parts: Vec<&str> = parts.iter().flatten().copied().collect();
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_background_failure_names_the_operation_in_spanish() {
        for (job, name) in [
            ("backup_copy", "Enviar una copia a tu almacenamiento"),
            ("backup_fetch", "Traer una copia de tu almacenamiento"),
            ("restore", "Restaurar una copia"),
            ("catalog_sync", "Buscar cambios en tu biblioteca"),
            ("prepare_book", "Preparar un libro"),
            ("sign_in_provider", "Comprobar el servicio de inicio de sesión"),
            ("home_edition", "Preparar Inicio"),
            ("push", "Enviar notificaciones"),
            ("study_sweep", "Ordenar las tarjetas de estudio"),
            ("automations", "Ejecutar automatizaciones"),
            ("unknown", "Una tarea en segundo plano"),
        ] {
            assert_eq!(work(job).1, name);
        }
    }

    #[test]
    fn a_problem_reads_as_a_sentence_in_both_languages() {
        let told = |kind, what, reason| {
            let say = |language| told((kind, "error"), Some(what), Some(reason), language);
            (say(Language::English), say(Language::Spanish))
        };
        let both = |english: &str, spanish: &str| (english.to_owned(), spanish.to_owned());
        assert_eq!(
            told("job", "backup", "disk_full"),
            both(
                "A backup didn’t finish: the disk is full",
                "Una copia de seguridad no terminó: el disco está lleno"
            )
        );
        assert_eq!(
            told("request", "/api/v2/search", "slow"),
            both("A search took too long", "Una búsqueda tardó demasiado")
        );
        assert_eq!(
            told("device_crash", "", ""),
            both("The app closed unexpectedly", "La app se cerró de forma inesperada")
        );
        assert_eq!(told("later", "", ""), both("Something went wrong", "Algo falló"));
        assert_eq!(step("started", Language::Spanish), "Tu servidor arrancó");
        assert_eq!(system("web".to_owned(), Language::Spanish), "Navegador");
    }
}
