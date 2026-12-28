use crate::Hosts;
use crate::Text;
use std::sync::Arc;
use wordperch_core::db::Db;
use wordperch_core::told::Told;
use wordperch_voice_api::VoiceAgent;

pub trait Accounts<D: Db, P: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
    fn voices(&self) -> impl Future<Output = Vec<Arc<dyn VoiceAgent>>> + Send;
    fn owner_voices(&self) -> Result<Vec<OwnerVoice>, D::Failure>;
    fn waiting_owner_voices(
        &self,
        reader: &str,
        owns: bool,
    ) -> impl Future<Output = Result<Vec<OwnerVoice>, D::Failure>> + Send;
    fn allow_owner_voice(&self, id: &str, reader: &str, agreed: &str) -> Result<(), D::Failure>;
    fn end_owner_voice(&self, id: &str) -> Result<(), D::Failure>;
    fn question(&self, id: &str, reader: &str, owner: bool) -> Result<Option<Asked>, D::Failure>;
    fn answer_question(
        &self,
        id: &str,
        reader: &str,
        owner: bool,
        version: &str,
        choice: bool,
    ) -> Result<(), D::Failure>;
    fn entries(&self) -> Result<Vec<Entry<D, P>>, D::Failure>;
    fn routes(&self) -> Result<Vec<Arc<P::AccountRoute>>, D::Failure>;
    fn get(&self, id: &str) -> Result<Entry<D, P>, D::Failure>;
    fn unresolved(&self, reader: &str) -> Result<Vec<Unresolved>, D::Failure>;
    fn settle(&self, reader: &str, id: &str) -> Result<(), D::Failure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub provider: String,
    pub label: String,
    pub page: Option<String>,
    pub held: bool,
    pub since: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerVoice {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub reason: String,
    pub points: Vec<String>,
    pub version: String,
    pub reader: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Waiting,
    Given(bool),
    Passed(bool),
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub version: String,
    pub vendor: String,
    pub points: Vec<String>,
    pub links: Vec<(String, String)>,
    pub label: String,
    pub about: String,
    pub reach: String,
    pub answer: Answer,
}

pub type NotForFn = Arc<dyn Fn(&str) -> Option<Told> + Send + Sync>;

pub struct Entry<D: Db, P: Hosts<D>> {
    pub id: Text,
    pub label: Text,
    pub domain: Text,
    pub connections: Arc<P::ReaderProviders>,
    pub method: &'static str,
    pub slot: Option<wordperch_accounts_api::vault::Slot>,
    pub not_for: NotForFn,
    pub harness: Option<Text>,
    pub cost: Option<Told>,
    pub data_handling: Option<Told>,
}

impl<D: Db, P: Hosts<D>> Clone for Entry<D, P> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            label: self.label.clone(),
            domain: self.domain.clone(),
            connections: Arc::clone(&self.connections),
            method: self.method,
            slot: self.slot,
            not_for: Arc::clone(&self.not_for),
            harness: self.harness.clone(),
            cost: self.cost.clone(),
            data_handling: self.data_handling.clone(),
        }
    }
}

impl<D: Db, P: Hosts<D>> std::fmt::Debug for Entry<D, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({})", self.id)
    }
}

pub type MayUseAi = Arc<dyn Fn(&str) -> bool + Send + Sync>;

pub struct Setup<'a, A> {
    pub openrouter_api: String,
    pub turns: Arc<dyn crate::turns::Turns>,
    pub earlier: Option<&'a A>,
    pub may_use_ai: MayUseAi,
}

impl<A> std::fmt::Debug for Setup<'_, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Setup")
    }
}
