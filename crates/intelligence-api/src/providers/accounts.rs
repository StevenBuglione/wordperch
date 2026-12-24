use crate::Hosts;
use crate::providers::Text;
use std::sync::Arc;
use wordperch_core::db::Db;
use wordperch_voice_api::VoiceAgent;

pub trait Accounts<D: Db, I: Hosts<D>>: Send + Sync + Sized + std::fmt::Debug + 'static {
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
    fn entries(&self) -> Result<Vec<Entry<D, I>>, D::Failure>;
    fn routes(&self) -> Result<Vec<Arc<I::AccountRoute>>, D::Failure>;
    fn get(&self, id: &str) -> Result<Entry<D, I>, D::Failure>;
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

pub type NotForFn = Arc<dyn Fn(&str) -> Option<&'static str> + Send + Sync>;

pub struct Entry<D: Db, I: Hosts<D>> {
    pub id: Text,
    pub label: Text,
    pub domain: Text,
    pub connections: Arc<I::ReaderProviders>,
    pub method: &'static str,
    pub slot: Option<wordperch_accounts_api::vault::Slot>,
    pub not_for: NotForFn,
    pub harness: Option<Text>,
    pub cost: Option<Text>,
    pub data_handling: Option<Text>,
}

impl<D: Db, I: Hosts<D>> Clone for Entry<D, I> {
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

impl<D: Db, I: Hosts<D>> std::fmt::Debug for Entry<D, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Entry({})", self.id)
    }
}
