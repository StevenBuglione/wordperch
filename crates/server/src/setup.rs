use std::path::Path;

use wordperch_accounts::{household, owner};
use wordperch_folders::Folders as Shelves;
use wordperch_folders_api::audio::{Audio as _, is_audio};
use wordperch_folders_api::{Folders as _, Job};
use wordperch_library::Library;
use wordperch_library_api::members::Members as _;
use wordperch_manager_api::{BooksAnswer, Code, LibraryState, Problem, SetupFacts};
use wordperch_store::{Error, Store};

use crate::commands::store;

const LONGEST_NAME: usize = 80;

fn said(answer: &impl serde::Serialize) -> Result<Option<String>, String> {
    serde_json::to_string(answer)
        .map(Some)
        .map_err(|error| error.to_string())
}

pub(crate) fn facts() -> Result<Option<String>, String> {
    let (store, _) = store()?;
    let now = wordperch_store::now();
    let facts = store
        .read(|db| {
            let progress = household::progress(db)?;
            let library = progress.steps.iter().find(|step| step.id == "library");
            Ok::<_, Error>(SetupFacts {
                owner: owner::name(db)?.is_some(),
                account: progress.readers > 0,
                library: match library.map(|step| step.state) {
                    Some("done") => LibraryState::Connected,
                    Some("skipped") => LibraryState::Later,
                    _ if progress.dismissed => LibraryState::Later,
                    _ => LibraryState::Missing,
                },
                code_until: owner::code_until(db, now)?,
            })
        })
        .map_err(|error| error.to_string())?;
    said(&facts)
}

pub(crate) fn no_books_yet() -> Result<Option<String>, String> {
    let (store, _) = store()?;
    let skip = household::Change {
        action: "skip".to_owned(),
        step: Some("library".to_owned()),
    };
    store
        .write(|tx| household::change(tx, &skip).map(drop))
        .map(|()| None)
        .map_err(|error| error.to_string())
}

pub(crate) fn add_books(folder: &Path) -> Result<Option<String>, String> {
    let (store, folders) = store()?;
    said(&match add(&store, &folders.state, folder) {
        Ok(answer) => answer,
        Err(error) => BooksAnswer::Refused(refused(folder, &error)?),
    })
}

fn add(store: &Store, state: &Path, folder: &Path) -> Result<BooksAnswer, Error> {
    let whole = folder
        .canonicalize()
        .map_err(|_| Error::Failure("folder_unavailable"))?;
    let name = shown(&whole);
    let root = state.join("library-files");
    let known = store.read(|db| Shelves::folders(db, &root))?;
    if known
        .iter()
        .any(|known| known.connection.is_some() && Path::new(&known.directory) == whole)
    {
        return Ok(BooksAnswer::Already { name });
    }
    let (id, books) = store.write(|tx| {
        let id = Library::register(
            tx,
            &name,
            &format!("folder:{}", whole.display()),
            "folder",
            wordperch_store::now(),
        )?;
        let books = Shelves::adopt(tx, &id, state, &whole)?;
        Ok::<_, Error>((id, books))
    })?;
    let job = Job {
        root: &root,
        originals: &state.join("originals"),
        connection: &id,
    };
    let audio = store
        .read(|db| Shelves::audio_folder(db, job))
        .and_then(|folder| Shelves::audio_files(&folder));
    let audiobooks = audio.is_ok_and(|files| files.iter().any(|file| is_audio(&file.path)));
    Ok(BooksAnswer::Added {
        name,
        books,
        audiobooks,
    })
}

fn shown(folder: &Path) -> String {
    let name: String = folder
        .file_name()
        .map_or_else(Default::default, |name| name.to_string_lossy())
        .chars()
        .filter(|c| !c.is_control())
        .take(LONGEST_NAME)
        .collect();
    let name = name.trim();
    if name.is_empty() { "Books" } else { name }.to_owned()
}

fn refused(folder: &Path, error: &Error) -> Result<Problem, String> {
    let why = match error {
        Error::Failure("folder_unavailable") => "isn't a folder this server can read",
        Error::Failure("folder_holds_server") => "holds WordPerch's own files, or lies inside them",
        Error::Failure("folder_too_large") => "holds too many files. Choose the folder with the books in it",
        Error::Failure("invalid_library_path") => "has a name WordPerch can't use",
        Error::Failure(_) | Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => {
            return Err(error.to_string());
        }
    };
    Ok(Problem::new(Code::BooksRefused, format!("{} {why}.", folder.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_named_after_its_folder() {
        assert_eq!(shown(Path::new("/home/ada/My novels")), "My novels");
        assert_eq!(shown(Path::new("/")), "Books");
        assert_eq!(shown(Path::new("/x/a\u{7}b")), "ab");
        assert_eq!(shown(Path::new(&format!("/{}", "é".repeat(100)))).chars().count(), 80);
    }

    #[test]
    fn every_refusal_says_what_is_wrong_with_the_folder() {
        for code in [
            "folder_unavailable",
            "folder_holds_server",
            "folder_too_large",
            "invalid_library_path",
        ] {
            let problem = refused(Path::new("/x"), &Error::Failure(code)).unwrap();
            assert_eq!(problem.code, Code::BooksRefused);
            assert!(problem.message.starts_with("/x ") && problem.message.ends_with('.'));
        }
        assert!(refused(Path::new("/x"), &Error::Failure("library_exists")).is_err());
    }
}
