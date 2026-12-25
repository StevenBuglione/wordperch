use wordperch_store::rusqlite::{OptionalExtension as _, params};

use super::{Consent, Error, Failure, Host, InstallRow, Registries, rows};

const PENDING: &str = "plugin.registry.activating";

fn unreadable() -> Failure {
    Failure::new(
        "plugin_install_record",
        500,
        "Could not read the pending plugin installation.",
    )
}

impl Registries {
    pub(super) async fn reconcile(&self, host: &impl Host) -> Result<(), Error> {
        let _turn = self.activation.lock().await;
        self.recover_pending(host).await
    }

    pub(super) async fn recover_pending(&self, host: &impl Host) -> Result<(), Error> {
        let pending: Option<String> = self
            .blocking(|db| {
                Ok(db
                    .query_row("SELECT value FROM server_setting WHERE name=?", [PENDING], |row| {
                        row.get(0)
                    })
                    .optional()?)
            })
            .await?;
        if let Some(value) = pending {
            let row: InstallRow = serde_json::from_str(&value).map_err(|_| unreadable())?;
            let installed = host.installed_hash(&row.plugin).as_ref() == Some(&row.sha256);
            self.finish_activation(row, installed).await?;
        }
        Ok(())
    }

    async fn finish_activation(&self, row: InstallRow, installed: bool) -> Result<(), Error> {
        self.blocking_write(move |db| {
            if installed
                && rows::registries(db)?
                    .iter()
                    .any(|s| s.id == row.registry && s.url == row.registry_url)
            {
                rows::upsert_install(db, &row.as_row())?;
            }
            db.execute("DELETE FROM server_setting WHERE name=?", [PENDING])?;
            Ok(())
        })
        .await
    }

    pub(super) async fn activate<H: Host>(
        &self,
        host: &H,
        row: InstallRow,
        package: Vec<u8>,
        grants: Vec<String>,
        consent: Consent,
    ) -> Result<H::Info, Error> {
        let reviewed = self.wordperch.contains_key(&row.key_id);
        let value = serde_json::to_string(&row).map_err(|_| unreadable())?;
        let (source, keys, _) = self.trusted(&row.registry).await?;
        if source.url != row.registry_url || !keys.contains_key(&row.key_id) {
            return Err(super::receipt::changed().into());
        }
        self.blocking_write(move |db| {
            db.execute(
                "INSERT INTO server_setting(name,value) VALUES(?,?)",
                params![PENDING, value],
            )?;
            Ok(())
        })
        .await?;
        let result = Box::pin(host.install(package, grants, reviewed, consent)).await;
        self.finish_activation(row, result.is_ok()).await?;
        Ok(result?)
    }
}
