//! The installation key: a cleartext Tink keyset of AES-GCM keys, and the Tink AEAD it makes.
//!
//! The Kotlin server wrote the key with `initializeKey` ([`Library.kt`]), and [`initialize_key`] writes it alike:
//! `TinkProtoKeysetFormat.serializeKeyset` of `KeysetHandle.generateNew(PredefinedAeadParameters.AES256_GCM)`, so the
//! file is Tink's binary `Keyset` proto, unencrypted, with one AES-256-GCM key whose output prefix is `TINK`.
//! `readKey` parses it with `TinkProtoKeysetFormat.parseKeyset` and uses `getPrimitive(Aead)`.
//!
//! [`Library.kt`]: https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/Library.kt
//!
//! A Tink AES-GCM ciphertext is `prefix || nonce (12) || ciphertext || tag (16)`. The prefix is `0x01` and the key ID
//! (big-endian) for `TINK`, `0x00` and the key ID for `CRUNCHY` and `LEGACY` (Tink reads a `LEGACY` AES-GCM key as
//! `CRUNCHY`), and nothing for `RAW`. Encryption uses the primary key. Decryption tries every enabled key whose prefix
//! matches the first five bytes, in keyset order, then every enabled `RAW` key on the whole ciphertext.

use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use prost::Message;
use zeroize::Zeroizing;

use crate::Error;
use crate::gcm::{Gcm, NONCE, TAG};

/// The type URL of Tink's AES-GCM key proto.
pub const AES_GCM_TYPE_URL: &str = "type.googleapis.com/google.crypto.tink.AesGcmKey";

/// The largest key file the Kotlin server's `readKey` accepts, in bytes.
pub const MAX_KEY_FILE: u64 = 4096;

/// Tink's key and keyset protos (`proto/tink.proto` and `proto/aes_gcm.proto`), written out by hand so the build needs
/// no `protoc`. Enum fields are plain `int32`, which is the same varint on the wire.
#[allow(clippy::struct_field_names, reason = "the fields keep Tink's proto names")]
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

    /// `google.crypto.tink.Keyset`.
    #[derive(Clone, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct Keyset {
        #[prost(uint32, tag = "1")]
        pub(super) primary_key_id: u32,
        #[prost(message, repeated, tag = "2")]
        pub(super) key: Vec<Key>,
    }

    /// `google.crypto.tink.Keyset.Key`.
    #[derive(Clone, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct Key {
        #[prost(message, optional, tag = "1")]
        pub(super) key_data: Option<KeyData>,
        /// `KeyStatusType`: 1 enabled, 2 disabled, 3 destroyed.
        #[prost(int32, tag = "2")]
        pub(super) status: i32,
        #[prost(uint32, tag = "3")]
        pub(super) key_id: u32,
        /// `OutputPrefixType`: 1 TINK, 2 LEGACY, 3 RAW, 4 CRUNCHY.
        #[prost(int32, tag = "4")]
        pub(super) output_prefix_type: i32,
    }

    /// `google.crypto.tink.KeyData`. Its value is a serialized key proto, so it is zeroized on drop.
    #[derive(Clone, prost::Message)]
    #[prost(skip_debug)]
    pub(super) struct KeyData {
        #[prost(string, tag = "1")]
        pub(super) type_url: String,
        #[prost(bytes = "vec", tag = "2")]
        pub(super) value: Vec<u8>,
        /// `KeyMaterialType`: 1 symmetric.
        #[prost(int32, tag = "3")]
        pub(super) key_material_type: i32,
    }

    /// `google.crypto.tink.AesGcmKey`. Zeroized on drop.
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

/// A cleartext Tink keyset, as the Kotlin server keeps it in `WORDPERCH_KEY_FILE`. Its key material is zeroized when
/// it is dropped, and its `Debug` output shows only key IDs.
#[derive(Clone)]
pub struct Keyset {
    proto: proto::Keyset,
}

impl fmt::Debug for Keyset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Keyset")
            .field("primary_key_id", &self.proto.primary_key_id)
            .field("key_ids", &self.proto.key.iter().map(|k| k.key_id).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Keyset {
    /// Parses Tink's binary keyset format, as `TinkProtoKeysetFormat.parseKeyset` reads it. The keyset is checked as
    /// [`Keyset::aead`] would use it, so a keyset that parses here also makes an [`Aead`].
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let proto = proto::Keyset::decode(bytes).map_err(|_| Error::Keyset("not a Tink binary keyset"))?;
        let keyset = Self { proto };
        keyset.aead()?;
        Ok(keyset)
    }

    /// A new keyset with one random AES-256-GCM key and the `TINK` output prefix, as Kotlin's `initializeKey` makes
    /// with `PredefinedAeadParameters.AES256_GCM`. The key ID is random, non-zero and below 2³¹, like Tink Java's.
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
                key_data: Some(proto::KeyData {
                    type_url: AES_GCM_TYPE_URL.to_owned(),
                    value: key.encode_to_vec(),
                    key_material_type: proto::SYMMETRIC,
                }),
                status: proto::ENABLED,
                key_id,
                output_prefix_type: proto::TINK,
            }],
        };
        Ok(Self { proto })
    }

    /// The keyset in Tink's binary format, as `TinkProtoKeysetFormat.serializeKeyset` writes it.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.proto.encode_to_vec())
    }

    /// The ID of the key that encrypts.
    pub fn primary_key_id(&self) -> u32 {
        self.proto.primary_key_id
    }

    /// Reads the key file as Kotlin's `readKey` does. It must be a regular file (not a link), have exactly the
    /// permissions `rw-------`, and hold 1 to 4096 bytes.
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
        if bytes.is_empty() || bytes.len() as u64 > MAX_KEY_FILE {
            return Err(Error::KeyFile);
        }
        Self::parse(&bytes)
    }

    /// Writes the keyset to a new file with permissions `rw-------`, as Kotlin's `initializeKey` does. It never
    /// replaces an existing file.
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

    /// The AEAD this keyset makes, as Tink's `getPrimitive(Aead)` does.
    ///
    /// The keyset must have an enabled primary key, and every enabled key must be a version-0 AES-GCM key of 16, 24
    /// or 32 bytes with a known output prefix. Disabled and destroyed keys are left out.
    pub fn aead(&self) -> Result<Aead, Error> {
        let mut entries = Vec::new();
        let mut primary = None;
        for key in &self.proto.key {
            if key.key_data.is_none()
                || key.status == proto::UNKNOWN_STATUS
                || key.output_prefix_type == proto::UNKNOWN_PREFIX
            {
                return Err(Error::Keyset("a key has no data, status or output prefix"));
            }
            if key.status != proto::ENABLED {
                continue;
            }
            if key.key_id == self.proto.primary_key_id {
                if primary.is_some() {
                    return Err(Error::Keyset("the keyset has several primary keys"));
                }
                primary = Some(entries.len());
            }
            entries.push(Entry::new(key)?);
        }
        if entries.is_empty() {
            return Err(Error::Keyset("the keyset has no enabled key"));
        }
        let primary = primary.ok_or(Error::Keyset("the keyset has no enabled primary key"))?;
        Ok(Aead { primary, entries })
    }
}

