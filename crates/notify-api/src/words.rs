use wordperch_core::language::Language;

pub type Words = fn(Language) -> &'static str;

pub fn plugin_off(language: Language) -> &'static str {
    language.pick("You turned this plugin off.", "Has desactivado este complemento.")
}

pub fn plugin_stopped(language: Language) -> &'static str {
    language.pick("The plugin isn't running.", "El complemento no está en marcha.")
}

pub fn plugin_failed(language: Language) -> &'static str {
    language.pick("The plugin failed.", "El complemento ha fallado.")
}

pub fn plugin_past(language: Language) -> &'static str {
    language.pick(
        "The plugin no longer takes this event.",
        "El complemento ya no recibe este tipo de notificación.",
    )
}

pub fn plugin_took(language: Language) -> &'static str {
    language.pick("Sent to the plugin.", "Enviado al complemento.")
}

pub fn too_slow(language: Language) -> &'static str {
    language.pick("It took too long to answer.", "Ha tardado demasiado en responder.")
}

pub fn unsent(language: Language) -> &'static str {
    language.pick("It couldn't be sent.", "No se ha podido enviar.")
}

pub fn address_refused(language: Language) -> &'static str {
    language.pick("The address isn't allowed.", "Esa dirección no está permitida.")
}

pub fn address_missing(language: Language) -> &'static str {
    language.pick("The webhook has no address.", "El webhook no tiene dirección.")
}

pub fn webhook_locked(language: Language) -> &'static str {
    language.pick(
        "The webhook's secret can't be read yet.",
        "Todavía no se puede leer el secreto del webhook.",
    )
}

pub fn webhook(language: Language) -> &'static str {
    language.pick("The webhook", "El webhook")
}

pub fn highlights_only(language: Language) -> &'static str {
    language.pick(
        "Readwise takes highlights and notes only.",
        "Readwise solo recibe resaltados y notas.",
    )
}

pub fn no_quote(language: Language) -> &'static str {
    language.pick(
        "There is no highlighted text to send.",
        "No hay texto resaltado que enviar.",
    )
}

pub fn token_locked(language: Language) -> &'static str {
    language.pick(
        "The Readwise token can't be read yet.",
        "Todavía no se puede leer el token de Readwise.",
    )
}

pub fn token_unreadable(language: Language) -> &'static str {
    language.pick(
        "The Readwise token can't be read.",
        "No se puede leer el token de Readwise.",
    )
}

pub fn no_folder(language: Language) -> &'static str {
    language.pick(
        "The owner hasn't set a folder for exports on this server.",
        "El administrador del servidor no ha elegido una carpeta para exportar.",
    )
}

pub fn folder_gone(language: Language) -> &'static str {
    language.pick(
        "The owner no longer exports to a folder on this server.",
        "El administrador del servidor ya no permite exportar a una carpeta.",
    )
}

pub fn folder_works(language: Language) -> &'static str {
    language.pick("The folder can be written.", "Se puede escribir en la carpeta.")
}

pub fn folder_closed(language: Language) -> &'static str {
    language.pick("The folder can't be written.", "No se puede escribir en la carpeta.")
}

pub fn not_chosen(language: Language) -> &'static str {
    language.pick("No longer chosen.", "Ya no está elegido.")
}

pub fn book_hidden(language: Language) -> &'static str {
    language.pick("You can no longer see this book.", "Ya no puedes ver este libro.")
}

pub fn library_unlinked(language: Language) -> &'static str {
    language.pick(
        "It waits until you link your library again.",
        "Espera a que vuelvas a conectar tu biblioteca.",
    )
}

pub fn book_private(language: Language) -> &'static str {
    language.pick("This book is private.", "Este libro es privado.")
}

pub fn note_deleted(language: Language) -> &'static str {
    language.pick("The note was deleted.", "La nota se ha eliminado.")
}

pub fn keys_closed(language: Language) -> &'static str {
    language.pick(
        "The server's key store isn't ready.",
        "El almacén de claves del servidor no está listo.",
    )
}

pub fn markdown_folder(language: Language) -> &'static str {
    language.pick("Markdown folder", "Carpeta Markdown")
}

pub fn signed_webhook(language: Language) -> &'static str {
    language.pick("Signed webhook", "Webhook firmado")
}

const FIXED: [Words; 26] = [
    plugin_off,
    plugin_stopped,
    plugin_failed,
    plugin_past,
    plugin_took,
    too_slow,
    unsent,
    address_refused,
    address_missing,
    webhook_locked,
    highlights_only,
    no_quote,
    token_locked,
    token_unreadable,
    no_folder,
    folder_gone,
    folder_works,
    folder_closed,
    not_chosen,
    book_hidden,
    library_unlinked,
    book_private,
    note_deleted,
    keys_closed,
    markdown_folder,
    signed_webhook,
];

