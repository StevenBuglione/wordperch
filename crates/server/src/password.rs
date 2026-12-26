use std::io::{self, BufRead as _, IsTerminal as _, Write as _};

use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use wordperch_accounts::local::{replace_password, resettable};
use zeroize::Zeroizing;

const LONGEST: usize = 1024;

pub(crate) fn command(username: Option<&str>) -> Result<Option<String>, String> {
    let (store, _) = crate::commands::store()?;
    let account = store
        .read(|db| resettable(db, username))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| missing(username))?;
    let password = chosen(&account)?;
    let code =
        replace_password(&store, &account, &password, wordperch_store::now()).map_err(|e| refused(&e.to_string()))?;
    Ok(Some(format!(
        "\n{account} has a new password. Every device stays signed in.\n\nNew recovery code:\n  {code}\n\nSave both now. \
         The old recovery code no longer works."
    )))
}

fn missing(username: Option<&str>) -> String {
    match username {
        Some(name) => format!("No WordPerch account is called {name}."),
        None => format!(
            "No single account to change. Run `{}`.",
            crate::commands::here("admin password <username>")
        ),
    }
}

fn refused(problem: &str) -> String {
    if problem.contains("invalid_account_password") {
        "Choose a different password of at least 15 characters. Nothing changed.".to_owned()
    } else {
        problem.to_owned()
    }
}

fn chosen(account: &str) -> Result<Zeroizing<String>, String> {
    if !io::stdin().is_terminal() {
        return line();
    }
    let first = hidden(&format!("New password for {account} (at least 15 characters): "))?;
    let second = hidden("The same password again: ")?;
    if first == second {
        Ok(first)
    } else {
        Err("The two passwords are different. Nothing changed.".to_owned())
    }
}

fn hidden(ask: &str) -> Result<Zeroizing<String>, String> {
    let mut screen = io::stderr();
    write!(screen, "{ask}")
        .and_then(|()| screen.flush())
        .map_err(|e| e.to_string())?;
    let quiet = Quiet::new().map_err(|e| e.to_string())?;
    let typed = line();
    drop(quiet);
    writeln!(screen).map_err(|e| e.to_string())?;
    typed
}

fn line() -> Result<Zeroizing<String>, String> {
    let mut typed = Zeroizing::new(String::with_capacity(LONGEST + 2));
    io::stdin().lock().read_line(&mut typed).map_err(|e| e.to_string())?;
    Ok(Zeroizing::new(typed.trim_end_matches(['\r', '\n']).to_owned()))
}

struct Quiet(Termios);

impl Quiet {
    fn new() -> io::Result<Self> {
        let before = tcgetattr(io::stdin())?;
        let mut without_echo = before.clone();
        without_echo.local_modes.remove(LocalModes::ECHO);
        tcsetattr(io::stdin(), OptionalActions::Flush, &without_echo)?;
        Ok(Self(before))
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        tcsetattr(io::stdin(), OptionalActions::Flush, &self.0).unwrap_or(());
    }
}