/// Reads `WORDPERCH_KEY_FILE` and makes its AEAD: Kotlin's `readKey`.
pub fn read_key(path: &Path) -> Result<Aead, Error> {
    Keyset::read(path)?.aead()
}

/// Writes a new installation key to `path`: Kotlin's `initializeKey` (`wordperch admin init-key`).
pub fn initialize_key(path: &Path) -> Result<(), Error> {
    Keyset::generate()?.write_new(path)
}

/// One enabled key: its ciphertext prefix and its cipher.
struct Entry {
    id: u32,
    /// Five bytes for `TINK`, `CRUNCHY` and `LEGACY`; `None` for `RAW`.
    prefix: Option<[u8; 5]>,
    cipher: Gcm,
}

impl Entry {
    fn new(key: &proto::Key) -> Result<Self, Error> {
        let data = key.key_data.as_ref().ok_or(Error::Keyset("a key has no data"))?;
        if data.type_url != AES_GCM_TYPE_URL {
            return Err(Error::Keyset("an enabled key is not an AES-GCM key"));
        }
        let gcm = proto::AesGcmKey::decode(data.value.as_slice())
            .map_err(|_| Error::Keyset("an AES-GCM key is malformed"))?;
        if gcm.version != 0 {
            return Err(Error::Keyset("an AES-GCM key has an unknown version"));
        }
        let cipher = Gcm::new(&gcm.key_value).ok_or(Error::Keyset("an AES-GCM key is not 16, 24 or 32 bytes"))?;
        let id = key.key_id.to_be_bytes();
        let prefix = match key.output_prefix_type {
            proto::TINK => Some([1, id[0], id[1], id[2], id[3]]),
            proto::CRUNCHY | proto::LEGACY => Some([0, id[0], id[1], id[2], id[3]]),
            proto::RAW => None,
            _ => return Err(Error::Keyset("a key has an unknown output prefix")),
        };
        Ok(Self {
            id: key.key_id,
            prefix,
            cipher,
        })
    }

    /// Opens `body` (nonce, ciphertext and tag, without the prefix).
    fn open(&self, body: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        if body.len() < NONCE + TAG {
            return Err(Error::Decrypt);
        }
        let (nonce, sealed) = body.split_at(NONCE);
        self.cipher.open(nonce, sealed, aad)
    }
}

/// Tink's AES-GCM AEAD over a keyset: what the Kotlin server's `Aead` from `readKey` does, byte for byte.
pub struct Aead {
    primary: usize,
    entries: Vec<Entry>,
}

impl fmt::Debug for Aead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Aead")
            .field("primary_key_id", &self.entries[self.primary].id)
            .field("key_ids", &self.entries.iter().map(|e| e.id).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Aead {
    /// Parses a binary keyset and makes its AEAD.
    pub fn from_keyset_bytes(bytes: &[u8]) -> Result<Self, Error> {
        Keyset::parse(bytes)?.aead()
    }

    /// Encrypts `plain` under the primary key with a random nonce, bound to `aad`: Tink's `Aead.encrypt`.
    pub fn encrypt(&self, plain: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        let entry = &self.entries[self.primary];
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

    /// Decrypts a Tink ciphertext bound to `aad`: Tink's `Aead.decrypt`. Keys whose prefix matches are tried first,
    /// then the `RAW` keys on the whole ciphertext.
    pub fn decrypt(&self, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        if ciphertext.len() > 5 {
            let (prefix, body) = ciphertext.split_at(5);
            for entry in self.entries.iter().filter(|e| e.prefix.is_some_and(|p| p == prefix)) {
                if let Ok(plain) = entry.open(body, aad) {
                    return Ok(plain);
                }
            }
        }
        for entry in self.entries.iter().filter(|e| e.prefix.is_none()) {
            if let Ok(plain) = entry.open(ciphertext, aad) {
                return Ok(plain);
            }
        }
        Err(Error::Decrypt)
    }

    /// The ID of the key that encrypts.
    pub fn primary_key_id(&self) -> u32 {
        self.entries[self.primary].id
    }
}
