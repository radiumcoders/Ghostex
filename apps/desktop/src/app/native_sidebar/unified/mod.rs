//! The Unified sidebar's renderer: the Search row (header.rs, with the filter's chips while it
//! narrows the list), the session cards, the folded shelves and the Settled row. The list
//! itself is built by gx-core (`unified_sidebar/`) and installed by the store
//! (gx_store/unified_sidebar.rs).

pub(crate) mod activity;
mod cards;
/// The cards' measures, for rows drawn like them elsewhere in the sidebar (chief.rs).
pub(in crate::app::native_sidebar) mod card_metrics {
    pub(in crate::app::native_sidebar) use super::cards::{
        CARD_GAP as GAP, CARD_LINE_GAP as LINE_GAP, CARD_META_LINE as META_LINE,
        CARD_META_TEXT as META_TEXT, CARD_PADDING_X as PADDING_X, CARD_PADDING_Y as PADDING_Y,
        CARD_RADIUS as RADIUS, CARD_TITLE_LINE as TITLE_LINE, CARD_TITLE_TEXT as TITLE_TEXT,
    };
}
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
