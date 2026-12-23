use std::sync::Arc;

use wordperch_harness_api::{Failure, Harness, VoiceSpec};

use crate::{Payer, Pending, Service, VoiceAgent};

pub trait Line: std::fmt::Debug + Send {
    fn send(&mut self, message: String) -> Pending<'_, Result<(), Failure>>;
    fn receive(&mut self) -> Pending<'_, Result<Option<String>, Failure>>;
}

pub trait Dial: std::fmt::Debug + Send + Sync {
    fn dial(&self) -> Pending<'_, Result<Box<dyn Line>, Failure>>;
}

#[derive(Debug, Clone)]
pub struct VoiceFormat {
    pub plugin: String,
    pub version: String,
    pub harness: Arc<dyn Harness>,
    pub spec: VoiceSpec,
}

#[derive(Debug, Clone)]
pub struct Plugged {
    pub id: String,
    pub plugin: String,
    pub supplier: Option<String>,
    pub name: String,
    pub destination: String,
    pub kept: Option<String>,
    pub payer: Payer,
    pub format: VoiceFormat,
    pub dial: Arc<dyn Dial>,
}

pub trait Connect {
    fn connect(service: &Service, key: Option<&str>, format: &VoiceFormat) -> Result<Arc<dyn VoiceAgent>, String>;
    fn plugged(plugin: Plugged) -> Arc<dyn VoiceAgent>;
}
