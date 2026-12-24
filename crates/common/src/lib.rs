//! Settings, logging and the production configuration check. Shared by every binary except the gates.
pub mod check;
pub mod logging;
pub mod settings;

pub use settings::{Secret, Settings};
