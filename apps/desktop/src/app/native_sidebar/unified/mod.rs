//! The Unified sidebar's renderer: the Search row (header.rs, with the filter's chips while it
//! narrows the list), the session cards, the folded shelves and the Settled row. The list
//! itself is built by gx-core (`unified_sidebar/`) and installed by the store
//! (gx_store/unified_sidebar.rs).

mod cards;
mod filter_bar;
mod groups;
mod header;
mod hover;
mod list;
pub(crate) mod model;
pub(super) mod pinned_drag;
mod shelves;
pub(crate) mod status_groups;
mod threads;
