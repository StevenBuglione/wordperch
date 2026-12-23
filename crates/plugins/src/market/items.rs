use std::collections::BTreeMap;

use wordperch_contract::types::{
    MarketplaceCategory, MarketplaceItem, MarketplaceProgram, MarketplaceState, PluginInfo, PluginStatus, PluginUpdate,
    PluginUpdateKind,
};
use wordperch_plugins_api::market::{Decision, Offer, Offers};

use super::{Market, blocked, mark};
use crate::blocks::{Blocks, WORDPERCH};
use crate::host::data;
use crate::host::registry::failure;
use crate::manifest::{AGENT_HARNESS, Manifest, VOICE_AGENT};
use crate::registry::{Error, Offered, compare_versions};
use crate::shelf::Shelved;

pub(super) const ICON: &str = "plugin";
const LIBRARY: &str = "library";

fn category(manifest: &Manifest) -> MarketplaceCategory {
    if manifest.provides(AGENT_HARNESS) {
        MarketplaceCategory::Ai
    } else if manifest.provides(VOICE_AGENT) {
        MarketplaceCategory::Voices
    } else if manifest.provides(LIBRARY) {
        MarketplaceCategory::Libraries
    } else {
        MarketplaceCategory::Other
    }
}

const fn state(status: PluginStatus) -> MarketplaceState {
    match status {
        PluginStatus::Active => MarketplaceState::Installed,
        PluginStatus::AwaitingApproval => MarketplaceState::NeedsApproval,
        PluginStatus::NeedsSettings => MarketplaceState::NeedsSettings,
        PluginStatus::Disabled => MarketplaceState::Off,
        PluginStatus::Failed | PluginStatus::Invalid => MarketplaceState::Failed,
    }
}

fn standing(info: &PluginInfo) -> (MarketplaceState, Option<String>) {
    info.blocked.clone().map_or_else(
        || (state(info.status), info.problem.clone()),
        |why| (MarketplaceState::Blocked, Some(why)),
    )
}

fn newer(shelved: &Shelved, info: &PluginInfo) -> bool {
    let order = compare_versions(&shelved.manifest.version, &info.version);
    order.is_gt() || (order.is_eq() && info.sha256.as_deref() != Some(shelved.sha256.as_str()))
}

