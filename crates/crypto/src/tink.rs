use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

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

    #[derive(Clone, prost::Message)]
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

    #[derive(Clone, prost::Message)]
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
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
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
}

fn open_first<'a>(mut entries: impl Iterator<Item = &'a Entry>, body: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    entries.find_map(|entry| entry.open(body, aad).ok())
}
