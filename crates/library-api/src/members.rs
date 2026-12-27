use serde::Serialize;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminLibrary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub location: String,
    pub first: bool,
    pub state: &'static str,
    pub books: Option<i32>,
    pub accounts: bool,
    pub reader_accounts: bool,
    pub linked_readers: i32,
}

#[derive(Debug, Serialize)]
pub struct AdminLibraries {
    pub libraries: Vec<AdminLibrary>,
}

impl AdminLibraries {
    #[must_use]
    pub fn books(&self) -> Option<i64> {
        self.libraries
            .iter()
            .filter(|library| library.state != "disabled")
            .filter_map(|library| library.books.map(i64::from))
            .reduce(|all, books| all + books)
    }
}

#[derive(Debug, Serialize)]
pub struct LibraryKind {
    pub id: String,
    pub name: String,
    pub location: &'static str,
    pub example: &'static str,
    pub credential: Option<&'static str>,
    pub accounts: bool,
}

pub fn kinds(language: Language) -> Vec<LibraryKind> {
    vec![
        LibraryKind {
            id: "kavita".into(),
            name: "Kavita".into(),
            location: language.pick("Server address", "Dirección del servidor"),
            example: "https://books.example.org",
            credential: Some(language.pick("Administrator API key", "Clave de API de administrador")),
            accounts: true,
        },
        LibraryKind {
            id: "managed".into(),
            name: "WordPerch".into(),
            location: language.pick("Folder name", "Nombre de la carpeta"),
            example: language.pick("Books", "Libros"),
            credential: None,
            accounts: false,
        },
        LibraryKind {
            id: "folder".into(),
            name: language.pick("Read-only folder", "Carpeta de solo lectura").into(),
            location: language.pick("Mounted folder name", "Nombre de la carpeta montada"),
            example: language.pick("Archive", "Archivo"),
            credential: None,
            accounts: false,
        },
    ]
}

pub trait Members<D: Db> {
    fn provider(db: &D::Conn, connection: &str) -> Result<Option<String>, D::Error>;
    fn connect(
        db: &D::Conn,
        name: &str,
        location: &str,
        provider: &str,
        installation: Option<&str>,
        now: i64,
    ) -> Result<String, D::Failure>;
    fn register(db: &D::Conn, name: &str, location: &str, provider: &str, now: i64) -> Result<String, D::Failure>;
    fn libraries(db: &D::Conn, served: bool) -> Result<AdminLibraries, D::Error>;
    fn names(db: &D::Conn) -> Result<Vec<(String, String)>, D::Error>;
    fn order(db: &D::Conn, ids: &[String], now: i64) -> Result<(), D::Failure>;
    fn change(
        db: &D::Conn,
        id: &str,
        enabled: Option<bool>,
        reader_accounts: Option<bool>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn remove(db: &D::Conn, id: &str, now: i64) -> Result<(), D::Failure>;
    fn drop_private(db: &D::Conn, id: &str) -> Result<(), D::Failure>;
    fn unlink_account(db: &D::Conn, reader: &str, key: &str, now: i64) -> Result<(), D::Failure>;
}
