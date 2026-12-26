use axum::http::Method;

use super::access::Manner;
use super::table::{intelligence, pages, segment};
use super::{
    Api, account, adding, address, admin_access, agent_access, agents, ai, ai_accounts, ai_settings, alerts,
    annotations, ask, assistant, audiobooks, automations, backups, books, catalog, catch_up, chapter_question, copies,
    covers, detail, diagnostics, glance, helpers, home, jobs, library_setup, limit, marketplace, mcp, metadata, music,
    note_pages, opds, owner, plugins, push, readers, reading, reading_apps, screen, signed_in, speech, study,
    study_ops, test_me, updates, voice,
};
use crate::Services;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Setup(Setup),
    Devices(Devices),
    Keys(Keys),
    AgentAccess(agent_access::Route),
    SignIn(SignIn),
    SignedIn(signed_in::Route),
    AdminAccess(admin_access::Route),
    NewPassword,
    Library(Library),
    Linked(Linked),
    Assisted(Assisted),
}

#[derive(Debug, Clone)]
pub(super) enum Setup {
    Status,
    Claim,
    Me,
    Logout,
    Capabilities,
    Retired,
    LibrarySignIn,
    Progress,
    Change,
}

#[derive(Debug, Clone)]
pub(super) enum Devices {
    PairingCreate,
    PairingReview,
    PairingApprove(String),
    PairingCancel(String),
    PairingExchange(String),
    DisplayCurrent,
    DisplayDisconnect,
    List,
    Revoke(String),
}

#[derive(Debug, Clone)]
pub(super) enum Keys {
    Admin,
    AdminCreate,
    AdminRevoke(String),
    ReaderCreate,
    ReaderRevoke(String),
}

#[derive(Debug, Clone)]
pub(super) enum SignIn {
    Local(super::local::Route),
    OidcStart,
    OidcCallback,
    OidcLogout,
    Mine,
    MyOidcUnlink,
    Admin,
    AdminSave,
    AdminRemove,
    AdminGroups,
    Methods,
}

#[derive(Debug, Clone)]
pub(super) enum Library {
    Adding(adding::Route),
    SharedBooks(adding::shared::Route),
    Readers(readers::Route),
    Account(account::Route),
    Catalog(catalog::Route),
    Annotation(annotations::Route),
    Book(books::Route),
    Cover(covers::Route),
    BookPage(detail::Route),
    Reading(reading::Route),
    Owner(owner::Route),
    Setup(library_setup::Route),
    Jobs(jobs::Route),
    Study(study::Route),
    Metadata(metadata::Route),
    ReadingApps(reading_apps::Route),
    Opds(opds::Route),
    Home(home::Route),
}

#[derive(Debug, Clone)]
pub(super) enum Linked {
    Mcp(mcp::Route),
    Push(push::Route),
    Automations(automations::Route),
    Plugins(plugins::Route),
    Marketplace(marketplace::Route),
    Agents(agents::Route),
    Speech(speech::Route),
    Music(music::Route),
    Audiobooks(audiobooks::Route),
    Screen(screen::Route),
    NotePages(note_pages::Route),
    Backups(backups::Route),
    Copies(copies::Route),
    Alerts(alerts::Route),
    Glance(glance::Route),
    Diagnostics(diagnostics::Route),
    Update(updates::Route),
    Address(address::Route),
}

#[derive(Debug, Clone)]
pub(super) enum Assisted {
    Assistant(assistant::Route),
    Ai(ai::Route),
    Ask(ask::Route),
    AiAccounts(ai_accounts::Route),
    Voice(voice::Route),
    AiSettings(ai_settings::Route),
    StudyOps(study_ops::Route),
    CatchUp(catch_up::Route),
    TestMe(test_me::Route),
    Helpers(helpers::Route),
    ChapterQuestion(chapter_question::Route),
}

