use std::future::Future;
use std::path::{Path, PathBuf};

use wordperch_core::language::Language;
use wordperch_crypto::copies::RecoveryKey;
use wordperch_crypto::tink::Keyset;

use crate::{Failure, Last, Set, Storage};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    KeyRefused,
    Full,
    Busy,
    Unreachable,
    Changed,
    Failed,
    Locked,
    Unreadable,
    NoSpaceHere,
    NotWritten,
    Damaged,
    KeyNotAdded,
    NoCopies,
    NewerCopy,
    NoPlugin,
}

impl Problem {
    pub const ALL: [Self; 15] = [
        Self::KeyRefused,
        Self::Full,
        Self::Busy,
        Self::Unreachable,
        Self::Changed,
        Self::Failed,
        Self::Locked,
        Self::Unreadable,
        Self::NoSpaceHere,
        Self::NotWritten,
        Self::Damaged,
        Self::KeyNotAdded,
        Self::NoCopies,
        Self::NewerCopy,
        Self::NoPlugin,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::KeyRefused => "storage_key_refused",
            Self::Full => "storage_full",
            Self::Busy => "storage_busy",
            Self::Unreachable => "storage_unreachable",
            Self::Changed => "storage_changed",
            Self::Failed => "storage_failed",
            Self::Locked => "copy_key_locked",
            Self::Unreadable => "copy_unreadable",
            Self::NoSpaceHere => "restore_no_space",
            Self::NotWritten => "restore_write_failed",
            Self::Damaged => "copy_damaged",
            Self::KeyNotAdded => "restore_key_not_added",
            Self::NoCopies => "no_copies",
            Self::NewerCopy => "copy_newer",
            Self::NoPlugin => "storage_plugin_needed",
        }
    }

    pub fn advice(self, language: Language) -> &'static str {
        match self {
            Self::KeyRefused => {
                language.pick("The storage refused the key. Check the key, and that it may write, read and delete in this bucket. If it worked before, the storage may also be full.", "El almacenamiento rechazó la clave. Comprueba la clave y que pueda escribir, leer y borrar en este bucket. Si antes funcionaba, puede que el almacenamiento esté lleno.")
            }
            Self::Full => language.pick("The storage is full. Make room there, or choose a bigger plan.", "El almacenamiento está lleno. Haz espacio allí o elige un plan mayor."),
            Self::Busy => language.pick("The storage is busy.", "El almacenamiento está ocupado."),
            Self::Unreachable => language.pick("The storage didn't answer. Check its address, and that the server is online.", "El almacenamiento no respondió. Comprueba su dirección y que el servidor tenga conexión."),
            Self::Changed => {
                language.pick("The storage gave back something different from what was sent, so that copy doesn't count.", "El almacenamiento devolvió algo distinto de lo que se envió, así que esa copia no cuenta.")
            }
            Self::Failed => language.pick("The storage couldn't do this. Check its address, bucket and region.", "El almacenamiento no pudo hacerlo. Comprueba su dirección, el bucket y la región."),
            Self::Locked => {
                language.pick("The server can't open its key for the copies. Put the server's original key file back, or turn this off and set it up again.", "El servidor no puede abrir su clave para las copias. Vuelve a poner el archivo de clave original del servidor, o desactiva esto y configúralo de nuevo.")
            }
            Self::Unreadable => {
                language.pick("The backup on the server couldn't be read, so it wasn't copied. The next backup is copied instead.", "No se pudo leer la copia de seguridad del servidor, así que no se envió. Se enviará la siguiente.")
            }
            Self::NoSpaceHere => {
                language.pick("There isn't enough free space on the server. Free some space, or delete a backup you no longer need, then try again.", "No hay suficiente espacio libre en el servidor. Libera espacio o elimina una copia de seguridad que ya no necesites y vuelve a intentarlo.")
            }
            Self::NotWritten => {
                language.pick("The server couldn't write to its data folder. Check the server's disk, then try again.", "El servidor no pudo escribir en su carpeta de datos. Revisa el disco del servidor y vuelve a intentarlo.")
            }
            Self::Damaged => language.pick("This copy is damaged or incomplete, so nothing was restored. Choose another copy.", "Esta copia está dañada o incompleta, así que no se restauró nada. Elige otra copia."),
            Self::KeyNotAdded => {
                language.pick("The server couldn't add the old server's encryption key to its own key file, so nothing was restored. Let WordPerch write to that file, then try again.", "El servidor no pudo añadir la clave de cifrado del servidor anterior a su propio archivo de clave, así que no se restauró nada. Deja que WordPerch escriba en ese archivo y vuelve a intentarlo.")
            }
            Self::NoCopies => {
                language.pick("This recovery key opens no copies in this bucket. Check the bucket, and that the recovery key belongs to these copies.", "Esta clave de recuperación no abre ninguna copia de este bucket. Comprueba el bucket y que la clave de recuperación sea la de estas copias.")
            }
            Self::NewerCopy => {
                language.pick("This copy was made by a newer WordPerch than this server runs. Update the server, then try again.", "Esta copia se hizo con un WordPerch más nuevo que el de este servidor. Actualiza el servidor y vuelve a intentarlo.")
            }
            Self::NoPlugin => language.pick("The plugin for this storage isn't running. Open Plugins to see what it needs.", "El complemento de este almacenamiento no está en marcha. Abre Complementos para ver qué necesita."),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|problem| problem.name() == name)
    }

    pub const fn needs_the_owner(self) -> bool {
        matches!(self, Self::KeyRefused | Self::Full | Self::Locked | Self::NoPlugin)
    }
}

