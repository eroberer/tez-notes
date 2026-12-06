//! Small, dependency-free text helpers shared by the data layer and the UI.
//!
//! Everything here is pure and unit-tested, so it can be built and tested
//! without network access or a GPU.

pub mod drop;
pub mod fold;
pub mod links;
pub mod order;

pub use drop::{classify_drop, DropAction, PageKind, TEXT_IMPORT_LIMIT};
pub use fold::{cmp_tr, fold, to_lower_tr, to_upper_tr};
pub use links::{link_context, parse_wiki_links, WikiLink};
pub use order::key_between;
