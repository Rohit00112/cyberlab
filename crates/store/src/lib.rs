//! All SQL of the platform. Each change and its audit entry are committed together.
pub mod audit;
pub mod badges;
pub mod challenges;
pub mod competitions;
pub mod db;
pub mod health;
pub mod labs;
pub mod migrate;
pub mod notifications;
pub mod paths;
pub mod recommendations;
pub mod research;
pub mod seed;
pub mod skills;
pub mod submissions;
pub mod templates;
pub mod users;
pub mod vpn;

pub use audit::Actor;
pub use db::{Db, connect};
