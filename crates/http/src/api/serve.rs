use axum::extract::Request;
use axum::response::Response;
use std::pin::Pin;
use std::sync::Arc;

use super::routes::{Assisted, Devices, Keys, Library, Linked, Route, Setup, SignIn};
use super::table::admits;
use super::{
    Api, Respelled, account, admin_access, admission, agents, ai, ai_accounts, ai_settings, alerts, annotations, ask,
    assistant, automations, backups, books, catalog, compress, copies, covers, detail, diagnostics, display, home,
    jobs, keys, library_setup, limit, marketplace, mcp, metadata, music, note_pages, oidc, opds, owner, plugins, push,
    readers, reading, reading_apps, script_keys, sessions, setup, sign_in, signed_in, speech, study, study_ops,
    updates, voice,
};
use crate::Services;

type Reply = Result<Response, Request>;

#[inline(never)]
fn built<F: Future>(make: impl FnOnce() -> F) -> Pin<Box<F>> {
    Box::pin(make())
}

impl<S: Services> Api<S> {
    async fn checked(self: &Arc<Self>, request: Request) -> Result<(Request, Option<script_keys::KeyUse>), Response> {
        let (request, key) = script_keys::check(self, request).await?;
        if crate::query::Query::of(request.uri()).is_err() {
            return Err(script_keys::logged(self, key, crate::query::refused()));
        }
        Ok((request, key))
    }

    pub(crate) async fn serve(self: &Arc<Self>, request: Request) -> Result<Response, Request> {
        let Some(route) = self.route(request.method(), request.uri().path()) else {
            return Err(request);
        };
        let (mut request, key) = match self.checked(request).await {
            Ok(checked) => checked,
            Err(refusal) => return Ok(refusal),
        };
        if request.extensions().get::<Respelled>().is_some() {
            let (parts, body) = request.into_parts();
            if let Err(refusal) = self.permitted(&parts).await {
                return Ok(script_keys::logged(self, key, refusal));
            }
            request = Request::from_parts(parts, body);
        }
        if !admits(&route, &request) {
            return Err(request);
        }
        let ready = if route.kavita_sign_in() {
            Some(admission::prepare(self).await)
        } else {
            None
        };
        let bucket = match self.bucket(&route, ready.is_some()).map(limit::Bucket::spend) {
            Some(limit::Spend::Allowed(headers)) => Some(headers),
            Some(limit::Spend::Refused(reply)) => return Ok(script_keys::logged(self, key, reply)),
            None => None,
        };
        let told = signed_in::Told::of(request.headers());
        if key.is_none() {
            signed_in::seen(self, &told).await;
        }
        let signs_in = route.signs_in();
        let shrinks = compress::readable(&route).then(|| crate::reader::accepts_gzip(request.headers()));
        let reply = self.answered(request, route, ready).await?;
        if let Some(token) = signs_in.then(|| signed_in::issued::<S>(&reply)).flatten() {
            signed_in::welcome(self, &told, token).await;
        }
        let reply = script_keys::logged(self, key, reply);
        let reply = compress::reply(reply, shrinks).await;
        Ok(match bucket {
            Some(headers) => limit::with_headers(reply, &headers),
            None => reply,
        })
    }

    async fn answered(
        self: &Arc<Self>,
        request: Request,
        route: Route,
        ready: Option<admission::Ready<S::KavitaClient>>,
    ) -> Reply {
        match route {
            Route::Setup(route) => Box::pin(self.setup(request, route, ready)).await,
            Route::Devices(route) => Ok(Box::pin(self.devices(request, route)).await),
            Route::Keys(route) => Ok(Box::pin(self.keys(request, route)).await),
            Route::SignIn(route) => Ok(Box::pin(self.sign_in(request, route)).await),
            Route::SignedIn(route) => Ok(Box::pin(signed_in::serve(self, request, route)).await),
            Route::AdminAccess(route) => Ok(Box::pin(admin_access::serve(self, request, route)).await),
            Route::Library(route) => Box::pin(self.library(request, route)).await,
            Route::Linked(route) => Box::pin(self.linked(request, route)).await,
            Route::Assisted(route) => Box::pin(self.assisted(request, route)).await,
        }
    }

    async fn setup(
        self: &Arc<Self>,
        request: Request,
        route: Setup,
        ready: Option<admission::Ready<S::KavitaClient>>,
    ) -> Reply {
        match route {
            Setup::Status => setup::status(self).await,
            Setup::Claim => Ok(setup::claim(self, request).await),
            Setup::Me => Ok(sessions::me(self, request).await),
            Setup::Logout => Ok(sessions::logout(self, request).await),
            Setup::Capabilities => Ok(sessions::capabilities(self, request).await),
            Setup::KavitaSignIn => {
                let ready = match ready {
                    Some(ready) => ready,
                    None => admission::prepare(self).await,
                };
                Ok(admission::sign_in(self, request, ready).await)
            }
            Setup::Invite => admission::invite(self, request).await,
            Setup::Progress => Ok(admission::setup_progress(self, request).await),
            Setup::Change => Ok(admission::setup_change(self, request).await),
        }
    }

