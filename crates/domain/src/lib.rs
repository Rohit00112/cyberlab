//! The rules of CyberLab. Nothing in this crate reads a clock, a socket, a file or a database.
pub mod badges;
pub mod challenges;
pub mod competitions;
pub mod content;
pub mod error;
pub mod flags;
pub mod labs;
pub mod num;
pub mod permissions;
pub mod recommend;
pub mod research;
pub mod scoring;
pub mod skills;
pub mod templates;
pub mod text;
pub mod validate;
pub mod vpn;

pub use error::{Error, Kind, Result};
pub use permissions::Permission;
pub use validate::{Validate, Violations};
