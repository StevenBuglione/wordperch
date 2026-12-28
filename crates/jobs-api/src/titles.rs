use wordperch_core::language::Language;

pub type Title = fn(Language) -> &'static str;

pub fn backup(language: Language) -> &'static str {
    language.pick("Back up the server", "Hacer una copia de seguridad del servidor")
}

pub fn nightly_backup(language: Language) -> &'static str {
    language.pick("Nightly backup", "Copia de seguridad nocturna")
}

pub fn sync(language: Language) -> &'static str {
    language.pick("Sync the library", "Sincronizar la biblioteca")
}

pub fn check_covers(language: Language) -> &'static str {
    language.pick("Check the covers", "Comprobar las portadas")
}

pub fn whole_covers(language: Language) -> &'static str {
    language.pick("Get the whole covers", "Descargar las portadas completas")
}

pub fn tidy_notes(language: Language) -> &'static str {
    language.pick("Tidy notes", "Ordenar notas")
}

pub fn one_page(language: Language) -> &'static str {
    language.pick(
        "Put a finished book on one page",
        "Resumir en una página un libro terminado",
    )
}

pub fn draw_pages(language: Language) -> &'static str {
    language.pick("Draw a book's pages", "Dibujar las páginas de un libro")
}

pub fn draw_pages_of(book: &str, language: Language) -> String {
    language.pick(
        format!("Draw the pages of “{book}”"),
        format!("Dibujar las páginas de «{book}»"),
    )
}

const FIXED: [Title; 8] = [
    backup,
    nightly_backup,
    sync,
    check_covers,
    whole_covers,
    tidy_notes,
    one_page,
    draw_pages,
];

pub fn said(kept: &str, language: Language) -> String {
    if let Some(title) = FIXED.iter().find(|title| title(Language::English) == kept) {
        return title(language).to_owned();
    }
    let book = kept
        .strip_prefix("Draw the pages of “")
        .and_then(|rest| rest.strip_suffix('”'));
    book.map_or_else(|| kept.to_owned(), |book| draw_pages_of(book, language))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_title_is_said_in_the_language_of_whoever_asks() {
        for title in FIXED {
            let kept = title(Language::English);
            assert_eq!(said(kept, Language::English), kept);
            assert_ne!(said(kept, Language::Spanish), kept);
        }
        let pages = draw_pages_of("The “Tin” Orchard", Language::English);
        assert_eq!(said(&pages, Language::English), pages);
        assert_eq!(
            said(&pages, Language::Spanish),
            "Dibujar las páginas de «The “Tin” Orchard»"
        );
        assert_eq!(said("Something older", Language::Spanish), "Something older");
    }
}
