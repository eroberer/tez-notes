//! Small, dependency-free text helpers shared by the data layer and the UI.
//!
//! Everything here is pure and unit-tested, so it can be built and tested
//! without network access or a GPU.

pub mod blocks;
pub mod dates;
pub mod drop;
pub mod edit;
pub mod find;
pub mod fold;
pub mod from_html;
pub mod highlight;
pub mod html;
pub mod inline;
pub mod links;
pub mod order;

pub use blocks::{list_numbers, Block, BlockKind};
pub use drop::{classify_drop, DropAction, PageKind, TEXT_IMPORT_LIMIT};
pub use edit::{Doc, Pos};
pub use find::{find_all, find_in};
pub use fold::{cmp_tr, fold, to_lower_tr, to_upper_tr};
pub use inline::{inline_runs, InlineStyle};
pub use links::{image_markdown, image_ref, link_context, parse_wiki_links, WikiLink};
pub use order::key_between;