impl Route {
    const fn paired(&self) -> bool {
        match self {
            Self::Assisted(Assisted::StudyOps(route)) => route.paired(),
            Self::Devices(route) => route.paired(),
            Self::AgentAccess(_) => true,
            Self::Setup(_)
            | Self::Keys(_)
            | Self::SignIn(_)
            | Self::SignedIn(_)
            | Self::AdminAccess(_)
            | Self::NewPassword
            | Self::Library(_)
            | Self::Linked(_)
            | Self::Assisted(
                Assisted::Assistant(_)
                | Assisted::Ai(_)
                | Assisted::Ask(_)
                | Assisted::AiAccounts(_)
                | Assisted::Voice(_)
                | Assisted::AiSettings(_)
                | Assisted::CatchUp(_)
                | Assisted::TestMe(_)
                | Assisted::Helpers(_)
                | Assisted::ChapterQuestion(_),
            ) => false,
        }
    }

    const fn oidc(&self) -> bool {
        matches!(
            self,
            Self::SignIn(SignIn::OidcStart | SignIn::OidcCallback | SignIn::OidcLogout)
        )
    }

    pub(super) const fn answers_for_itself(&self) -> bool {
        self.mcp() || self.opds() || matches!(self, Self::Setup(Setup::Retired | Setup::LibrarySignIn))
    }

    pub(super) const fn manner(&self) -> Manner {
        if matches!(self, Self::Assisted(Assisted::Voice(voice::Route::Live))) {
            Manner::Socket
        } else {
            Manner::Request
        }
    }

    pub(super) const fn mcp(&self) -> bool {
        matches!(self, Self::Linked(Linked::Mcp(_)))
    }

    pub(super) const fn signs_in(&self) -> bool {
        matches!(
            self,
            Self::SignIn(
                SignIn::OidcCallback
                    | SignIn::Local(
                        super::local::Route::Login
                            | super::local::Route::Enroll
                            | super::local::Route::Passkey(super::local::Passkey::Authenticate)
                    )
            )
        )
    }

    const fn opds(&self) -> bool {
        matches!(self, Self::Library(Library::Opds(_)))
    }
}

impl Devices {
    const fn paired(&self) -> bool {
        match self {
            Self::PairingCreate
            | Self::PairingReview
            | Self::PairingApprove(_)
            | Self::PairingCancel(_)
            | Self::PairingExchange(_) => true,
            Self::DisplayCurrent | Self::DisplayDisconnect | Self::List | Self::Revoke(_) => false,
        }
    }
}

impl<S: Services> Api<S> {
    pub(super) fn bucket(&self, route: &Route) -> Option<&limit::Bucket> {
        if route.paired() {
            Some(&self.pairing)
        } else if route.oidc() {
            Some(&self.oidc_limit)
        } else if matches!(
            route,
            Route::SignIn(SignIn::Local(
                super::local::Route::Login
                    | super::local::Route::Enroll
                    | super::local::Route::Finish
                    | super::local::Route::Recover
                    | super::local::Route::Passkey(_)
            ))
        ) {
            Some(&self.sign_in)
        } else if matches!(route, Route::AdminAccess(action) if action.proves())
            || matches!(route, Route::NewPassword | Route::SignedIn(signed_in::Route::EndOthers))
        {
            Some(&self.admin_access)
        } else if route.opds() {
            Some(&self.reading_apps)
        } else if route.mcp() {
            Some(&self.agents)
        } else {
            None
        }
    }

