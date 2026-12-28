use wordperch_core::language::Language;

pub struct Kind {
    pub id: &'static str,
    pub lanes: usize,
    pub pausable: bool,
    reasons: &'static [(&'static str, Advice)],
}

type Advice = fn(Language) -> &'static str;

impl std::fmt::Debug for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Kind").field("id", &self.id).finish_non_exhaustive()
    }
}

impl Kind {
    pub fn advice(&self, reason: &str, language: Language) -> &'static str {
        self.reasons
            .iter()
            .find(|(r, _)| *r == reason)
            .map_or_else(|| advice(reason, language), |(_, advice)| advice(language))
    }
}

pub fn advice(reason: &str, language: Language) -> &'static str {
    match reason {
        "interrupted_repeatedly" => {
            language.pick("The server stopped during this job 5 times. Check the server's log and free disk space, then try again.", "El servidor se detuvo 5 veces durante esta tarea. Mira el registro del servidor y el espacio libre en disco e inténtalo de nuevo.")
        }
        "unexpected_error" => {
            language.pick("Something unexpected stopped it. The server's log has the details; try again, and report it if it fails again.", "Algo inesperado la detuvo. El registro del servidor tiene los detalles; inténtalo de nuevo y avisa si vuelve a fallar.")
        }
        _ => language.pick("Try again. If it fails again, the server's log has the details.", "Inténtalo de nuevo. Si falla de nuevo, el registro del servidor tiene los detalles."),
    }
}

pub const CATALOG_SYNC: Kind = Kind {
    id: "catalog_sync",
    lanes: 8,
    pausable: true,
    reasons: &[
        ("reader_signed_out", |language| {
            language.pick("This reader isn't signed in any more, so the server can't reach Kavita for them. Their next sync starts by itself when they open WordPerch again.", "Este lector ya no tiene la sesión iniciada, así que el servidor no puede acceder a Kavita en su nombre. Su próxima sincronización empieza sola cuando vuelva a abrir WordPerch.")
        }),
        ("upstream_key_rejected", |language| {
            language.pick("Kavita refused this reader's key. They connect Kavita again in Settings, and their next sync starts by itself.", "Kavita rechazó la clave de este lector. Debe volver a conectar Kavita en Ajustes, y su próxima sincronización empezará sola.")
        }),
        ("library_changed", |language| {
            language.pick("The library this sync was for has been replaced or removed. Nothing to do: the current library syncs when its readers open it.", "La biblioteca de esta sincronización se reemplazó o se quitó. No hay nada que hacer: la biblioteca actual se sincroniza cuando sus lectores la abren.")
        }),
        ("library_plugin_off", |language| {
            language.pick("This library's plugin isn't running. Open Plugins to turn it on or install it, then try again.", "El complemento de esta biblioteca no está en marcha. Abre Complementos para activarlo o instalarlo e inténtalo de nuevo.")
        }),
        ("library_unreachable", |language| {
            language.pick("The library didn't answer. Check that Kavita is running and that the server can reach it, then try again.", "La biblioteca no respondió. Comprueba que Kavita esté en marcha y que el servidor pueda acceder a él e inténtalo de nuevo.")
        }),
    ],
};

pub const PDF_PAGES: Kind = Kind {
    id: "pdf_pages",
    lanes: 1,
    pausable: true,
    reasons: &[("original_missing", |language| {
        language.pick("The book's file is no longer on the server. Its pages are drawn again the next time a reader opens it.", "El archivo del libro ya no está en el servidor. Sus páginas se vuelven a dibujar la próxima vez que alguien lo abra.")
    })],
};

pub const COVER_CHECK: Kind = Kind {
    id: "cover_check",
    lanes: 1,
    pausable: true,
    reasons: &[
        ("reader_signed_out", |language| {
            language.pick("The reader whose library this was isn't signed in any more. The covers left over are checked after the next library sync.", "El lector de esta biblioteca ya no tiene la sesión iniciada. Las portadas que faltan se comprueban después de la próxima sincronización.")
        }),
        ("library_unreachable", |language| {
            language.pick("The library didn't answer. The covers left over are checked after the next library sync. Until then they are shown as they are.", "La biblioteca no respondió. Las portadas que faltan se comprueban después de la próxima sincronización. Hasta entonces se muestran como están.")
        }),
    ],
};

