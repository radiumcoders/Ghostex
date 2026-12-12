//! The rail: the pinnable icons, drawn since 2026-12-12 as small buttons in the sidebar's bottom
//! row (render.rs; the column at the window's left edge is gone). The rules (items, default pins,
//! pin and move) are gx-core's `sidebar_rail`; this draws them and runs them. Per-concern files;
//! this barrel stays thin. The web build compiles the same files and supplies its own `host`.
//!
//! SEE-ALSO: packages/gx-core/src/sidebar_rail.rs (the decision), native_sidebar/usage.rs (where the
//! row sits), native_sidebar/navigation.rs (Toggle sidebar), claude_web/place.rs (`TakeoverPage`).

#[cfg(not(ghostex_web))]
mod host;
mod menu;
mod model;
mod render;

pub(crate) use model::*;
#[cfg(not(ghostex_web))]
pub(crate) use render::window_lights_tab;
