pub mod jwt;

use crate::identity::OidcSettings;
pub use jwt::Logout;
use jwt::Object;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure(pub &'static str);

#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    pub role: Option<&'static str>,
    pub sid: Option<String>,
    pub refresh_token: Option<String>,
    pub email: Option<String>,
    pub groups: Vec<String>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Identity(issuer={}, subject={}, role={:?})",
            self.issuer, self.subject, self.role
        )
    }
}

#[derive(Debug)]
pub enum Refresh {
    Rejected,
    Unavailable,
    Renewed {
        refresh_token: Option<String>,
        claims: Option<Object>,
    },
}

#[derive(Debug)]
pub struct Authorization {
    pub url: String,
    pub state: String,
    pub nonce: String,
    pub code_verifier: String,
}

pub trait OidcClient: std::fmt::Debug + Send + Sync + Sized + 'static {
    fn new(settings: OidcSettings) -> Self;

    fn settings(&self) -> &OidcSettings;

    fn check(&self) -> impl Future<Output = Result<(), Failure>> + Send;

    fn authorization(&self) -> impl Future<Output = Result<Authorization, Failure>> + Send;

    fn complete(
        &self,
        code: &str,
        code_verifier: &str,
        nonce: &str,
        now: impl Fn() -> i64 + Send + Sync,
    ) -> impl Future<Output = Result<Identity, Failure>> + Send;

    fn refresh(
        &self,
        token: &str,
        subject: &str,
        now: impl Fn() -> i64 + Send + Sync,
    ) -> impl Future<Output = Refresh> + Send;

    fn verify_logout(
        &self,
        token: &str,
        now: impl Fn() -> i64 + Send + Sync,
    ) -> impl Future<Output = Result<Logout, Failure>> + Send;

    fn role(&self, claims: &Object) -> Option<&'static str>;
}
