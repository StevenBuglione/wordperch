use wordperch_core::language::Language;

use super::{AccountChange, By, LoanEnd, Machine, Matter, Reaches, Told, Words, chapter};

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

const YOURS: &str = "Tu posición, tus notas y tus resaltados siguen siendo tuyos.";

const BROWSERS: [&str; 7] = [
    "Edge",
    "Opera",
    "Samsung Internet",
    "Firefox",
    "Chrome",
    "Chromium",
    "Safari",
];

fn device(name: &str) -> String {
    match name.split_once(" on ") {
        Some((browser, system)) if BROWSERS.contains(&browser) => format!("{browser} en {system}"),
        _ => name.to_owned(),
    }
}

fn reader(name: Option<&str>) -> &str {
    name.unwrap_or("Otro lector")
}

const fn machine(machine: Machine) -> &'static str {
    match machine {
        Machine::Phone => "un teléfono",
        Machine::Tablet => "una tableta",
        Machine::Browser => "un navegador",
        Machine::Tv => "un televisor",
        Machine::Unknown => "un dispositivo",
    }
}

fn day(month: u8, day: u8) -> String {
    let month = usize::from(month.saturating_sub(1)) % MONTHS.len();
    format!("{day} de {}", MONTHS.get(month).copied().unwrap_or_default())
}

fn loan_ended(title: &str, why: &LoanEnd) -> Words {
    let body = match why {
        LoanEnd::WentBack(to) => format!("Volvió a {}. {YOURS}", to.as_deref().unwrap_or("otro lector")),
        LoanEnd::LenderLostIt(lender) => format!("{} ya no puede abrirlo. {YOURS}", reader(lender.as_deref())),
        LoanEnd::LendingOff => format!("Quien administra tu servidor desactivó los préstamos. {YOURS}"),
    };
    Words::new(format!("Tu préstamo de {title} ha terminado"), body)
}

fn account(by: &By, change: &AccountChange) -> Words {
    let (own, who) = match by {
        By::You => (true, ""),
        By::Admin(name) => (false, name.as_deref().unwrap_or("Un administrador")),
        By::ServerCode => (false, "Alguien con el código del ordenador del servidor"),
    };
    let did = |yours: &str, theirs: &str| {
        if own {
            yours.to_owned()
        } else {
            format!("{who} {theirs}")
        }
    };
    let (title, body) = match change {
        AccountChange::NewCode { replaces: true } => (
            "Nuevo código para entrar en tu cuenta",
            did("Has creado", "ha creado")
                + " un nuevo código para tu cuenta. Al usarlo se elige otra contraseña y se cierra la sesión en tus dispositivos.",
        ),
        AccountChange::NewCode { replaces: false } => (
            "Nuevo código para entrar en tu cuenta",
            did("Has creado", "ha creado") + " un código para tu cuenta. Quien lo use puede entrar como si fueras tú.",
        ),
        AccountChange::SignedOut { device } => (
            "Se cerró la sesión en uno de tus dispositivos",
            format!(
                "{} en {}. Tus libros, tus notas y tu progreso siguen en tu cuenta.",
                did("Has cerrado tu sesión", "ha cerrado tu sesión"),
                device
                    .as_deref()
                    .map_or_else(|| "uno de tus dispositivos".to_owned(), self::device)
            ),
        ),
        AccountChange::ProviderUnlinked => (
            "Tu forma de iniciar sesión ha cambiado",
            did("Has desvinculado", "ha desvinculado")
                + " tu cuenta del otro servicio de inicio de sesión, así que ya no puedes entrar con él.",
        ),
        AccountChange::NowAdmin => (
            "Ahora administras el servidor",
            did("Te has dado", "te ha dado")
                + " permiso para administrar el servidor. Puedes abrir Tu servidor y gestionarlo.",
        ),
        AccountChange::NowReader => (
            "Ya no administras el servidor",
            did("Has cambiado", "ha cambiado") + " tu rol de Administrador a Lector. Ya no puedes abrir Tu servidor.",
        ),
    };
    Words::new(
        title,
        format!("{body} Si no lo esperabas, pregunta a quien administra tu servidor."),
    )
}

fn sign_in_ends(days: &str) -> String {
    match days {
        "0" => "La sesión de Tailscale termina en menos de un día".to_owned(),
        "1" => "La sesión de Tailscale termina en un día".to_owned(),
        days => format!("La sesión de Tailscale termina en {days} días"),
    }
}

