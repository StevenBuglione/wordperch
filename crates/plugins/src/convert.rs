use wordperch_plugins_api::library::Caller;
use wordperch_plugins_api::types as api;

use crate::bindings::exports::wordperch::plugin::{endpoints, metadata, plugin, views};
use crate::bindings::wordperch::plugin::types;

impl From<&Caller> for types::Caller {
    #[inline]
    fn from(caller: &Caller) -> Self {
        match caller {
            Caller::Owner => Self {
                role: types::Access::Owner,
                reader_id: None,
            },
            Caller::Reader(id) => Self {
                role: types::Access::Reader,
                reader_id: Some(id.clone()),
            },
            Caller::Plugin => Self {
                role: types::Access::Reader,
                reader_id: None,
            },
        }
    }
}

impl From<Caller> for types::Caller {
    #[inline]
    fn from(caller: Caller) -> Self {
        match caller {
            Caller::Reader(id) => Self {
                role: types::Access::Reader,
                reader_id: Some(id),
            },
            Caller::Owner | Caller::Plugin => Self::from(&caller),
        }
    }
}

impl From<types::Access> for api::Access {
    #[inline]
    fn from(access: types::Access) -> Self {
        match access {
            types::Access::Reader => Self::Reader,
            types::Access::Owner => Self::Owner,
        }
    }
}

impl From<api::Method> for types::Method {
    #[inline]
    fn from(method: api::Method) -> Self {
        match method {
            api::Method::Get => Self::Get,
            api::Method::Post => Self::Post,
            api::Method::Put => Self::Put,
            api::Method::Delete => Self::Delete,
        }
    }
}

impl From<types::Method> for api::Method {
    #[inline]
    fn from(method: types::Method) -> Self {
        match method {
            types::Method::Get => Self::Get,
            types::Method::Post => Self::Post,
            types::Method::Put => Self::Put,
            types::Method::Delete => Self::Delete,
        }
    }
}

impl From<types::ViewSlot> for api::ViewSlot {
    #[inline]
    fn from(slot: types::ViewSlot) -> Self {
        match slot {
            types::ViewSlot::Home => Self::Home,
            types::ViewSlot::BookDetail => Self::BookDetail,
            types::ViewSlot::Settings => Self::Settings,
            types::ViewSlot::Reader => Self::Reader,
        }
    }
}

impl From<plugin::Destination> for api::Destination {
    #[inline]
    fn from(destination: plugin::Destination) -> Self {
        match destination {
            plugin::Destination::Local => Self::Local,
            plugin::Destination::Remote => Self::Remote,
        }
    }
}

impl From<api::BookQuery> for types::BookQuery {
    #[inline]
    fn from(query: api::BookQuery) -> Self {
        Self {
            title: query.title,
            authors: query.authors,
            isbn: query.isbn,
            language: query.language,
        }
    }
}

impl From<&api::BookQuery> for types::BookQuery {
    #[inline]
    fn from(query: &api::BookQuery) -> Self {
        Self::from(query.clone())
    }
}

impl From<plugin::Contributions> for api::Contributions {
    fn from(contributions: plugin::Contributions) -> Self {
        Self {
            endpoints: contributions
                .endpoints
                .into_iter()
                .map(|endpoint| api::Endpoint {
                    method: endpoint.method.into(),
                    path: endpoint.path,
                    access: endpoint.access.into(),
                })
                .collect(),
            views: contributions
                .views
                .into_iter()
                .map(|view| api::View {
                    id: view.id,
                    slot: view.slot.into(),
                    access: view.access.into(),
                    actions: view.actions,
                })
                .collect(),
            hooks: contributions
                .hooks
                .into_iter()
                .map(|hook| api::Hook {
                    id: hook.id,
                    label: hook.label,
                    events: hook.events,
                })
                .collect(),
            metadata_sources: contributions
                .metadata_sources
                .into_iter()
                .map(|source| api::MetadataSource {
                    id: source.id,
                    label: source.label,
                })
                .collect(),
            reading_assistants: contributions
                .reading_assistants
                .into_iter()
                .map(|assistant| api::ReadingAssistant {
                    id: assistant.id,
                    model: assistant.model,
                    destination: assistant.destination.into(),
                })
                .collect(),
            schedules: contributions
                .schedules
                .into_iter()
                .map(|schedule| api::Schedule {
                    name: schedule.name,
                    every_seconds: schedule.every_seconds,
                })
                .collect(),
        }
    }
}

impl From<api::Request> for endpoints::Request {
    #[inline]
    fn from(request: api::Request) -> Self {
        Self {
            method: request.method.into(),
            path: request.path,
            caller: request.caller.into(),
            path_parameters: request.path_parameters,
            query: request.query,
            body: request.body,
        }
    }
}

impl From<endpoints::Response> for api::Response {
    #[inline]
    fn from(response: endpoints::Response) -> Self {
        Self {
            status: response.status,
            body: response.body,
        }
    }
}

impl From<api::ViewRequest> for views::ViewRequest {
    #[inline]
    fn from(request: api::ViewRequest) -> Self {
        Self {
            caller: request.caller.into(),
            book: request.book.map(Into::into),
            book_id: request.book_id,
            href: request.href,
        }
    }
}

impl From<api::ViewAction> for views::ViewAction {
    #[inline]
    fn from(action: api::ViewAction) -> Self {
        Self {
            action: action.action,
            request: action.request.into(),
            on: action.on,
            value: action.value,
        }
    }
}

impl From<metadata::MetadataCandidate> for api::MetadataCandidate {
    #[inline]
    fn from(candidate: metadata::MetadataCandidate) -> Self {
        Self {
            reference: candidate.reference,
            title: candidate.title,
            authors: candidate.authors,
            description: candidate.description,
            first_published_year: candidate.first_published_year,
            subjects: candidate.subjects,
            isbn13: candidate.isbn13,
            page_count: candidate.page_count,
            link: candidate.link,
        }
    }
}
