use std::path::Path;

pub trait Covers: std::fmt::Debug + Send + Sync + Sized + 'static {
    fn new(assets: &Path, connection: &str) -> Self;

    fn remember(&self, book: &str, content_type: &str, bytes: &[u8]) -> std::io::Result<()>;

    fn forget(assets: &Path, book: &str) -> std::io::Result<()>;

    fn slots(&self) -> Vec<i32>;

    fn books(&self) -> Vec<(i32, String)>;

    fn cover(&self, slot: i32) -> Result<Option<(String, Vec<u8>)>, String>;
}
