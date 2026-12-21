use std::path::Path;
use std::process::Command;
use std::{env, io};

#[derive(Clone, Debug, Default)]
pub struct Ran {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait Cargo {
    fn run(&self, folder: &Path, args: &[&str]) -> io::Result<Ran>;
}

#[derive(Clone, Copy, Debug)]
pub struct Installed {
    pub offline: bool,
}

impl Cargo for Installed {
    fn run(&self, folder: &Path, args: &[&str]) -> io::Result<Ran> {
        let program = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(program)
            .args(args)
            .args(self.offline.then_some("--offline"))
            .current_dir(folder)
            .env("CARGO_TERM_COLOR", "never")
            .env_remove("RUST_BACKTRACE")
            .output()?;
        Ok(Ran {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}
