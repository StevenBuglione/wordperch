use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wordperch_backup_storage_api::{Failure, Place};
use wordperch_net::service::ServiceError;
use wordperch_net::service::storage::{Place as Entered, Signs, Storage, Waits};

use super::{Host, Package, blocker, state};
use crate::bindings::WordperchPluginPre;
use crate::imports::Env;
use crate::manifest::{SERVICE, StorageSigning};
use crate::running::{Keeps, PluginStorage};

const S3: &[u8] = include_bytes!("../../../../plugins/s3-storage/s3-storage.wasm");
const OWN: &str = "s3-storage";

fn refused(error: ServiceError) -> Failure {
    match error {
        ServiceError::Refused(reason) | ServiceError::Failed(reason) => Failure::Failed(reason),
        ServiceError::KeyRejected => Failure::KeyRefused,
        ServiceError::Timeout => Failure::Unreachable,
    }
}

fn missing() -> Failure {
    Failure::Failed("The plugin for this storage isn't running.".to_owned())
}

impl Host {
    pub async fn s3_storage(&self, place: &Place) -> Result<PluginStorage, Failure> {
        let package = self
            .0
            .s3
            .get_or_try_init(|| async {
                let engine = self.0.engine.clone();
                tokio::task::spawn_blocking(move || shipped(&engine))
                    .await
                    .map_err(|_| missing())?
            })
            .await?;
        self.keeper(package, place)
    }

    pub fn plugin_storage(&self, id: &str, place: &Place) -> Result<PluginStorage, Failure> {
        let (_, package) = self.valid(id).ok_or_else(missing)?;
        let record = state::record(&self.0.services.store, id).map_err(|_| missing())?;
        let standing = self.standing().map_err(|_| missing())?;
        if blocker(&package, record.as_ref(), &standing).is_some() {
            return Err(missing());
        }
        self.keeper(&package, place)
    }

    fn keeper(&self, package: &Package, place: &Place) -> Result<PluginStorage, Failure> {
        let spec = package.manifest.backup_storage.ok_or_else(missing)?;
        let storage = Storage::new(
            &Entered {
                address: &place.address,
                bucket: &place.bucket,
                region: &place.region,
                key_id: &place.key_id,
                secret: &place.secret,
                ca: None,
                signs: match spec.signs {
                    StorageSigning::S3 => Signs::S3,
                    StorageSigning::Key => Signs::Key,
                },
            },
            Waits::default(),
        )
        .map_err(refused)?;
        let pre = self
            .0
            .linker
            .instantiate_pre(&package.component)
            .and_then(WordperchPluginPre::new)
            .map_err(|_| missing())?;
        Ok(PluginStorage::new(Keeps {
            env: Arc::new(Env {
                id: package.manifest.id.clone(),
                granted: BTreeSet::from([SERVICE.to_owned()]),
                services: self.0.services.clone(),
                loopback_http: self.0.options.loopback_http,
                service: None,
                room: crate::records::Room::default(),
                unfinished: AtomicBool::new(false),
            }),
            engine: self.0.engine.clone(),
            pre,
            limits: self.0.options.limits,
            storage: Arc::new(storage),
        }))
    }
}

fn shipped(engine: &wasmtime::Engine) -> Result<Package, Failure> {
    let package = crate::package::read(engine, S3, false).map_err(|_| missing())?;
    let own = package.manifest.id == OWN && crate::reviewed::shipped(&package.sha256);
    own.then_some(package).ok_or_else(missing)
}
