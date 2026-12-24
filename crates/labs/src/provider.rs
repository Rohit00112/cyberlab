//! What a lab backend must be able to do.
use async_trait::async_trait;
use serde_json::{Map, Value};
use std::fmt;

/// The text is shown to the person who started the lab.
#[derive(Debug)]
pub struct ProviderError {
    pub message: String,
    /// A machine that was created before the failure and still exists.
    pub provider_ref: Option<String>,
}

pub type Result<T, E = ProviderError> = std::result::Result<T, E>;

impl ProviderError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), provider_ref: None }
    }
    #[must_use]
    pub fn left_behind(mut self, provider_ref: &str) -> Self {
        self.provider_ref = Some(provider_ref.to_owned());
        self
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ProviderError {}

pub(crate) fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(ProviderError::new(message))
}

pub struct NewMachine<'a> {
    pub name: &'a str,
    pub image: &'a str,
    pub network: &'a str,
    pub flag_path: &'a str,
    pub flag: &'a str,
}

pub struct Created {
    pub provider_ref: String,
    /// `pending` when the machine runs but has not reported an address yet.
    pub ip: String,
}

#[async_trait]
pub trait Provider: Send + Sync {
    async fn ping(&self) -> bool;
    /// Makes sure that the network exists and is isolated.
    async fn ensure_network(&self, name: &str) -> Result<()>;
    /// Deletes an unused isolated network. Already-gone networks are not an error.
    async fn remove_network(&self, _name: &str) -> Result<()> {
        Ok(())
    }
    /// Creates and starts a machine that holds the flag.
    async fn create(&self, machine: &NewMachine<'_>) -> Result<Created>;
    async fn stop(&self, provider_ref: &str) -> Result<()>;
    /// Deletes the machine, running or not. A machine that is already gone is not an error.
    async fn remove(&self, provider_ref: &str) -> Result<()>;
    /// Details for the owner. A failed lookup is reported in the field `error`.
    async fn status(&self, provider_ref: &str) -> Map<String, Value>;
    async fn logs(&self, provider_ref: &str, tail: u32) -> String;
}

pub(crate) fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}
