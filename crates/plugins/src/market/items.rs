use std::collections::BTreeMap;

use wordperch_contract::types::{
    MarketplaceCategory, MarketplaceItem, MarketplaceProgram, MarketplaceState, PluginData, PluginInfo, PluginNeed,
    PluginStatus, PluginUpdate, PluginUpdateKind,
};
use wordperch_core::language::Language;
use wordperch_plugins_api::market::{Decision, Offer, Offers};

use super::{Market, blocked, mark, shelf_release};
use crate::blocks::Blocks;
use crate::host::data;
use crate::host::registry::failure;
use crate::kinds;
use crate::manifest::{AGENT_HARNESS, FACTS, LIBRARY, Manifest, VOICE_AGENT};
use crate::registry::{Error, Offered, compare_versions};
use crate::shelf::{Shelved, known, said};
use crate::state;

pub(super) const ICON: &str = "plugin";

fn category(manifest: &Manifest) -> MarketplaceCategory {
    if manifest.provides(FACTS) {
        MarketplaceCategory::BookDetails
    } else if manifest.provides(AGENT_HARNESS) {
        MarketplaceCategory::Ai
    } else if manifest.provides(VOICE_AGENT) {
        MarketplaceCategory::Voices
    } else if manifest.provides(LIBRARY) {
        MarketplaceCategory::Libraries
    } else {
        MarketplaceCategory::Other
    }
}

