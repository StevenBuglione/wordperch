use std::fs;
use std::path::{Path, PathBuf};

use wordperch_manager_api::BooksFound;

const MOST_ENTRIES: usize = 60_000;
const DEEPEST: usize = 8;
const SHOWN: usize = 5;
const DOCUMENTS: &str = "XDG_DOCUMENTS_DIR=";

struct Look {
    left: usize,
}

#[derive(Default)]
struct Held {
    books: usize,
    papers: usize,
}

fn folders(of: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(of).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

fn documents(home: &Path) -> PathBuf {
    let set = fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let named = set.lines().find_map(|line| {
        let value = line.trim().strip_prefix(DOCUMENTS)?.trim_matches('"');
        value.strip_prefix("$HOME/").map(|name| home.join(name))
    });
    named.unwrap_or_else(|| home.join("Documents"))
}

impl Held {
    fn count(&mut self, name: &str) {
        match name.rsplit_once('.').map(|(_, ending)| ending) {
            Some("epub" | "fb2" | "cbz" | "cbr" | "cb7") => self.books += 1,
            Some("pdf") => self.papers += 1,
            _ => {}
        }
    }
}

impl Look {
    fn count(&mut self, folder: &Path, depth: usize, held: &mut Held) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if self.left == 0 {
                return;
            }
            self.left -= 1;
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let Ok(kind) = entry.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            if kind.is_dir() && depth < DEEPEST {
                self.count(&entry.path(), depth + 1, held);
            } else if kind.is_file() {
                held.count(&name);
            }
        }
    }
}

pub(crate) fn with_books(home: &Path, ours: &Path) -> Vec<BooksFound> {
    let documents = documents(home);
    let mut look = Look { left: MOST_ENTRIES };
    let mut found: Vec<BooksFound> = folders(home)
        .into_iter()
        .filter(|folder| *folder != documents)
        .chain(folders(&documents))
        .filter(|folder| !folder.starts_with(ours) && !ours.starts_with(folder))
        .filter_map(|folder| {
            let mut held = Held::default();
            look.count(&folder, 1, &mut held);
            (held.books > 0).then(|| BooksFound {
                folder: folder.display().to_string(),
                books: held.books + held.papers,
            })
        })
        .collect();
    found.sort_by_key(|found| std::cmp::Reverse(found.books));
    found.truncate(SHOWN);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(files: &[&str]) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        for file in files {
            let path = home.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }
        home
    }

    fn found(home: &Path) -> Vec<(String, usize)> {
        let cut = |folder: String| folder.replace(&format!("{}/", home.display()), "");
        with_books(home, &home.join("wordperch"))
            .into_iter()
            .map(|found| (cut(found.folder), found.books))
            .collect()
    }

    #[test]
    fn folders_with_books_are_found_fullest_first_whatever_they_are_called() {
        let home = home(&[
            "Libros/Ada/One.epub",
            "Libros/Bo/two.EPUB",
            "Libros/Bo/paper.pdf",
            "Downloads/one.cbz",
            "Pictures/a.jpg",
            "Taxes/2025.pdf",
            ".cache/hidden.epub",
            "wordperch/data/kept.epub",
            "loose.epub",
        ]);
        let expected = [("Libros".to_owned(), 3), ("Downloads".to_owned(), 1)];
        assert_eq!(found(home.path()), expected);
    }

    #[test]
    fn the_documents_folder_is_looked_into_under_its_own_name() {
        let home = home(&["Documentos/Novelas/a.epub", "Documentos/Taxes/b.pdf"]);
        fs::create_dir_all(home.path().join(".config")).unwrap();
        let named = "# made by xdg\nXDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\n";
        fs::write(home.path().join(".config/user-dirs.dirs"), named).unwrap();
        assert_eq!(found(home.path()), [("Documentos/Novelas".to_owned(), 1)]);
    }

    #[test]
    fn links_are_never_followed() {
        let home = home(&["Books/a.epub"]);
        std::os::unix::fs::symlink("/", home.path().join("Books/all")).unwrap();
        std::os::unix::fs::symlink(home.path().join("Books"), home.path().join("Same")).unwrap();
        assert_eq!(found(home.path()), [("Books".to_owned(), 1)]);
        assert_eq!(with_books(&home.path().join("nobody"), Path::new("/x")).len(), 0);
    }
}
