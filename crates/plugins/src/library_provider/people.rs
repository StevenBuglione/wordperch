use wasmtime::Store;
use wasmtime::component::Instance;
use wordperch_library_provider_api::{Cover, LibraryFailure, PersonDetail};

use super::transport::Permit;
use super::world::LibraryPlugin;
use super::world::people::LibraryPeopleHost;
use super::world::people::exports::wordperch::plugin::library_people::Guest;
use super::{State, WasmLibraryProvider};

pub(super) struct Guests {
    pub(super) library: LibraryPlugin,
    people: Option<LibraryPeopleHost>,
}

impl Guests {
    pub(super) fn of(store: &mut Store<State>, instance: &Instance) -> wasmtime::Result<Self> {
        Ok(Self {
            library: LibraryPlugin::new(&mut *store, instance)?,
            people: LibraryPeopleHost::new(&mut *store, instance).ok(),
        })
    }
}

impl WasmLibraryProvider {
    async fn of_people<R>(
        &self,
        link: &str,
        call: impl AsyncFnOnce(&mut Store<State>, &Guest, &str) -> wasmtime::Result<Result<R, String>>,
    ) -> Result<R, LibraryFailure> {
        self.ask(
            link,
            Permit::Read,
            None,
            async |store, guests: &Guests, link| match &guests.people {
                Some(people) => call(store, people.wordperch_plugin_library_people(), link).await,
                None => Ok(Err(LibraryFailure::UNSUPPORTED.to_string())),
            },
        )
        .await
    }

    pub(super) async fn described(&self, link: &str) -> Result<Vec<PersonDetail>, LibraryFailure> {
        let found = self
            .of_people(link, async |store, people, link| people.call_people(store, link).await)
            .await?;
        Ok(found
            .into_iter()
            .map(|person| PersonDetail {
                id: person.id,
                biography: person.biography,
                has_portrait: person.has_portrait,
            })
            .collect())
    }

    pub(super) async fn pictured(&self, link: &str, person: &str) -> Result<Cover, LibraryFailure> {
        let found = self
            .of_people(link, async |store, people, link| {
                people.call_portrait(store, link, person).await
            })
            .await?;
        Ok(Cover {
            content_type: found.type_,
            bytes: found.bytes,
        })
    }
}