const fn shown(status: PluginStatus) -> MarketplaceState {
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
        || (shown(info.status), info.problem.clone()),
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

fn used(manifest: &Manifest, language: Language) -> Option<PluginData> {
    data(manifest).map(|told| PluginData {
        sends: said(told.sends, language),
        to: said(told.to, language),
        kept: said(told.kept, language),
        ..told
    })
}

fn shelf_item(shelved: &Shelved, language: Language) -> MarketplaceItem {
    let (entry, manifest) = (shelved.entry.clone().in_language(language), &shelved.manifest);
    MarketplaceItem {
        release: Some(shelf_release(shelved)),
        id: entry.id,
        name: entry.name,
        icon: entry.icon,
        category: if manifest.provides(FACTS) {
            MarketplaceCategory::BookDetails
        } else {
            entry.category
        },
        summary: entry.summary,
        maker: if manifest.author.is_empty() {
            "WordPerch".into()
        } else {
            manifest.author.clone()
        },
        version: manifest.version.clone(),
        installed: None,
        size: size(shelved.bytes.len()),
        gets: entry.gets,
        know: entry.know,
        sees: entry.sees,
        stops: Some(kinds::stops(manifest, language)),
        keeps: None,
        missing: None,
        data: used(manifest, language),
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

fn installed_item(info: &PluginInfo, manifest: &Manifest, language: Language) -> MarketplaceItem {
    let (state, problem) = standing(info);
    MarketplaceItem {
        release: None,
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
        stops: Some(kinds::stops(manifest, language)),
        keeps: None,
        missing: None,
        data: used(manifest, language),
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

fn signed_update<'a>(item: &MarketplaceItem, offers: &'a [Offered]) -> Option<&'a Offered> {
    offers
        .iter()
        .filter(|offer| {
            item.program.is_none()
                && offer.entry.id == item.id
                && offer.reviewed
                && offer.action == "update"
                && offer.blocked.is_none()
                && compare_versions(&offer.entry.version, &item.version).is_gt()
        })
        .max_by(|a, b| compare_versions(&a.entry.version, &b.entry.version))
}

fn listed(offered: &Offered) -> MarketplaceItem {
    let entry = &offered.entry;
    MarketplaceItem {
        release: Some(offered.release.clone()),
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
        stops: None,
        keeps: None,
        missing: None,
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

    pub fn need(&self, id: &str, language: Language) -> Result<Option<PluginNeed>, Error> {
        let info = self.host.info_in(id, language).map_err(failure)?;
        let (state, problem) = info.as_ref().map_or_else(|| self.absent(id, language), standing);
        let name = self.shelf.entry(id).or_else(|| known(id)).map(|entry| entry.name);
        Ok((state != MarketplaceState::Installed).then(|| PluginNeed {
            id: id.to_owned(),
            name: name.or(info.map(|info| info.name)).unwrap_or_else(|| id.to_owned()),
            state,
            problem,
        }))
    }

    fn installed(&self, language: Language) -> Result<BTreeMap<String, (PluginInfo, Manifest)>, Error> {
        let listed = self.host.list_in(language).map_err(failure)?;
        Ok(listed
            .into_iter()
            .filter_map(|info| {
                let manifest = self.host.manifest_of(&info.id)?;
                Some((info.id.clone(), (info, manifest)))
            })
            .collect())
    }

    fn overlay(
        &self,
        item: &mut MarketplaceItem,
        info: &PluginInfo,
        newer: Option<&Shelved>,
        language: Language,
    ) -> Result<(), Error> {
        item.installed = Some(info.version.clone());
        (item.state, item.problem) = standing(info);
        item.reviewed = info.reviewed == Some(true);
        let Some(shelved) = newer else {
            item.version.clone_from(&info.version);
            return Ok(());
        };
        item.asks = self.host.asked(&shelved.manifest, language).map_err(failure)?;
        if matches!(item.state, MarketplaceState::Installed | MarketplaceState::Failed) || info.blocked.is_some() {
            item.state = MarketplaceState::Update;
        }
        Ok(())
    }

    fn overlay_listed(
        &self,
        item: &mut MarketplaceItem,
        info: &PluginInfo,
        offered: &Offered,
        language: Language,
    ) -> Result<(), Error> {
        if offered.action != "update" || offered.blocked.is_some() {
            return self.overlay(item, info, None, language);
        }
        let version = item.version.clone();
        self.overlay(item, info, None, language)?;
        item.version = version;
        item.state = MarketplaceState::Update;
        item.asks = self
            .host
            .asked_permissions(&item.id, &item.permissions, language)
            .map_err(failure)?;
        Ok(())
    }

    fn record_origin(&self, item: &mut MarketplaceItem) -> Result<(), Error> {
        if item.state != MarketplaceState::Update
            && let Some(hash) = self.host.info(&item.id).map_err(failure)?.and_then(|info| info.sha256)
            && let Some((registry, release)) = self.registries.recorded(&item.id, &hash)?
        {
            item.registry = Some(registry);
            item.release = Some(
                item.release
                    .take()
                    .filter(|shown| shown.digest == release.digest)
                    .unwrap_or(release),
            );
        }
        Ok(())
    }

    pub async fn offers(&self, language: Language) -> Result<Offers, Error> {
        let blocks = Blocks::of(&self.store)?;
        let stock = self.shelved().await;
        let mut installed = self.installed(language)?;
        let all = self.registries.offered(&self.host).await?;
        let mut offers = Vec::new();
        for shelved in &stock {
            let mut item = shelf_item(shelved, language);
            let blocked = blocked(&blocks, shelved);
            let mut program = shelved.connects().map(str::to_owned);
            let current = installed.remove(&item.id);
            if let Some((info, _)) = &current
                && shelved.manifest.harness.is_none()
                && let Some(offered) = signed_update(&item, &all.offered)
            {
                item.release = Some(offered.release.clone());
                item.registry = Some(offered.registry.id.clone());
                item.version.clone_from(&offered.entry.version);
                item.permissions.clone_from(&offered.entry.permissions);
                item.size = offered.entry.package.size;
                self.overlay_listed(&mut item, info, offered, language)?;
            } else if let Some((info, _)) = current {
                let newer = Some(shelved).filter(|shelved| blocked.is_none() && newer(shelved, &info));
                self.overlay(&mut item, &info, newer, language)?;
                program = program.or_else(|| self.host.program_of(&item.id));
            } else if let Some(why) = blocked {
                (item.state, item.problem) = (MarketplaceState::Blocked, Some(why));
            }
            offers.push(Offer { program, item });
        }
        let known: Vec<String> = offers.iter().map(|offer| offer.item.id.clone()).collect();
        for offered in all.offered.iter().filter(|offered| !known.contains(&offered.entry.id)) {
            let mut item = listed(offered);
            let mut program = None;
            let mine = offered.action != "unavailable";
            if let Some((info, manifest)) = installed.get(&item.id).filter(|_| mine) {
                item.category = category(manifest);
                item.data = used(manifest, language);
                item.stops = Some(kinds::stops(manifest, language));
                program = self.host.program_of(&item.id);
                self.overlay_listed(&mut item, info, offered, language)?;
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
                item: installed_item(info, manifest, language),
            });
        }
        for Offer { item, .. } in offers.iter_mut().filter(|offer| offer.item.installed.is_some()) {
            self.record_origin(item)?;
            item.keeps = state::keeps(&self.store, &item.id)?.then_some(true);
            if item.state == MarketplaceState::NeedsApproval
                && item.asks.is_empty()
                && let Some(manifest) = self.host.manifest_of(&item.id)
            {
                item.asks = self.host.asked(&manifest, language).map_err(failure)?;
            }
        }
        self.add_missing(&mut offers, language)?;
        Ok(Offers {
            offers,
            unread: all.unread,
        })
    }

    fn new_terms(&self, plugin: &str, next: Option<&MarketplaceProgram>) -> Option<String> {
        let running = self.host.manifest_of(plugin)?.harness?.supply?;
        let next = &next?.terms;
        (running.terms != *next).then(|| next.clone())
    }

    pub async fn updates(&self, language: Language) -> Result<Vec<PluginUpdate>, Error> {
        let kind = PluginUpdateKind::Plugin;
        let mut out = Vec::new();
        for Offer { item, .. } in self.offers(language).await?.offers {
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
            let terms = self.new_terms(&item.id, item.program.as_ref());
            let unattended = item
                .release
                .as_ref()
                .is_none_or(|release| matches!(release.channel.as_str(), "bundled" | "catalog"));
            out.push(PluginUpdate {
                release: item.release,
                kind,
                id: item.id,
                name: item.name,
                icon: item.icon,
                from,
                to: item.version,
                registry: item.registry,
                automatic: unattended && item.reviewed && item.asks.is_empty() && !rejected,
                permissions: item.permissions,
                asks: item.asks,
                terms,
                rejected,
                later: decision == Some(Decision::Later),
                progress: None,
            });
        }
        Ok(out)
    }
}