fn size(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn brings(manifest: &Manifest) -> Option<MarketplaceProgram> {
    let harness = manifest.harness.as_ref()?;
    let supply = harness.supply.as_ref()?;
    Some(MarketplaceProgram {
        id: harness.program.clone(),
        name: supply.name.clone(),
        vendor: supply.vendor.clone(),
        terms: supply.terms.clone(),
        accepted: false,
        provider: harness.program.clone(),
        version: supply.version.clone(),
        installed: None,
    })
}

fn shelf_item(shelved: &Shelved) -> MarketplaceItem {
    let (entry, manifest) = (&shelved.entry, &shelved.manifest);
    MarketplaceItem {
        id: entry.id.clone(),
        name: entry.name.clone(),
        icon: entry.icon.clone(),
        category: entry.category,
        summary: entry.summary.clone(),
        maker: if manifest.author.is_empty() {
            "WordPerch".into()
        } else {
            manifest.author.clone()
        },
        version: manifest.version.clone(),
        installed: None,
        size: size(shelved.bytes.len()),
        gets: entry.gets.clone(),
        know: entry.know.clone(),
        sees: entry.sees.clone(),
        data: data(manifest),
        permissions: manifest.permissions.clone(),
        reviewed: true,
        registry: None,
        program: brings(manifest),
        state: MarketplaceState::Get,
        problem: None,
        asks: Vec::new(),
        progress: None,
    }
}

fn installed_item(info: &PluginInfo, manifest: &Manifest) -> MarketplaceItem {
    let (state, problem) = standing(info);
    MarketplaceItem {
        id: info.id.clone(),
        name: info.name.clone(),
        icon: ICON.into(),
        category: category(manifest),
        summary: info.description.clone(),
        maker: info.author.clone(),
        version: info.version.clone(),
        installed: Some(info.version.clone()),
        size: 0,
        gets: Vec::new(),
        know: Vec::new(),
        sees: Vec::new(),
        data: data(manifest),
        permissions: manifest.permissions.clone(),
        reviewed: info.reviewed == Some(true),
        registry: None,
        program: None,
        state,
        problem,
        asks: Vec::new(),
        progress: None,
    }
}

fn listed(offered: &Offered) -> MarketplaceItem {
    let entry = &offered.entry;
    MarketplaceItem {
        id: entry.id.clone(),
        name: entry.name.clone(),
        icon: ICON.into(),
        category: MarketplaceCategory::Other,
        summary: entry.description.clone(),
        maker: entry.publisher.clone(),
        version: entry.version.clone(),
        installed: None,
        size: entry.package.size,
        gets: Vec::new(),
        know: Vec::new(),
        sees: Vec::new(),
        data: None,
        permissions: entry.permissions.clone(),
        reviewed: offered.reviewed,
        registry: Some(offered.registry.id.clone()),
        program: None,
        state: MarketplaceState::Get,
        problem: None,
        asks: Vec::new(),
        progress: None,
    }
}

impl Market {
    pub(super) fn icon(&self, id: &str) -> String {
        self.shelf.entry(id).map_or_else(|| ICON.to_owned(), |entry| entry.icon)
    }

    fn installed(&self) -> Result<BTreeMap<String, (PluginInfo, Manifest)>, Error> {
        let listed = self.host.list().map_err(failure)?;
        Ok(listed
            .into_iter()
            .filter_map(|info| {
                let manifest = self.host.manifest_of(&info.id)?;
                Some((info.id.clone(), (info, manifest)))
            })
            .collect())
    }

    fn overlay(&self, item: &mut MarketplaceItem, info: &PluginInfo, newer: Option<&Shelved>) -> Result<(), Error> {
        item.installed = Some(info.version.clone());
        (item.state, item.problem) = standing(info);
        item.reviewed = info.reviewed == Some(true);
        let Some(shelved) = newer else {
            item.version.clone_from(&info.version);
            return Ok(());
        };
        item.asks = self.host.asked(&shelved.manifest).map_err(failure)?;
        if matches!(item.state, MarketplaceState::Installed | MarketplaceState::Failed) || info.blocked.is_some() {
            item.state = MarketplaceState::Update;
        }
        Ok(())
    }

    fn overlay_listed(&self, item: &mut MarketplaceItem, info: &PluginInfo, offered: &Offered) -> Result<(), Error> {
        if offered.action != "update" || offered.blocked.is_some() {
            return self.overlay(item, info, None);
        }
        let version = item.version.clone();
        self.overlay(item, info, None)?;
        item.version = version;
        item.state = MarketplaceState::Update;
        item.asks = self
            .host
            .asked_permissions(&item.id, &item.permissions)
            .map_err(failure)?;
        Ok(())
    }

    fn improve(&self, item: &mut MarketplaceItem, info: Option<&PluginInfo>, offered: &Offered) -> Result<(), Error> {
        let entry = &offered.entry;
        let ready = matches!(offered.action, "install" | "update") && offered.blocked.is_none();
        let newer = compare_versions(&entry.version, &item.version).is_gt();
        if offered.registry.id != WORDPERCH || !ready || !newer {
            return Ok(());
        }
        item.version.clone_from(&entry.version);
        item.permissions.clone_from(&entry.permissions);
        item.size = entry.package.size;
        item.registry = Some(offered.registry.id.clone());
        if let Some(info) = info {
            return self.overlay_listed(item, info, offered);
        }
        (item.state, item.problem) = (MarketplaceState::Get, None);
        Ok(())
    }

    pub async fn offers(&self) -> Result<Offers, Error> {
        let blocks = Blocks::of(&self.store)?;
        let stock = self.shelved().await;
        let mut installed = self.installed()?;
        let mut offers = Vec::new();
        let mut on_shelf = BTreeMap::new();
        for shelved in &stock {
            let mut item = shelf_item(shelved);
            let blocked = blocked(&blocks, shelved);
            let mut program = shelved.connects().map(str::to_owned);
            if let Some((info, _)) = installed.remove(&item.id) {
                let newer = Some(shelved).filter(|shelved| blocked.is_none() && newer(shelved, &info));
                self.overlay(&mut item, &info, newer)?;
                program = program.or_else(|| self.host.program_of(&item.id));
                on_shelf.insert(item.id.clone(), info);
            } else if let Some(why) = blocked {
                (item.state, item.problem) = (MarketplaceState::Blocked, Some(why));
            }
            offers.push(Offer { program, item });
        }
        let known: Vec<String> = offers.iter().map(|offer| offer.item.id.clone()).collect();
        let all = self.registries.offered(&self.host).await?;
        for offered in &all.offered {
            let shelved = offers.iter_mut().find(|offer| offer.item.id == offered.entry.id);
            if let Some(Offer { item, .. }) = shelved {
                self.improve(item, on_shelf.get(&offered.entry.id), offered)?;
            }
        }
        for offered in all.offered.iter().filter(|offered| !known.contains(&offered.entry.id)) {
            let mut item = listed(offered);
            let mut program = None;
            let mine = offered.action != "unavailable";
            if let Some((info, manifest)) = installed.get(&item.id).filter(|_| mine) {
                item.category = category(manifest);
                item.data = data(manifest);
                program = self.host.program_of(&item.id);
                self.overlay_listed(&mut item, info, offered)?;
                installed.remove(&item.id);
            } else if let Some(why) = &offered.blocked {
                (item.state, item.problem) = (MarketplaceState::Blocked, Some(why.clone()));
            } else if !mine {
                (item.state, item.problem) = (MarketplaceState::Unavailable, offered.problem.clone());
            }
            offers.push(Offer { item, program });
        }
        for (info, manifest) in installed.values() {
            offers.push(Offer {
                program: self.host.program_of(&info.id),
                item: installed_item(info, manifest),
            });
        }
        Ok(Offers {
            offers,
            unread: all.unread,
        })
    }

    pub async fn updates(&self) -> Result<Vec<PluginUpdate>, Error> {
        let kind = PluginUpdateKind::Plugin;
        let mut out = Vec::new();
        for Offer { item, .. } in self.offers().await?.offers {
            let (MarketplaceState::Update, Some(from)) = (item.state, item.installed) else {
                continue;
            };
            let key = if item.registry.is_none() {
                self.on_shelf(&item.id).await.map(|shelved| mark(&shelved))?
            } else {
                item.version.clone()
            };
            let decision = self.decision(kind, &item.id, &key)?;
            let rejected = decision == Some(Decision::Rejected);
            out.push(PluginUpdate {
                kind,
                id: item.id,
                name: item.name,
                icon: item.icon,
                from,
                to: item.version,
                registry: item.registry,
                automatic: item.reviewed && item.asks.is_empty() && !rejected,
                permissions: item.permissions,
                asks: item.asks,
                terms: None,
                rejected,
                later: decision == Some(Decision::Later),
                progress: None,
            });
        }
        Ok(out)
    }
}
