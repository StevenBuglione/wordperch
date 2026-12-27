use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use wordperch_artifacts::download::{Downloader, Fault};

const THIS_COMPUTER: &str = "http://127.0.0.1:";

fn said(fault: &Fault) -> String {
    match fault {
        Fault::Address => "only https addresses are used".to_owned(),
        Fault::NoAnswer => "the server didn't answer, or stopped partway".to_owned(),
        Fault::Answered(code) => format!("the server answered {code}"),
        Fault::TooLarge => "it is larger than it may be".to_owned(),
        Fault::Mismatch => "it isn't the file the signed list names".to_owned(),
        Fault::Disk(why) => format!("it couldn't be saved: {why}"),
    }
}

fn run<T>(url: &str, work: impl AsyncFnOnce(Downloader) -> Result<T, Fault>) -> Result<T, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let mut downloader = Downloader::nameless().map_err(|fault| said(&fault))?;
    if url.starts_with(THIS_COMPUTER) {
        downloader = downloader.allowing_loopback_http();
    }
    let done = runtime.block_on(work(downloader)).map_err(|fault| said(&fault));
    runtime.shutdown_background();
    done
}

pub fn read(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    run(url, async |downloader| downloader.read(url, limit).await)
}

pub fn download(url: &str, sha256: &str, limit: u64, to: &Path) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(to)
        .map_err(|error| error.to_string())?;
    run(url, async |downloader| {
        downloader.fetch(url, sha256, limit, &mut file, &|_, _| ()).await
    })?;
    file.sync_all().map_err(|error| error.to_string())
}