fn address(code: &str) -> &'static str {
    match code {
        "tailscale_unreachable" => {
            "Tailscale no responde. Comprueba la conexión a internet del servidor. WordPerch lo sigue intentando."
        }
        "tailscale_sign_in_ended" => "La sesión de Tailscale ha terminado. Vuelve a iniciarla para usar la dirección.",
        "tailscale_removed" => {
            "Este servidor se quitó de tu cuenta de Tailscale. Vuelve a iniciar sesión para añadirlo."
        }
        "certificate_limited" => {
            "Let’s Encrypt solo da unos pocos certificados por semana a cada nombre. WordPerch lo intentará más tarde."
        }
        "certificate_not_made" => {
            "Let’s Encrypt no dio un certificado. WordPerch lo vuelve a intentar. Si continúa, comprueba que HTTPS esté activado en tu cuenta de Tailscale."
        }
        "address_not_found" => {
            "La dirección aún no lleva a ninguna parte, lo que puede durar unos minutos. Si continúa, comprueba que MagicDNS esté activado en tu cuenta de Tailscale."
        }
        "address_not_kept" => "El servidor no pudo guardar el cambio. Comprueba que tenga espacio en el disco.",
        "address_not_offered" => "Este servidor no puede crear una dirección segura.",
        "address_exists" => "Este servidor ya tiene una dirección que alguien configuró. WordPerch no la sustituye.",
        _ => {
            "La parte de WordPerch que mantiene la dirección no está en marcha. Vuelve a iniciar WordPerch en el servidor."
        }
    }
}

fn alert(kind: &str, name: &str) -> Option<Words> {
    const LOST: &str =
        "Si el servidor fallara hoy, se perderían las notas y posiciones de lectura más recientes de todos.";
    let (title, body) = match kind {
        "backup_failed" => ("La última copia no terminó".to_owned(), LOST),
        "backup_missing" => ("Tres días sin copia".to_owned(), LOST),
        "copy_failed" => (
            "Las copias no llegan a tu almacenamiento".to_owned(),
            "Tu servidor conserva las suyas. La página Copias explica qué ocurre.",
        ),
        "copy_gone" => (
            "Falta una copia en tu almacenamiento".to_owned(),
            "Antes estaba ahí. WordPerch envía otra.",
        ),
        "disk_full" => (
            format!("Tu servidor está lleno al {}", name.replace('%', " %")),
            "Cuando se llene, los lectores no podrán guardar su posición y no habrá más copias. Eliminar copias antiguas puede ayudar.",
        ),
        "library_silent" => (
            format!("{name} no responde"),
            "Los lectores no pueden abrir sus libros si no los han descargado. Comprueba que esté en marcha.",
        ),
        "approval_waiting" => (
            format!("{name} te está esperando"),
            "Seguirá desactivado para los lectores hasta que revises lo que pide.",
        ),
        "server_update" => (
            format!("WordPerch {name} está disponible"),
            "Puedes instalarlo desde Actualizaciones, en Tu servidor.",
        ),
        "update_failed" => (
            format!("La actualización a WordPerch {name} no funcionó"),
            "Tu servidor sigue con la versión anterior y todo sigue ahí. Abre Actualizaciones para ver por qué.",
        ),
        "address_trouble" => (
            "No se puede llegar a tu servidor fuera de casa".to_owned(),
            address(name),
        ),
        "sign_in_ends" => (
            sign_in_ends(name),
            "Vuelve a iniciar sesión antes de ese día y nada dejará de funcionar.",
        ),
        _ => return None,
    };
    Some(Words::new(title, body))
}

fn waits(number: Option<i32>, reaches: &Reaches) -> Words {
    let numbered = number.map(|number| chapter(number, Language::Spanish).to_lowercase());
    let title = numbered.as_ref().map_or_else(
        || "Una respuesta espera a un capítulo posterior".to_owned(),
        |chapter| format!("Una respuesta espera al {chapter}"),
    );
    let body = match reaches {
        Reaches::PlaceIsPast => format!(
            "Tu posición ya ha pasado {}, pero WordPerch no te ha visto leer hasta ahí en este servidor. En X-Ray, dentro del libro, «Marcar como leído hasta mi posición» la abre.",
            numbered.map_or_else(|| "ese capítulo".to_owned(), |chapter| format!("el {chapter}"))
        ),
        Reaches::NotYet { title } => format!(
            "Habla de {title} hasta {}, así que se abre cuando llegues.",
            numbered.map_or_else(|| "un capítulo posterior".to_owned(), |chapter| format!("el {chapter}"))
        ),
    };
    Words::new(title, body)
}

fn draft(from: Option<&str>, chapter: Option<&str>, title: &str, written: Option<&str>) -> Words {
    let place = chapter.map_or_else(|| title.to_owned(), |chapter| format!("{chapter} de {title}"));
    Words::new(
        format!(
            "Termina tu nota de {}",
            from.map_or_else(|| "otro dispositivo".to_owned(), device)
        ),
        match written {
            None => format!("Una nota en {place}, aún sin escribir."),
            Some(written) => format!("«{written}», en {place}."),
        },
    )
}