    pub(super) fn route(&self, method: &Method, path: &str) -> Option<Route> {
        let local = path.strip_prefix(self.base.as_str())?;
        if local.starts_with("/opds") {
            return opds::route(method, local).map(|route| Route::Library(Library::Opds(route)));
        }
        if let Some(route) = mcp::route(method, local) {
            return Some(Route::Linked(Linked::Mcp(route)));
        }
        let local = local.strip_prefix("/api/v2/")?;
        if let Some(route) = plugins::route(method, local) {
            return Some(Route::Linked(Linked::Plugins(route)));
        }
        if let Some(route) = marketplace::route(method, local) {
            return Some(Route::Linked(Linked::Marketplace(route)));
        }
        if let Some(route) = fixed(method, local) {
            return Some(route);
        }
        if *method == Method::POST
            && let Some(route) = agent_access::route(local)
        {
            return Some(Route::AgentAccess(route));
        }
        if let Some(route) = signed_in::route(method, local) {
            return Some(Route::SignedIn(route));
        }
        if let Some(route) = admin_access::route(method, local) {
            return Some(Route::AdminAccess(route));
        }
        match identified(method, local).or_else(|| administered(method, local)) {
            Found::Route(route) => Some(route),
            Found::Refused => None,
            Found::Elsewhere => served(method, local),
        }
    }
}

enum Found {
    Route(Route),
    Refused,
    Elsewhere,
}

impl Found {
    fn of(route: Option<Route>) -> Self {
        route.map_or(Self::Refused, Self::Route)
    }

    fn or_else(self, next: impl FnOnce() -> Self) -> Self {
        match self {
            Self::Elsewhere => next(),
            found @ (Self::Route(_) | Self::Refused) => found,
        }
    }
}

fn fixed(method: &Method, local: &str) -> Option<Route> {
    Some(match (method, local) {
        (&Method::GET, "setup/status") => Route::Setup(Setup::Status),
        (&Method::POST, "setup/claim") => Route::Setup(Setup::Claim),
        (&Method::GET, "me") => Route::Setup(Setup::Me),
        (&Method::POST, "me/password") => Route::NewPassword,
        (&Method::POST, "auth/logout") => Route::Setup(Setup::Logout),
        (&Method::GET, "capabilities") => Route::Setup(Setup::Capabilities),
        (&Method::POST, "pairings") => Route::Devices(Devices::PairingCreate),
        (&Method::POST, "pairings/review") => Route::Devices(Devices::PairingReview),
        (&Method::GET, "display") => Route::Devices(Devices::DisplayCurrent),
        (&Method::DELETE, "display") => Route::Devices(Devices::DisplayDisconnect),
        (&Method::GET, "devices") => Route::Devices(Devices::List),
        (&Method::GET, "admin/keys") => Route::Keys(Keys::Admin),
        (&Method::POST, "admin/account-invitations") => Route::SignIn(SignIn::Local(super::local::Route::Invite)),
        (&Method::POST, "auth/passkeys/register") => Route::SignIn(SignIn::Local(super::local::Route::Passkey(
            super::local::Passkey::Register,
        ))),
        (&Method::POST, "auth/passkeys/save") => {
            Route::SignIn(SignIn::Local(super::local::Route::Passkey(super::local::Passkey::Save)))
        }
        (&Method::POST, "auth/passkeys/challenge") => Route::SignIn(SignIn::Local(super::local::Route::Passkey(
            super::local::Passkey::Challenge,
        ))),
        (&Method::POST, "auth/passkeys/authenticate") => Route::SignIn(SignIn::Local(super::local::Route::Passkey(
            super::local::Passkey::Authenticate,
        ))),
        (&Method::POST, "auth/passkeys/clear") => Route::SignIn(SignIn::Local(super::local::Route::Passkey(
            super::local::Passkey::Clear,
        ))),
        (&Method::POST, "auth/enroll") => Route::SignIn(SignIn::Local(super::local::Route::Enroll)),
        (&Method::POST, "auth/wordperch") => Route::SignIn(SignIn::Local(super::local::Route::Login)),
        (&Method::POST, "auth/recover") => Route::SignIn(SignIn::Local(super::local::Route::Recover)),
        (&Method::POST, "auth/logout-all") => Route::SignIn(SignIn::Local(super::local::Route::Revoke)),
        (&Method::POST, "me/account") => Route::SignIn(SignIn::Local(super::local::Route::Finish)),
        (&Method::POST, "auth/kavita") => Route::Setup(Setup::LibrarySignIn),
        (&Method::POST, "admin/reader-invitations") | (&Method::PUT, "admin/sign-in/password") => {
            Route::Setup(Setup::Retired)
        }
        (&Method::GET, "admin/setup") => Route::Setup(Setup::Progress),
        (&Method::POST, "admin/setup") => Route::Setup(Setup::Change),
        (&Method::POST, "admin/keys") => Route::Keys(Keys::AdminCreate),
        (&Method::POST, "me/keys") => Route::Keys(Keys::ReaderCreate),
        (&Method::GET, "auth/oidc/start") => Route::SignIn(SignIn::OidcStart),
        (&Method::GET, "auth/oidc/callback") => Route::SignIn(SignIn::OidcCallback),
        (&Method::POST, "auth/oidc/backchannel-logout") => Route::SignIn(SignIn::OidcLogout),
        (&Method::GET, "me/sign-in") => Route::SignIn(SignIn::Mine),
        (&Method::DELETE, "me/sign-in/oidc") => Route::SignIn(SignIn::MyOidcUnlink),
        (&Method::GET, "admin/sign-in") => Route::SignIn(SignIn::Admin),
        (&Method::PUT, "admin/sign-in") => Route::SignIn(SignIn::AdminSave),
        (&Method::DELETE, "admin/sign-in") => Route::SignIn(SignIn::AdminRemove),
        (&Method::PUT, "admin/sign-in/groups") => Route::SignIn(SignIn::AdminGroups),
        (&Method::GET, "auth/methods") => Route::SignIn(SignIn::Methods),
        _ => return None,
    })
}

