use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use prost::Message;
use zeroize::Zeroizing;

use crate::Error;
use crate::gcm::{Gcm, NONCE, TAG};

pub const AES_GCM_TYPE_URL: &str = "type.googleapis.com/google.crypto.tink.AesGcmKey";

pub const MAX_KEY_FILE: u64 = 4096;

mod proto {
    use std::fmt;

    use zeroize::Zeroize;

    pub(super) const ENABLED: i32 = 1;
    pub(super) const UNKNOWN_STATUS: i32 = 0;
    pub(super) const UNKNOWN_PREFIX: i32 = 0;
    pub(super) const TINK: i32 = 1;
    pub(super) const LEGACY: i32 = 2;
    pub(super) const RAW: i32 = 3;
    pub(super) const CRUNCHY: i32 = 4;
    pub(super) const SYMMETRIC: i32 = 1;

    #[derive(Clone, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct Keyset {
        #[prost(uint32, tag = "1")]
        pub(super) primary_key_id: u32,
        #[prost(message, repeated, tag = "2")]
        pub(super) key: Vec<Key>,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct Key {
        #[prost(message, optional, tag = "1")]
        pub(super) data: Option<KeyData>,
        #[prost(int32, tag = "2")]
        pub(super) status: i32,
        #[prost(uint32, tag = "3")]
        pub(super) id: u32,
        #[prost(int32, tag = "4")]
        pub(super) output_prefix_type: i32,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct KeyData {
        #[prost(string, tag = "1")]
        pub(super) type_url: String,
        #[prost(bytes = "vec", tag = "2")]
        pub(super) value: Vec<u8>,
        #[prost(int32, tag = "3")]
        pub(super) key_material_type: i32,
    }

    #[derive(Clone, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct AesGcmKey {
        #[prost(uint32, tag = "1")]
        pub(super) version: u32,
        #[prost(bytes = "vec", tag = "3")]
        pub(super) key_value: Vec<u8>,
    }

    impl Drop for KeyData {
        fn drop(&mut self) {
            self.value.zeroize();
        }
    }

    impl Drop for AesGcmKey {
        fn drop(&mut self) {
            self.key_value.zeroize();
        }
    }

    macro_rules! redacted {
        ($($name:ident),*) => {$(
            impl fmt::Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(concat!(stringify!($name), "(redacted)"))
                }
            }
        )*};
    }
    redacted!(Keyset, Key, KeyData, AesGcmKey);
}

#[derive(Clone)]
pub struct Keyset {
    proto: proto::Keyset,
}

impl fmt::Debug for Keyset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyset")
            .field("primary_key_id", &self.proto.primary_key_id)
            .field("key_ids", &self.proto.key.iter().map(|k| k.id).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Keyset {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let proto = proto::Keyset::decode(bytes).map_err(|_| Error::Keyset("not a Tink binary keyset"))?;
        let keyset = Self { proto };
        keyset.aead()?;
        Ok(keyset)
    }

    pub fn generate() -> Result<Self, Error> {
        let mut key_value = vec![0; 32];
        crate::random(&mut key_value)?;
        let key = proto::AesGcmKey { version: 0, key_value };
        let mut id = [0; 4];
        let key_id = loop {
            crate::random(&mut id)?;
            let candidate = u32::from_be_bytes(id) & 0x7fff_ffff;
            if candidate != 0 {
                break candidate;
            }
        };
        let proto = proto::Keyset {
            primary_key_id: key_id,
            key: vec![proto::Key {
                data: Some(proto::KeyData {
                    type_url: AES_GCM_TYPE_URL.to_owned(),
                    value: key.encode_to_vec(),
                    key_material_type: proto::SYMMETRIC,
                }),
                status: proto::ENABLED,
                id: key_id,
                output_prefix_type: proto::TINK,
            }],
        };
        Ok(Self { proto })
    }

    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.proto.encode_to_vec())
    }

    pub fn primary_key_id(&self) -> u32 {
        self.proto.primary_key_id
    }

    pub fn also_opening(&self, other: &Self) -> Result<Self, Error> {
        let mut proto = self.proto.clone();
        for key in &other.proto.key {
            let known = proto.key.iter().find(|own| own.id == key.id);
            match known {
                Some(own) if own == key => {}
                Some(_) => return Err(Error::Keyset("two different keys share a number")),
                None => proto.key.push(key.clone()),
            }
        }
        let keyset = Self { proto };
        keyset.aead()?;
        if u64::try_from(keyset.to_bytes().len()).map_or(true, |length| length > MAX_KEY_FILE) {
            return Err(Error::Keyset("the keyset has too many keys"));
        }
        Ok(keyset)
    }

    pub fn replace(&self, path: &Path) -> Result<(), Error> {
        let folder = folder_of(path);
        let draft = Draft::beside(path)?;
        self.write_new(&draft.0)?;
        Self::read(&draft.0)?;
        fs::rename(&draft.0, path)?;
        fs::File::open(folder)?.sync_all()?;
        Ok(())
    }

    pub fn read(path: &Path) -> Result<Self, Error> {
        let metadata = fs::symlink_metadata(path).map_err(|_| Error::KeyFile)?;
        if !metadata.file_type().is_file()
            || metadata.mode() & 0o777 != 0o600
            || !(1..=MAX_KEY_FILE).contains(&metadata.len())
        {
            return Err(Error::KeyFile);
        }
        let mut bytes = Zeroizing::new(Vec::new());
        fs::File::open(path)?.take(MAX_KEY_FILE + 1).read_to_end(&mut bytes)?;
        if bytes.is_empty() || u64::try_from(bytes.len()).map_or(true, |length| length > MAX_KEY_FILE) {
            return Err(Error::KeyFile);
        }
        Self::parse(&bytes)
    }

    pub fn write_new(&self, path: &Path) -> Result<(), Error> {
        let mut file = private_file(path)?;
        file.write_all(&self.to_bytes())?;
        file.sync_all()?;
        Ok(())
    }

    pub fn aead(&self) -> Result<Aead, Error> {
        let mut entries = Vec::new();
        let mut primary = None;
        for key in &self.proto.key {
            if key.data.is_none()
                || key.status == proto::UNKNOWN_STATUS
                || key.output_prefix_type == proto::UNKNOWN_PREFIX
            {
                return Err(Error::Keyset("a key has no data, status or output prefix"));
            }
            if key.status != proto::ENABLED {
                continue;
            }
            if key.id == self.proto.primary_key_id && primary.replace(entries.len()).is_some() {
                return Err(Error::Keyset("the keyset has several primary keys"));
            }
            entries.push(Entry::new(key)?);
        }
        if entries.is_empty() {
            return Err(Error::Keyset("the keyset has no enabled key"));
        }
        let primary = primary.ok_or(Error::Keyset("the keyset has no enabled primary key"))?;
        Ok(Aead {
            primary,
            primary_id: self.proto.primary_key_id,
            entries,
        })
    }
}