fn replied(about: &Matter, reply: &str) -> Words {
    Words::new(
        match about {
            Matter::Idea => "Respuesta a tu idea".to_owned(),
            Matter::Problem => "Respuesta a tu aviso de un problema".to_owned(),
            Matter::Book(title) => {
                format!("Respuesta a tu aviso sobre {}", title.as_deref().unwrap_or("un libro"))
            }
        },
        reply,
    )
}

fn asks_to_open(person: Option<&str>, kind: Machine, name: Option<&str>) -> Words {
    let whose = person.map_or_else(|| "Piden".to_owned(), |person| format!("{person} pide"));
    let named = name.map_or_else(|| machine(kind).to_owned(), device);
    Words::new(
        if person.is_some() {
            "Otra persona que administra te necesita"
        } else {
            "¿Eres tú?"
        },
        format!(
            "{whose} abrir Tu servidor desde {named}. Para responder, abre WordPerch en menos de cinco minutos \
                     en un teléfono que ya pueda."
        ),
    )
}

fn looked(about: &Matter, done: bool, said: &str) -> Words {
    let what = match about {
        Matter::Idea => "tu idea",
        Matter::Problem => "tu aviso de un problema",
        Matter::Book(_) => "tu aviso sobre un libro",
    };
    let did = if done { "ya se ha ocupado de" } else { "ha leído" };
    Words::new(
        format!("Quien administra tu servidor {did} {what}"),
        format!("«{said}»"),
    )
}

pub(super) fn words(told: &Told) -> Words {
    match told {
        Told::Lent {
            by,
            title,
            month,
            day: date,
        } => Words::new(
            format!("{} te ha prestado {title}", reader(by.as_deref())),
            format!(
                "Puedes leerlo hasta el {}. Tu posición, tus notas y tus resaltados seguirán siendo tuyos cuando lo devuelvas.",
                day(*month, *date)
            ),
        ),
        Told::GaveBack { by, title } => Words::new(
            format!("{} ha devuelto {title}", reader(by.as_deref())),
            "Ya no está prestado a nadie.",
        ),
        Told::AskedBack { by, title } => Words::new(
            format!("{} ha pedido que le devuelvas {title}", reader(by.as_deref())),
            YOURS,
        ),
        Told::LoanEnded { title, why } => loan_ended(title, why),
        Told::LoanIsBack { by, title } => Words::new(
            format!("{title} ha vuelto"),
            format!(
                "El préstamo de {} ha terminado.",
                by.as_deref().unwrap_or("otro lector")
            ),
        ),
        Told::Replied { about, reply } => replied(about, reply),
        Told::SignedIn { machine: kind, name } => Words::new(
            "Nuevo inicio de sesión en tu cuenta",
            format!(
                "Se acaba de iniciar sesión en {}. Si no has sido tú, cierra esa sesión.",
                name.as_deref().map_or_else(|| machine(*kind).to_owned(), device)
            ),
        ),
        Told::AsksToOpen {
            person,
            machine: kind,
            name,
        } => asks_to_open(person.as_deref(), *kind, name.as_deref()),
        Told::AccountChanged { by, change } => account(by, change),
        Told::ServerAlert {
            kind,
            name,
            title,
            cause,
        } => alert(kind, name).unwrap_or_else(|| Words::new(title, cause)),
        Told::BooksAdded { count, first } => Words::new(
            format!("{count} libros nuevos en tu servidor"),
            format!("Entre ellos, {first}. Los ha añadido quien administra tu servidor."),
        ),
        Told::BookAdded { title } => Words::new(format!("{title} está en tu biblioteca"), "Añadido a tu servidor."),
        Told::XrayReady { title } => Words::new(
            format!("El X-Ray de {title} está listo"),
            "Personas, lugares y resúmenes, hasta donde has leído.",
        ),
        Told::Looked { about, done, said } => looked(about, *done, said),
        Told::ReplyWaits { chapter, reaches } => waits(*chapter, reaches),
        Told::Draft {
            from,
            chapter,
            title,
            written,
        } => draft(from.as_deref(), chapter.as_deref(), title, written.as_deref()),
        Told::News { count, last } => Words::new(format!("{count} novedades en tu bandeja de entrada"), last),
        Told::AlertsWork { device: name } => Words::new(
            format!("Las notificaciones funcionan en {}", device(name)),
            "Las novedades de tu servidor llegarán aquí, también con WordPerch cerrado.",
        ),
        Told::IsItYou { tv } => Words::new(format!("¿Eres tú en {tv}?"), "Abre WordPerch para decir que sí."),
        Told::PluginReady { name } => Words::new(format!("{name} está listo"), "Inicia sesión para empezar a usarlo."),
    }
}