fn identified(method: &Method, local: &str) -> Found {
    if *method == Method::DELETE {
        if let Some(id) = local.strip_prefix("admin/keys/") {
            return Found::of(segment(id).map(|id| Route::Keys(Keys::AdminRevoke(id))));
        }
        if let Some(id) = local.strip_prefix("me/keys/") {
            return Found::of(segment(id).map(|id| Route::Keys(Keys::ReaderRevoke(id))));
        }
    }
    if *method == Method::POST
        && let Some(pairing) = local.strip_prefix("pairings/")
    {
        return Found::of(paired(pairing));
    }
    if *method == Method::DELETE
        && let Some(id) = local.strip_prefix("devices/")
    {
        return Found::of(segment(id).map(|id| Route::Devices(Devices::Revoke(id))));
    }
    Found::Elsewhere
}

fn paired(pairing: &str) -> Option<Route> {
    let (id, action) = pairing.split_once('/')?;
    let id = segment(id)?;
    Some(Route::Devices(match action {
        "approve" => Devices::PairingApprove(id),
        "cancel" => Devices::PairingCancel(id),
        "exchange" => Devices::PairingExchange(id),
        _ => return None,
    }))
}

fn administered(method: &Method, local: &str) -> Found {
    if *method == Method::POST && local.starts_with("admin/library") && !local.starts_with("admin/libraries") {
        return Found::of(library_setup::route(local).map(|route| Route::Library(Library::Setup(route))));
    }
    if local.starts_with("admin/works/")
        || local.starts_with("admin/authors/")
        || local.starts_with("admin/sources")
        || local.starts_with("admin/tidy")
        || local.starts_with("admin/audiobooks/")
        || local.starts_with("admin/libraries")
    {
        return Found::of(owner::route(method, local).map(|route| Route::Library(Library::Owner(route))));
    }
    if local.starts_with("admin/shared-books/") {
        return Found::of(
            adding::shared::route(method, local).map(|route| Route::Library(Library::SharedBooks(route))),
        );
    }
    if local.starts_with("me/added-books") {
        return Found::of(adding::route(method, local).map(|route| Route::Library(Library::Adding(route))));
    }
    if local.starts_with("me/push/") {
        return Found::of(push::route(method, local).map(|route| Route::Linked(Linked::Push(route))));
    }
    if matches!(local.strip_prefix("display/").unwrap_or(local).strip_prefix("me/notebook"), Some(rest) if rest.is_empty() || rest.starts_with('/'))
    {
        return Found::of(note_pages::route(method, local).map(|route| Route::Linked(Linked::NotePages(route))));
    }
    if local.starts_with("me/automations") {
        return Found::of(automations::route(method, local).map(|route| Route::Linked(Linked::Automations(route))));
    }
    if *method == Method::PUT && local.starts_with("admin/readers/") && local.ends_with("/sign-in") {
        return Found::Route(Route::Setup(Setup::Retired));
    }
    if let Some(route) = readers::route(method, local) {
        return Found::Route(Route::Library(Library::Readers(route)));
    }
    if local.starts_with("admin/jobs") || local == "jobs" || local == "display/jobs" {
        return Found::of(jobs::route(method, local).map(|route| Route::Library(Library::Jobs(route))));
    }
    if local.starts_with("admin/backup-storage") {
        return Found::of(copies::route(method, local).map(|route| Route::Linked(Linked::Copies(route))));
    }
    if local.starts_with("admin/backups") {
        return Found::of(backups::route(method, local).map(|route| Route::Linked(Linked::Backups(route))));
    }
    if ["admin/", "me/", "display/me/"].iter().any(|owner| {
        local
            .strip_prefix(owner)
            .is_some_and(|rest| rest.starts_with("diagnostics"))
    }) {
        return Found::of(diagnostics::route(method, local).map(|route| Route::Linked(Linked::Diagnostics(route))));
    }
    if local == "admin/glance" {
        return Found::of(glance::route(method, local).map(|route| Route::Linked(Linked::Glance(route))));
    }
    if local.starts_with("admin/alerts") {
        return Found::of(alerts::route(method, local).map(|route| Route::Linked(Linked::Alerts(route))));
    }
    if local == "admin/server-address" {
        return Found::of(address::route(method, local).map(|route| Route::Linked(Linked::Address(route))));
    }
    if local.starts_with("admin/server-update") {
        return Found::of(updates::route(method, local).map(|route| Route::Linked(Linked::Update(route))));
    }
    if local.starts_with("admin/agent-runtime") {
        return Found::of(agents::route(method, local).map(|route| Route::Linked(Linked::Agents(route))));
    }
    Found::Elsewhere
}