pub const WHOLE_COVERS: Kind = Kind {
    id: "whole_covers",
    lanes: 1,
    pausable: true,
    reasons: &[
        ("reader_signed_out", |language| {
            language.pick("The reader whose library this was isn't signed in any more. The covers left over are fetched after the next library sync.", "El lector de esta biblioteca ya no tiene la sesión iniciada. Las portadas que faltan se descargan después de la próxima sincronización.")
        }),
        ("library_unreachable", |language| {
            language.pick("The library didn't answer. The covers left over are fetched after the next library sync. Until then they are shown as the library sends them.", "La biblioteca no respondió. Las portadas que faltan se descargan después de la próxima sincronización. Hasta entonces se muestran como las envía la biblioteca.")
        }),
    ],
};

pub const BACKUP: Kind = Kind {
    id: "backup",
    lanes: 1,
    pausable: false,
    reasons: &[
        ("backup_no_space", |language| {
            language.pick("There isn't enough free space for another backup. Free some space on the server, or delete a backup you no longer need, then try again.", "No hay espacio suficiente para otra copia de seguridad. Libera espacio en el servidor o elimina una copia que ya no necesites e inténtalo de nuevo.")
        }),
        ("backup_write_failed", |language| {
            language.pick("The server couldn't write the backup. Check that the backup folder has free space and the server may write to it, then try again.", "El servidor no pudo escribir la copia de seguridad. Comprueba que la carpeta de copias tenga espacio libre y que el servidor pueda escribir en ella e inténtalo de nuevo.")
        }),
        ("backup_check_failed", |language| {
            language.pick("The backup didn't match what it copied, so it was thrown away. A book's original may be missing or changing; try again, and check the server's log if it fails again.", "La copia de seguridad no coincidía con lo que copió, así que se descartó. Puede que falte el original de un libro o que esté cambiando; inténtalo de nuevo y, si vuelve a fallar, mira el registro del servidor.")
        }),
    ],
};

pub const NOTEBOOK_TIDY: Kind = Kind {
    id: "notebook_tidy",
    lanes: 1,
    pausable: false,
    reasons: &[],
};

pub const NOTEBOOK_WHOLE: Kind = Kind {
    id: "notebook_whole",
    lanes: 1,
    pausable: false,
    reasons: &[],
};

pub const KINDS: [&Kind; 7] = [
    &CATALOG_SYNC,
    &PDF_PAGES,
    &COVER_CHECK,
    &WHOLE_COVERS,
    &BACKUP,
    &NOTEBOOK_TIDY,
    &NOTEBOOK_WHOLE,
];

#[derive(Debug, Clone, Copy)]
pub struct Registered {
    pub library: bool,
    pub catalog_syncs: bool,
}

impl Registered {
    pub fn kind(self, id: &str) -> Option<&'static Kind> {
        match id {
            "backup" => Some(&BACKUP),
            "notebook_tidy" => Some(&NOTEBOOK_TIDY),
            "notebook_whole" => Some(&NOTEBOOK_WHOLE),
            "pdf_pages" if self.library => Some(&PDF_PAGES),
            "cover_check" if self.library => Some(&COVER_CHECK),
            "whole_covers" if self.library => Some(&WHOLE_COVERS),
            "catalog_sync" if self.library && self.catalog_syncs => Some(&CATALOG_SYNC),
            _ => None,
        }
    }

    pub fn pausable(self, id: &str) -> bool {
        self.kind(id).is_some_and(|k| k.pausable)
    }

    pub fn advice(self, id: &str, reason: &str, language: Language) -> &'static str {
        self.kind(id)
            .map_or_else(|| advice(reason, language), |k| k.advice(reason, language))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_jobs_explain_each_known_failure_in_both_languages() {
        let jobs = Registered {
            library: true,
            catalog_syncs: true,
        };
        for kind in KINDS {
            for &(reason, _) in kind.reasons {
                let explain = |language| jobs.advice(kind.id, reason, language);
                let english = explain(Language::English);
                let spanish = explain(Language::Spanish);
                assert_ne!(english, spanish, "{} {reason}", kind.id);
                for language in [Language::English, Language::Spanish] {
                    assert_ne!(explain(language), advice(reason, language), "{} {reason}", kind.id);
                }
            }
        }
    }

    #[test]
    fn an_unregistered_job_only_offers_general_recovery_steps() {
        let jobs = Registered {
            library: false,
            catalog_syncs: false,
        };
        for language in [Language::English, Language::Spanish] {
            let explain = |reason| jobs.advice("catalog_sync", reason, language);
            let generic = explain("unknown");
            assert_eq!(explain("reader_signed_out"), generic);
            assert_ne!(explain("unexpected_error"), generic);
            assert!(explain("interrupted_repeatedly").contains('5'));
        }
    }
}