pub fn read_key(path: &Path) -> Result<Aead, Error> {
    Keyset::read(path)?.aead()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstKey {
    Made,
    AlreadyThere,
}

pub fn make_first_key(path: &Path) -> Result<FirstKey, Error> {
    place_first_key(path, |draft, path| fs::hard_link(draft, path))
}

fn place_first_key(path: &Path, link: impl Fn(&Path, &Path) -> io::Result<()>) -> Result<FirstKey, Error> {
    match fs::symlink_metadata(path) {
        Ok(_) => return Ok(FirstKey::AlreadyThere),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let folder = folder_of(path);
    let keyset = Keyset::generate()?;
    let draft = Draft::beside(path)?;
    keyset.write_new(&draft.0)?;
    Keyset::read(&draft.0)?;
    let placed = match link(&draft.0, path) {
        Ok(()) => FirstKey::Made,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => FirstKey::AlreadyThere,
        Err(_) => write_in_place(&keyset, path)?,
    };
    drop(fs::File::open(folder).and_then(|folder| folder.sync_all()));
    Ok(placed)
}

fn write_in_place(keyset: &Keyset, path: &Path) -> Result<FirstKey, Error> {
    let mut file = match private_file(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(FirstKey::AlreadyThere),
        Err(error) => return Err(error.into()),
    };
    if let Err(error) = file.write_all(&keyset.to_bytes()).and_then(|()| file.sync_all()) {
        drop(fs::remove_file(path));
        return Err(error.into());
    }
    Ok(FirstKey::Made)
}

fn private_file(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

struct Draft(PathBuf);

impl Draft {
    fn beside(path: &Path) -> Result<Self, Error> {
        let mut suffix = [0; 8];
        crate::random(&mut suffix)?;
        let name = format!(".wordperch-key-{}", crate::tokens::to_hex(&suffix));
        Ok(Self(folder_of(path).join(name)))
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        drop(fs::remove_file(&self.0));
    }
}

pub fn initialize_key(path: &Path) -> Result<(), Error> {
    Keyset::generate()?.write_new(path)
}

struct Entry {
    id: u32,
    prefix: Option<[u8; 5]>,
    cipher: Gcm,
}

impl Entry {
    fn new(key: &proto::Key) -> Result<Self, Error> {
        let data = key.data.as_ref().ok_or(Error::Keyset("a key has no data"))?;
        if data.type_url != AES_GCM_TYPE_URL {
            return Err(Error::Keyset("an enabled key is not an AES-GCM key"));
        }
        let gcm = proto::AesGcmKey::decode(data.value.as_slice())
            .map_err(|_| Error::Keyset("an AES-GCM key is malformed"))?;
        if gcm.version != 0 {
            return Err(Error::Keyset("an AES-GCM key has an unknown version"));
        }
        let cipher = Gcm::new(&gcm.key_value).ok_or(Error::Keyset("an AES-GCM key is not 16, 24 or 32 bytes"))?;
        let [a, b, c, d] = key.id.to_be_bytes();
        let prefix = match key.output_prefix_type {
            proto::TINK => Some([1, a, b, c, d]),
            proto::CRUNCHY | proto::LEGACY => Some([0, a, b, c, d]),
            proto::RAW => None,
            _ => return Err(Error::Keyset("a key has an unknown output prefix")),
        };
        Ok(Self {
            id: key.id,
            prefix,
            cipher,
        })
    }

    fn open(&self, body: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        if body.len() < NONCE + TAG {
            return Err(Error::Decrypt);
        }
        let (nonce, sealed) = body.split_at(NONCE);
        self.cipher.open(nonce, sealed, aad)
    }
}

pub struct Aead {
    primary: usize,
    primary_id: u32,
    entries: Vec<Entry>,
}

impl fmt::Debug for Aead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Aead")
            .field("primary_key_id", &self.primary_id)
            .field("key_ids", &self.entries.iter().map(|e| e.id).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Aead {
    pub fn from_keyset_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Keyset::parse(bytes)?.aead()
    }

    pub fn encrypt(&self, plain: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        let entry = self.entries.get(self.primary).ok_or(Error::Encrypt)?;
        let mut nonce = [0; NONCE];
        crate::random(&mut nonce)?;
        let sealed = entry.cipher.seal(&nonce, plain, aad)?;
        let prefix: &[u8] = entry.prefix.as_ref().map_or(&[], |p| p.as_slice());
        let mut out = Vec::with_capacity(prefix.len() + NONCE + sealed.len());
        out.extend_from_slice(prefix);
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    pub fn decrypt(&self, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        if ciphertext.len() > 5 {
            let (prefix, body) = ciphertext.split_at(5);
            let prefixed = self.entries.iter().filter(|e| e.prefix.is_some_and(|p| p == prefix));
            if let Some(plain) = open_first(prefixed, body, aad) {
                return Ok(plain);
            }
        }
        let raw = self.entries.iter().filter(|e| e.prefix.is_none());
        open_first(raw, ciphertext, aad).ok_or(Error::Decrypt)
    }

    pub fn primary_key_id(&self) -> u32 {
        self.primary_id
    }

    pub fn may_open(&self, ciphertext: &[u8]) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.prefix.is_none_or(|prefix| ciphertext.starts_with(&prefix)))
    }
}

fn open_first<'a>(mut entries: impl Iterator<Item = &'a Entry>, body: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    entries.find_map(|entry| entry.open(body, aad).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsupported(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn names(folder: &Path) -> Vec<std::ffi::OsString> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect()
    }

    #[test]
    fn a_first_key_is_made_even_where_files_cannot_be_linked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        assert_eq!(place_first_key(&path, unsupported).unwrap(), FirstKey::Made);
        let made = fs::read(&path).unwrap();
        read_key(&path).unwrap();
        assert_eq!(names(dir.path()), ["key"]);
        assert_eq!(place_first_key(&path, unsupported).unwrap(), FirstKey::AlreadyThere);
        assert_eq!(fs::read(&path).unwrap(), made);
    }

    #[test]
    fn a_restored_servers_key_opens_things_but_seals_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        let (own, older) = (Keyset::generate().unwrap(), Keyset::generate().unwrap());
        own.write_new(&path).unwrap();
        let sealed = older.aead().unwrap().encrypt(b"secret", b"place").unwrap();
        let both = own.also_opening(&older).unwrap();
        both.replace(&path).unwrap();
        assert_eq!(names(dir.path()), ["key"]);
        let aead = read_key(&path).unwrap();
        assert_eq!(aead.primary_key_id(), own.primary_key_id());
        assert_eq!(aead.decrypt(&sealed, b"place").unwrap(), b"secret");
        let fresh = aead.encrypt(b"new", b"place").unwrap();
        assert_eq!(own.aead().unwrap().decrypt(&fresh, b"place").unwrap(), b"new");
        assert_eq!(both.also_opening(&older).unwrap().to_bytes(), both.to_bytes());
        let mut impostor = Keyset::generate().unwrap();
        impostor.proto.primary_key_id = own.primary_key_id();
        impostor.proto.key[0].id = own.primary_key_id();
        assert!(own.also_opening(&impostor).is_err());
    }

    #[test]
    fn a_key_that_appears_meanwhile_wins() {
        type Link = fn(&Path, &Path) -> io::Result<()>;
        let links: [Link; 2] = [|draft, path| fs::hard_link(draft, path), unsupported];
        for link in links {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("key");
            let placed = place_first_key(&path, |draft, path| {
                fs::write(path, b"another server's key").unwrap();
                link(draft, path)
            });
            assert_eq!(placed.unwrap(), FirstKey::AlreadyThere);
            assert_eq!(fs::read(&path).unwrap(), b"another server's key");
            assert_eq!(names(dir.path()), ["key"]);
        }
    }
}