fn served(method: &Method, local: &str) -> Option<Route> {
    if let Some(route) = study::route(method, local) {
        return Some(Route::Library(Library::Study(route)));
    }
    if let Some(route) = intelligence(method, local) {
        return Some(route);
    }
    if let Some(route) = assistant::route(method, local) {
        return Some(Route::Assisted(Assisted::Assistant(route)));
    }
    if let Some(route) = ai_settings::route(method, local) {
        return Some(Route::Assisted(Assisted::AiSettings(route)));
    }
    if let Some(route) = metadata::route(method, local) {
        return Some(Route::Library(Library::Metadata(route)));
    }
    if let Some(route) = pages(method, local) {
        return Some(route);
    }
    if let Some(route) = screen::route(method, local) {
        return Some(Route::Linked(Linked::Screen(route)));
    }
    if let Some(route) = music::route(method, local) {
        return Some(Route::Linked(Linked::Music(route)));
    }
    if let Some(route) = audiobooks::route(method, local) {
        return Some(Route::Linked(Linked::Audiobooks(route)));
    }
    if let Some(route) = speech::route(method, local) {
        return Some(Route::Linked(Linked::Speech(route)));
    }
    if local.starts_with("me/reading-apps") {
        return reading_apps::route(method, local).map(|route| Route::Library(Library::ReadingApps(route)));
    }
    reading::route(method, local)
        .map(Library::Reading)
        .or_else(|| catalog::route(method, local).map(Library::Catalog))
        .or_else(|| annotations::route(method, local).map(Library::Annotation))
        .or_else(|| books::route(method, local).map(Library::Book))
        .or_else(|| covers::route(method, local).map(Library::Cover))
        .or_else(|| account::route(method, local).map(Library::Account))
        .map(Route::Library)
}
