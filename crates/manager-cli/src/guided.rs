use std::path::{Path, PathBuf};

use wordperch_manager_api::{Books, Bundle, Code, Problem, Setup, SetupFile, Trust};

use crate::args::Guided;
use crate::tell::at_home;

fn read(file: &Path) -> Result<SetupFile, Problem> {
    let refused = |why: String| {
        Problem::new(Code::BadArguments, format!("{} can't be used: {why}.", file.display()))
            .because("The file with setup's answers has a mistake. wordperch schema describes it as SetupFile.")
    };
    let text = std::fs::read(file).map_err(|error| refused(error.to_string()))?;
    serde_json::from_slice(&text).map_err(|error| refused(error.to_string()))
}

fn from_file(file: &Path, home: Option<&Path>) -> Result<SetupFile, Problem> {
    let set = read(file)?;
    if set.books.is_some() && set.books_later {
        return Err(Problem::new(
            Code::BadArguments,
            format!("{} sets both books and booksLater.", file.display()),
        ));
    }
    if set.file.is_some() && set.releases.is_some() {
        return Err(Problem::new(
            Code::BadArguments,
            format!("{} sets both file and releases.", file.display()),
        ));
    }
    if set.address.is_some() && set.tailscale.is_some() {
        return Err(Problem::new(
            Code::BadArguments,
            format!("{} sets both address and tailscale.", file.display()),
        ));
    }
    let beside = file.parent().unwrap_or(Path::new("."));
    let place = |path: PathBuf| beside.join(at_home(&path, home));
    Ok(SetupFile {
        file: set.file.map(place),
        key: set.key.map(place),
        books: set.books.map(place),
        ..set
    })
}

pub(crate) fn request(given: Guided, watched: bool) -> Result<Setup, Problem> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let kept = given
        .config
        .as_deref()
        .map(|file| from_file(file, home.as_deref()))
        .transpose()?
        .unwrap_or_default();
    Ok(merged(given, kept, home, watched))
}

fn merged(given: Guided, kept: SetupFile, home: Option<PathBuf>, watched: bool) -> Setup {
    let books = if given.books_later {
        Some(Books::Later)
    } else if let Some(folder) = given.books.or(kept.books) {
        Some(Books::Folder(folder))
    } else {
        kept.books_later.then_some(Books::Later)
    };
    let file = given.file.or_else(|| kept.file.filter(|_| given.releases.is_none()));
    let trust = if given.unsigned || kept.unsigned {
        Trust::Unsigned
    } else {
        Trust::Signed
    };
    Setup {
        releases: given.releases.or(kept.releases).filter(|_| file.is_none()),
        bundle: file.map(|file| Bundle {
            file,
            trust,
            dry_run: given.plan.dry_run,
        }),
        key: given.key.or(kept.key),
        port: given.port.or(kept.port),
        address: given
            .address
            .clone()
            .or(kept.address.filter(|_| given.tailscale.is_none())),
        tailscale: given
            .tailscale
            .map(Into::into)
            .or(kept.tailscale.filter(|_| given.address.is_none())),
        books,
        look_in: home,
        waits: !given.no_wait,
        watched,
        dry_run: given.plan.dry_run,
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;
    use wordperch_manager_api::Tailscale;

    use super::*;
    use crate::args::{Command, Line};

    fn given(words: &[&str]) -> Guided {
        let line = Line::try_parse_from(["wordperch", "setup"].iter().chain(words)).unwrap();
        let Command::Setup(given) = line.command else {
            panic!("not setup")
        };
        *given
    }

    #[test]
    fn a_file_answers_everything_and_an_option_wins_over_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("setup.json");
        let text = r#"{"file":"wordperch.tar","unsigned":true,"port":9000,"address":"https://a.example.com","books":"~/Novels"}"#;
        std::fs::write(&file, text).unwrap();
        let kept = from_file(&file, Some(Path::new("/home/ada"))).unwrap();
        let made = merged(
            given(&["--port", "9100", "--no-wait"]),
            kept.clone(),
            Some("/home/ada".into()),
            false,
        );
        let bundle = made.bundle.unwrap();
        assert_eq!(
            (bundle.file, bundle.trust),
            (folder.path().join("wordperch.tar"), Trust::Unsigned)
        );
        assert_eq!((made.port, made.waits, made.watched), (Some(9100), false, false));
        assert_eq!(made.address.as_deref(), Some("https://a.example.com"));
        assert_eq!(made.books, Some(Books::Folder("/home/ada/Novels".into())));
        let kept_too = kept.clone();
        let later = merged(given(&["--books-later"]), kept, None, true);
        assert_eq!((later.books, later.waits), (Some(Books::Later), true));
        assert_eq!((later.address.is_some(), later.tailscale), (true, None));
        let switched = merged(given(&["--tailscale", "my-devices"]), kept_too, None, true);
        assert_eq!(
            (switched.address, switched.tailscale),
            (None, Some(Tailscale::MyDevices))
        );
    }

    #[test]
    fn a_file_with_a_mistake_is_refused_by_name() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("setup.json");
        for text in [
            "",
            r#"{"password":"x"}"#,
            r#"{"port":"many"}"#,
            r#"{"books":"/b","booksLater":true}"#,
            r#"{"address":"https://a.example.com","tailscale":"family"}"#,
            r#"{"tailscale":"everyone"}"#,
            r#"{"file":"wordperch.tar","releases":"https://a.example.com"}"#,
        ] {
            std::fs::write(&file, text).unwrap();
            let problem = from_file(&file, None).unwrap_err();
            assert_eq!(problem.code, Code::BadArguments, "{text}");
            assert!(problem.message.contains("setup.json"));
        }
        assert!(from_file(&folder.path().join("nothing.json"), None).is_err());
    }
}
