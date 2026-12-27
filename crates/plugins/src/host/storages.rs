use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wordperch_backup_storage_api::{Failure, Place};
use wordperch_net::service::ServiceError;
use wordperch_net::service::storage::{Place as Entered, Signs, Storage, Waits};

use super::Host;
use crate::bindings::WordperchPluginPre;
use crate::imports::Env;
use crate::manifest::{SERVICE, StorageSigning};
use crate::running::{Keeps, PluginStorage};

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
    pub fn plugin_storage(&self, id: &str, place: &Place) -> Result<PluginStorage, Failure> {
        let approved = self.approved(id).map_err(|_| missing())?;
        let manifest = approved.manifest();
        let spec = manifest.backup_storage.ok_or_else(missing)?;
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
            .instantiate_pre(approved.component())
            .and_then(WordperchPluginPre::new)
            .map_err(|_| missing())?;
        Ok(PluginStorage::new(Keeps {
            env: Arc::new(Env {
                id: manifest.id.clone(),
                granted: BTreeSet::from([SERVICE.to_owned()]),
                services: self.0.services.clone(),
                loopback_http: self.0.options.loopback_http,
                service: None,
                room: crate::records::Room::default(),
                unfinished: AtomicBool::new(false),
                films: None,
                withheld: None,
            }),
            engine: self.0.engine.clone(),
            pre,
            limits: self.0.options.limits,
            storage: Arc::new(storage),
        }))
    }
}
