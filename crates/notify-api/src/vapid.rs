use wordperch_core::db::Db;
use wordperch_crypto::Aead;
use wordperch_crypto::webpush::VapidKey;

pub trait Vapid<D: Db> {
    fn get_or_create(tx: &D::Conn, aead: &Aead) -> Result<VapidKey, D::Failure>;
}