    async fn devices(self: &Arc<Self>, request: Request, route: Devices) -> Response {
        match route {
            Devices::PairingCreate => display::create(self, request).await,
            Devices::PairingReview => display::review(self, request).await,
            Devices::PairingApprove(id) => display::approve(self, request, id).await,
            Devices::PairingCancel(id) => display::cancel(self, request, id).await,
            Devices::PairingExchange(id) => display::exchange(self, request, id).await,
            Devices::DisplayCurrent => display::current(self, request).await,
            Devices::DisplayDisconnect => display::disconnect(self, request).await,
            Devices::List => display::list(self, request).await,
            Devices::Revoke(id) => display::revoke(self, request, id).await,
        }
    }

    async fn keys(self: &Arc<Self>, request: Request, route: Keys) -> Response {
        match route {
            Keys::Admin => keys::admin_list(self, request).await,
            Keys::AdminCreate => keys::admin_create(self, request).await,
            Keys::AdminRevoke(id) => keys::admin_revoke(self, request, id).await,
            Keys::ReaderCreate => keys::reader_create(self, request).await,
            Keys::ReaderRevoke(id) => keys::reader_revoke(self, request, id).await,
        }
    }

    async fn sign_in(self: &Arc<Self>, request: Request, route: SignIn) -> Response {
        match route {
            SignIn::Local(action) => super::local::serve(self, request, action).await,
            SignIn::OidcStart => oidc::start(self, request).await,
            SignIn::OidcCallback => oidc::callback(self, request).await,
            SignIn::OidcLogout => oidc::back_channel(self, request).await,
            SignIn::Mine => sign_in::mine(self, request).await,
            SignIn::MyOidcUnlink => sign_in::unlink(self, request).await,
            SignIn::Admin => sign_in::admin(self, request).await,
            SignIn::AdminSave => sign_in::save(self, request).await,
            SignIn::AdminRemove => sign_in::remove(self, request).await,
            SignIn::AdminPassword => sign_in::password(self, request).await,
            SignIn::AdminGroups => sign_in::groups(self, request).await,
            SignIn::Methods => sign_in::methods(self).await,
        }
    }

    async fn library(self: &Arc<Self>, request: Request, route: Library) -> Reply {
        match route {
            Library::Readers(route) => built(|| readers::serve(self, request, route)).await,
            Library::Account(route) => built(|| account::serve(self, request, route)).await,
            Library::Catalog(route) => built(|| catalog::serve(self, request, route)).await,
            Library::Annotation(route) => built(|| annotations::serve(self, request, route)).await,
            Library::Book(route) => built(|| books::serve(self, request, route)).await,
            Library::Cover(route) => built(|| covers::serve(self, request, route)).await,
            Library::BookPage(route) => built(|| detail::serve(self, request, route)).await,
            Library::Reading(route) => built(|| reading::serve(self, request, route)).await,
            Library::Owner(route) => built(|| owner::serve(self, request, route)).await,
            Library::Setup(route) => built(|| library_setup::serve(self, request, route)).await,
            Library::Jobs(route) => built(|| jobs::serve(self, request, route)).await,
            Library::Study(route) => built(|| study::serve(self, request, route)).await,
            Library::Metadata(route) => built(|| metadata::serve(self, request, route)).await,
            Library::ReadingApps(route) => built(|| reading_apps::serve(self, request, route)).await,
            Library::Opds(route) => built(|| opds::serve(self, request, route)).await,
            Library::Home(route) => built(|| home::serve(self, request, route)).await,
        }
    }

    async fn linked(self: &Arc<Self>, request: Request, route: Linked) -> Reply {
        match route {
            Linked::Mcp(route) => mcp::serve(self, request, route).await,
            Linked::Push(route) => push::serve(self, request, route).await,
            Linked::Automations(route) => automations::serve(self, request, route).await,
            Linked::Plugins(route) => plugins::serve(self, request, route).await,
            Linked::Marketplace(route) => marketplace::serve(self, request, route).await,
            Linked::Agents(route) => agents::serve(self, request, route).await,
            Linked::Speech(route) => speech::serve(self, request, route).await,
            Linked::Music(route) => Box::pin(music::serve(self, request, route)).await,
            Linked::NotePages(route) => Box::pin(note_pages::serve(self, request, route)).await,
            Linked::Backups(route) => backups::serve(self, request, route).await,
            Linked::Diagnostics(route) => diagnostics::serve(self, request, route).await,
            Linked::Copies(route) => Box::pin(copies::serve(self, request, route)).await,
            Linked::Alerts(route) => alerts::serve(self, request, route).await,
            Linked::Update(updates::Route) => updates::serve(self, request).await,
        }
    }

    async fn assisted(self: &Arc<Self>, request: Request, route: Assisted) -> Reply {
        match route {
            Assisted::Assistant(route) => assistant::serve(self, request, route).await,
            Assisted::Ai(route) => ai::serve(self, request, route).await,
            Assisted::Ask(route) => ask::serve(self, request, route).await,
            Assisted::AiAccounts(route) => ai_accounts::serve(self, request, route).await,
            Assisted::Voice(route) => voice::serve(self, request, route).await,
            Assisted::AiSettings(route) => ai_settings::serve(self, request, route).await,
            Assisted::StudyOps(route) => study_ops::serve(self, request, route).await,
        }
    }
}