pub fn answered(who: &str, status: &str, language: Language) -> String {
    language.pick(
        format!("{who} answered {status}."),
        format!("{who} ha respondido {status}."),
    )
}

pub fn redirected(who: &str, language: Language) -> String {
    language.pick(
        format!("{who} answered with a redirect, which automations don't follow."),
        format!("{who} ha respondido con una redirección, y las automatizaciones no las siguen."),
    )
}

pub fn refused(who: &str, status: &str, language: Language) -> String {
    language.pick(
        format!("{who} refused the credentials ({status})."),
        format!("{who} ha rechazado las credenciales ({status})."),
    )
}

pub fn unreached(who: &str, language: Language) -> String {
    language.pick(
        format!("{who} couldn't be reached."),
        format!("No se ha podido contactar con {}.", who.replacen("El ", "el ", 1)),
    )
}

pub fn plugin_said(message: &str, language: Language) -> String {
    language.pick(
        format!("The plugin said: {message}"),
        format!("El complemento ha dicho: {message}"),
    )
}

pub fn unsent_because(code: &str, language: Language) -> String {
    language.pick(
        format!("It couldn't be sent: {code}."),
        format!("No se ha podido enviar: {code}."),
    )
}

pub fn wrote(file: &str, language: Language) -> String {
    language.pick(format!("Wrote {file}."), format!("Se ha escrito {file}."))
}

pub fn said(kept: &str, language: Language) -> String {
    if language == Language::English {
        return kept.to_owned();
    }
    let whole = |words: &&Words| words(Language::English).trim_end_matches('.') == kept.trim_end_matches('.');
    if let Some(words) = FIXED.iter().find(whole) {
        return words(language).to_owned();
    }
    if let Some(message) = kept.strip_prefix("The plugin said: ") {
        return plugin_said(message, language);
    }
    let Some(rest) = kept.strip_suffix('.') else {
        return kept.to_owned();
    };
    if let Some(file) = rest.strip_prefix("Wrote ") {
        return wrote(file, language);
    }
    if let Some(code) = rest.strip_prefix("It couldn't be sent: ") {
        return unsent_because(code, language);
    }
    let sender = [webhook(Language::English), "Readwise"]
        .into_iter()
        .find_map(|who| Some((who, rest.strip_prefix(who)?.strip_prefix(' ')?)));
    let Some((who, did)) = sender else {
        return kept.to_owned();
    };
    let who = if who == "Readwise" { who } else { webhook(language) };
    if did == "couldn't be reached" {
        return unreached(who, language);
    }
    if did.starts_with("answered with a redirect") {
        return redirected(who, language);
    }
    if let Some(status) = did.strip_prefix("refused the credentials (") {
        return refused(who, status.trim_end_matches(')'), language);
    }
    did.strip_prefix("answered ")
        .map_or_else(|| kept.to_owned(), |status| answered(who, status, language))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: Language = Language::English;
    const ES: Language = Language::Spanish;

    #[test]
    fn a_kept_result_is_said_in_the_language_of_whoever_asks() {
        for words in FIXED {
            assert_eq!(said(words(EN), EN), words(EN));
            assert_eq!(said(words(EN), ES), words(ES));
            assert_ne!(words(EN), words(ES));
        }
        let named: [Words; 2] = [webhook, |_| "Readwise"];
        for who in named {
            for (kept, now) in [
                (answered(who(EN), "204", EN), answered(who(ES), "204", ES)),
                (refused(who(EN), "401", EN), refused(who(ES), "401", ES)),
                (redirected(who(EN), EN), redirected(who(ES), ES)),
                (unreached(who(EN), EN), unreached(who(ES), ES)),
            ] {
                assert_eq!(said(&kept, ES), now);
                assert_eq!(said(&kept, EN), kept);
            }
        }
    }

    #[test]
    fn names_and_words_from_elsewhere_stay_as_they_are() {
        for (kept, now) in [
            ("Wrote The Tide. Part 2.md.", "Se ha escrito The Tide. Part 2.md."),
            ("The plugin said: Wrote it.", "El complemento ha dicho: Wrote it."),
            ("It couldn't be sent: busy.", "No se ha podido enviar: busy."),
            ("No longer chosen", "Ya no está elegido."),
            (
                "The webhook couldn't be reached.",
                "No se ha podido contactar con el webhook.",
            ),
            ("Something older.", "Something older."),
            ("Something older", "Something older"),
        ] {
            assert_eq!(said(kept, ES), now);
        }
    }
}
