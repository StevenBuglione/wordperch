use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::fd::AsRawFd as _;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use wordperch_address_api::PROGRAM_SOCKET;
use wordperch_address_api::program::{Said, Told};

const PATIENCE: Duration = Duration::from_secs(10);
const LONGEST: u64 = 64 * 1024;

pub(crate) fn about_address(folder: &Path, said: &Said) -> io::Result<Told> {
    let folder = std::fs::File::open(folder)?;
    let mut socket = UnixStream::connect(format!("/proc/self/fd/{}/{PROGRAM_SOCKET}", folder.as_raw_fd()))?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.set_write_timeout(Some(PATIENCE))?;
    let mut line = serde_json::to_vec(said)?;
    line.push(b'\n');
    socket.write_all(&line)?;
    let mut answer = Vec::new();
    BufReader::new(socket).take(LONGEST).read_until(b'\n', &mut answer)?;
    Ok(serde_json::from_slice(&answer)?)
}
