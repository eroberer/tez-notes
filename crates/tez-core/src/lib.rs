//! Tez data layer.
//!
//! Owns the SQLite database and everything stored in it: notebooks, pages,
//! boards, cards, links, attachments, search and alarms. It knows nothing
//! about the UI, so the UI framework can change without touching this crate.

pub mod backup;
pub mod db;
pub mod error;
pub mod import;
pub mod lock;
pub mod model;
pub mod paths;
pub mod relocate;
pub mod seed;
pub mod store;
pub mod time;

pub use error::{Error, Result};
pub use lock::DataLock;
pub use model::*;
pub use paths::DataDirs;
pub use store::Store;