impl From<&Failure> for Problem {
    fn from(failure: &Failure) -> Self {
        match failure {
            Failure::KeyRefused => Self::KeyRefused,
            Failure::NoSpace => Self::Full,
            Failure::NotFound => Self::Changed,
            Failure::Busy(_) => Self::Busy,
            Failure::Unreachable => Self::Unreachable,
            Failure::Failed(_) => Self::Failed,
        }
    }
}

pub trait Watch: Sync {
    fn moved(&self, done: u64, total: u64);
}

#[derive(Clone, Copy)]
pub struct Job<'a> {
    pub set: &'a Set,
    pub backup: &'a Path,
    pub name: &'a str,
    pub made_at: i64,
    pub number: i64,
    pub last: Option<&'a Last>,
    pub keyset: &'a Keyset,
    pub watch: &'a dyn Watch,
}

impl std::fmt::Debug for Job<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job")
            .field("name", &self.name)
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub last: Last,
    pub earlier_gone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub copy: String,
    pub number: i64,
    pub made_at: i64,
    pub bytes: u64,
    pub books: usize,
    pub complete: bool,
}

#[derive(Debug)]
pub struct Fetched {
    pub folder: PathBuf,
    pub made_at: i64,
    pub keyset: Keyset,
}

pub trait Copier {
    fn clear(folder: &Path);
    fn check(storage: &dyn Storage) -> impl Future<Output = Result<(), Problem>> + Send;
    fn send(storage: &dyn Storage, job: Job<'_>) -> impl Future<Output = Result<Sent, Problem>> + Send;
    fn tidy(
        storage: &dyn Storage,
        set: &Set,
        former: &[Set],
        done: &Sent,
    ) -> impl Future<Output = Result<Vec<String>, Problem>> + Send;
    fn find(storage: &dyn Storage, key: &RecoveryKey) -> impl Future<Output = Result<Vec<Found>, Problem>> + Send;
    fn fetch(
        storage: &dyn Storage,
        key: &RecoveryKey,
        copy: &str,
        folder: &Path,
        watch: &dyn Watch,
    ) -> impl Future<Output = Result<Fetched, Problem>> + Send;
}
