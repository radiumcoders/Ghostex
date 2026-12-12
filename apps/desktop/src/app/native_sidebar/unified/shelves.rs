//! The shelves: Working folded under the list; Snoozed and Parked behind
//! the Settled row at the list's foot.
//!
//! CDXC:Sidebar 2026-12-12 DECISION:
//! User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything", choosing the full T3 layout. As T3 Code's "Settled  115  ›", Snoozed and Parked are one quiet row pinned at the bottom of the list, "Settled", their count and a chevron; a click swaps the list for their rows under a "‹ Back" row, and Back brings the list back. Their own shelves keep their headers inside that view.
//!
//! CDXC:Sidebar 2026-12-12 DECISION:
//! User, later that day: "Give me a sidebar like T3 Code and the screenshot that I shared". Drafts is no shelf any more: its cards head the list with no header (list.rs). The shelves that stay (Working, while its setting is on, and Pinned under Group sessions by tags) read like the Settled row: 30pt, 13pt grey label, count and chevron, their text in line with the cards'. Supersedes the 28pt, 12pt shelf header above.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};
use gpui_component::{h_flex, v_flex};
use serde_json::Value;

use ghostex_gx_core::unified_sidebar::{
    UnifiedShelf, unified_shelf_key, unified_shelf_label as shelf_label, unified_shelf_open,
};

use super::cards::{mark_active, now_ms, repo_tile, show_last_active_time, show_project_icons};
use super::model::{UnifiedCard, UnifiedShelfView, UnifiedSidebarSnapshot};
use crate::GhostexGpuiApp;
use crate::app::helpers::chrome_color;
use crate::app::native_sidebar::appearance::SidebarAppearance;
use crate::app::native_sidebar::focus_order::SidebarStopPlace;

/// The key in `toggled_shelves` that holds the list on the settled sessions (`unified_shelf_key`
/// never makes it: shelves are keyed by their labels, and Settled is none).
const SETTLED_VIEW_KEY: &str = "Settled";

/// The Settled row's height, and a shelf header's, before the zoom.
const SETTLED_ROW_HEIGHT: f32 = 30.0;
const SHELF_HEADER_HEIGHT: f32 = 30.0;

/// Whether a top-level shelf sits behind the Settled row.
pub(super) fn is_settled(shelf: UnifiedShelf) -> bool {
    matches!(shelf, UnifiedShelf::Snoozed | UnifiedShelf::Parked)
}

/// The settled shelves of the list, and how many sessions they hold.
fn settled_shelves(unified: &UnifiedSidebarSnapshot) -> (Vec<&UnifiedShelfView>, usize) {
    let shelves: Vec<&UnifiedShelfView> = unified
        .shelves
        .iter()
        .filter(|shelf| is_settled(shelf.shelf) && !shelf.cards.is_empty())
        .collect();
    let count = shelves.iter().map(|shelf| shelf.cards.len()).sum();
    (shelves, count)
}

/// `in 12m`, `in 3h`, `in 2d`: when a snoozed session wakes.
fn wake_label(wake_at_ms: i64, now: i64) -> String {
    let minutes = ((wake_at_ms - now) / 60_000).max(1);
    match minutes {
        0..60 => format!("in {minutes}m"),
        60..1440 => format!("in {}h", minutes / 60),
        _ => format!("in {}d", minutes / 1440),
    }
}

impl GhostexGpuiApp {
    /// A shelf: its header, and its rows while open. Drafts and Working keep the full cards;
    /// Snoozed and Parked rows are one line. `project` is the repository whose group it sits in,
    /// which keeps its own open or folded state.
    pub(in crate::app::native_sidebar) fn render_native_unified_shelf(
        &self,
        shelf: &UnifiedShelfView,
        project: Option<&str>,
        hud: &Value,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let kind = shelf.shelf;
        // Drafts starts open and the rest folded, so the set holds whichever was toggled away
        // from that. A reveal opens it through the same key (gx-core `unified_sidebar/reveal.rs`).
        let key = unified_shelf_key(kind, project);
        let stop_key = key.clone();
        let open = unified_shelf_open(&self.gx_store.unified_sidebar.saved, kind, &key);
        v_flex()
            .w_full()
            .child(
                h_flex()
                    .id(format!("native-unified-shelf-{key}"))
                    .role(gpui::Role::Button)
                    .aria_label(format!("{}, {}", shelf_label(kind), shelf.cards.len()))
                    .aria_expanded(open)
                    .mx(px(3.0 * scale))
                    .h(px(SHELF_HEADER_HEIGHT * scale))
                    .px(px(super::cards::CARD_PADDING_X * scale))
                    .gap(px(6.0 * scale))
                    .rounded(px(6.0 * scale))
                    // Quiet, as the Settled row (CDXC:Sidebar 2026-12-12 at the top of this file).
                    .text_size(px(13.0 * scale))
                    .font_weight(gpui::FontWeight::NORMAL)
                    .text_color(appearance.muted)
                    .hover(|row| row.bg(appearance.hover))
                    .child(shelf_label(kind))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::LIGHT)
                            .child(shelf.cards.len().to_string()),
                    )
                    .child(div().flex_1())
                    .child(
                        gpui::svg()
                            .path(if open {
                                "titlebar/chevron-down.svg"
                            } else {
                                "titlebar/chevron-right.svg"
                            })
                            .size(px(12.0 * scale))
                            .text_color(appearance.muted),
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        let host = &mut app.gx_store.unified_sidebar;
                        if !host.saved.toggled_shelves.remove(&key) {
                            host.saved.toggled_shelves.insert(key.clone());
                        }
                        host.persist();
                        cx.notify();
                    }))
                    .map(|header| {
                        self.sidebar_focus_stop(
                            header,
                            format!("unified-shelf:{stop_key}"),
                            SidebarStopPlace::List,
                            appearance,
                            cx,
                        )
                    }),
            )
            .when(open, |column| {
                let slim_shelf = (!matches!(
                    kind,
                    UnifiedShelf::Working | UnifiedShelf::Drafts | UnifiedShelf::Pinned
                ))
                .then_some(kind);
                column.child(self.render_native_unified_card_list(
                    &shelf.cards,
                    slim_shelf,
                    hud,
                    appearance,
                    cx,
                ))
            })
            .into_any_element()
    }

    /// Whether the list shows the settled sessions now. A reveal of a settled session opens the
    /// view, and it closes itself once nothing is left in it.
    pub(super) fn unified_settled_view_open(&mut self, unified: &UnifiedSidebarSnapshot) -> bool {
        let (shelves, count) = settled_shelves(unified);
        let host = &mut self.gx_store.unified_sidebar;
        let open = host.saved.toggled_shelves.contains(SETTLED_VIEW_KEY);
        if open && count == 0 {
            host.saved.toggled_shelves.remove(SETTLED_VIEW_KEY);
            host.persist();
            return false;
        }
        let revealing = self.native_sidebar.pending_reveal.as_ref().is_some_and(|request| {
            shelves.iter().any(|shelf| {
                shelf
                    .cards
                    .iter()
                    .any(|card| card.session.session_id == request.session_id)
            })
        });
        if !open && revealing {
            let host = &mut self.gx_store.unified_sidebar;
            host.saved.toggled_shelves.insert(SETTLED_VIEW_KEY.to_string());
            host.persist();
            return true;
        }
        open
    }

    /// Whether the list shows the settled sessions, as last drawn.
    pub(in crate::app::native_sidebar) fn unified_settled_view_shown(&self) -> bool {
        self.gx_store
            .unified_sidebar
            .saved
            .toggled_shelves
            .contains(SETTLED_VIEW_KEY)
    }

    /// Shows the settled sessions in the list's place (`open`), or the list again.
    fn set_unified_settled_view(&mut self, open: bool, cx: &mut gpui::Context<Self>) {
        let host = &mut self.gx_store.unified_sidebar;
        let changed = if open {
            host.saved.toggled_shelves.insert(SETTLED_VIEW_KEY.to_string())
        } else {
            host.saved.toggled_shelves.remove(SETTLED_VIEW_KEY)
        };
        if changed {
            host.persist();
            self.native_sidebar.scroll.set_offset(gpui::Point::default());
            cx.notify();
        }
    }

    /// The Settled row at the list's foot: "Settled", the count and a chevron. Nothing while the
    /// list shows them or there are none.
    pub(in crate::app::native_sidebar) fn render_native_unified_settled_row(
        &self,
        unified: &UnifiedSidebarSnapshot,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> Option<AnyElement> {
        let (_, count) = settled_shelves(unified);
        if count == 0 || self.unified_settled_view_shown() {
            return None;
        }
        let scale = appearance.scale;
        let insets = self.native_sidebar_side_insets(scale);
        let row = h_flex()
            .id("native-unified-settled")
            .role(gpui::Role::Button)
            .aria_label(format!("Settled, {count}"))
            .h(px(SETTLED_ROW_HEIGHT * scale))
            .px(px(super::cards::CARD_PADDING_X * scale))
            .gap(px(6.0 * scale))
            .rounded(px(6.0 * scale))
            .cursor_default()
            .text_size(px(13.0 * scale))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(appearance.muted)
            .hover(|row| row.bg(appearance.hover))
            .child(div().flex_1().child(ghostex_i18n::tr("Settled")))
            .child(div().font_weight(gpui::FontWeight::LIGHT).child(count.to_string()))
            .child(
                gpui::svg()
                    .path("titlebar/chevron-right.svg")
                    .size(px(12.0 * scale))
                    .text_color(appearance.muted),
            )
            .on_click(cx.listener(|app, _, _, cx| {
                cx.stop_propagation();
                app.set_unified_settled_view(true, cx);
            }));
        let row = self.sidebar_focus_stop(
            row,
            "unified-settled",
            SidebarStopPlace::Fixed,
            appearance,
            cx,
        );
        Some(
            div()
                .w_full()
                .flex_shrink_0()
                .pl(px(insets.left))
                .pr(px(insets.right))
                .pt(px(2.0 * scale))
                .child(row)
                .into_any_element(),
        )
    }

    /// The list while it shows the settled sessions: "‹ Back", then each settled shelf with its
    /// header.
    pub(super) fn render_native_unified_settled_view(
        &self,
        unified: &UnifiedSidebarSnapshot,
        hud: &Value,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let (shelves, _) = settled_shelves(unified);
        let back = h_flex()
            .id("native-unified-settled-back")
            .role(gpui::Role::Button)
            .aria_label("Back to the list")
            .mx(px(3.0 * scale))
            .h(px(SHELF_HEADER_HEIGHT * scale))
            .px(px(6.0 * scale))
            .gap(px(4.0 * scale))
            .rounded(px(6.0 * scale))
            .cursor_default()
            .text_size(px(13.0 * scale))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(appearance.muted)
            .hover(|row| row.bg(appearance.hover))
            .child(
                gpui::svg()
                    .path("titlebar/chevron-left.svg")
                    .size(px(12.0 * scale))
                    .text_color(appearance.muted),
            )
            .child(ghostex_i18n::tr("Back"))
            .on_click(cx.listener(|app, _, _, cx| {
                cx.stop_propagation();
                app.set_unified_settled_view(false, cx);
            }));
        let back = self.sidebar_focus_stop(
            back,
            "unified-settled-back",
            SidebarStopPlace::List,
            appearance,
            cx,
        );
        v_flex()
            .w_full()
            .child(back)
            .children(shelves.into_iter().map(|shelf| {
                // Each settled shelf open under a quiet label: the view is there to show them.
                v_flex()
                    .w_full()
                    .child(
                        h_flex()
                            .mx(px(3.0 * scale))
                            .h(px(SHELF_HEADER_HEIGHT * scale))
                            .px(px(8.0 * scale))
                            .gap(px(6.0 * scale))
                            .text_size(px(12.0 * scale))
                            .text_color(appearance.muted)
                            .child(shelf_label(shelf.shelf))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::LIGHT)
                                    .child(shelf.cards.len().to_string()),
                            ),
                    )
                    .child(self.render_native_unified_card_list(
                        &shelf.cards,
                        Some(shelf.shelf),
                        hud,
                        appearance,
                        cx,
                    ))
            }))
            .into_any_element()
    }

    /// One line: the greyed project tile, the title, and when it wakes or was last active.
    pub(super) fn render_native_unified_slim_row(
        &self,
        card: &UnifiedCard,
        shelf: UnifiedShelf,
        hud: &Value,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let now = now_ms();
        let wake = (shelf == UnifiedShelf::Snoozed)
            .then_some(card.row.timing.snoozed_until_ms)
            .flatten();
        let (focused, _) = self.gx_store_sidebar_row_focus(
            &card.session.session_id,
            false,
            card.session.is_focused,
            card.session.is_visible,
        );
        let focused = focused || card.crew.as_ref().is_some_and(|crew| crew.contains_active);
        let hovered =
            self.native_sidebar.hovered_session.as_deref() == Some(&card.session.session_id);
        let action = hovered
            .then(|| self.render_unified_shelf_row_action(card, shelf, appearance, cx))
            .flatten();
        let trailing = match wake {
            Some(wake_at) => h_flex()
                .flex_shrink_0()
                .gap(px(4.0 * scale))
                .text_size(px(12.5 * scale))
                .text_color(chrome_color(0x95d7f6, 0x2f8fd0))
                .child(
                    gpui::svg()
                        .path("titlebar/alarm.svg")
                        .size(px(13.0 * scale))
                        .text_color(chrome_color(0x95d7f6, 0x2f8fd0)),
                )
                .child(wake_label(wake_at, now))
                .into_any_element(),
            None => div()
                .flex_shrink_0()
                .text_size(px(12.0 * scale))
                .text_color(appearance.muted)
                .child(
                    card.row
                        .last_interaction_label(now.max(0) as u64)
                        .filter(|_| show_last_active_time(hud))
                        .unwrap_or_default(),
                )
                .into_any_element(),
        };
        let row = h_flex()
            .id(format!("native-unified-slim-{}", card.session.session_id))
            .role(gpui::Role::TreeItem)
            .aria_label(card.session.title().to_owned())
            .aria_selected(focused)
            .h(px(34.0 * scale))
            .px(px(super::cards::CARD_PADDING_X * scale))
            .gap(px(8.0 * scale))
            .rounded(px(super::cards::CARD_RADIUS * scale))
            .relative()
            .when(!focused, |row| {
                row.hover(|row| row.bg(appearance.session_hover))
            })
            // A coordinator's hat first, which folds its threads as on a card.
            .when(
                crate::app::native_sidebar::threads::is_coordinator(&card.session),
                |row| {
                    row.child(self.render_native_session_identity(
                        &card.session,
                        crate::app::native_sidebar::icons::session_icon(
                            &card.session,
                            hud,
                            appearance,
                            false,
                            hovered,
                        ),
                        hovered,
                        appearance,
                        cx,
                    ))
                },
            )
            .child(repo_tile(card, appearance, show_project_icons(hud), true))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .opacity(0.8)
                    .child(card.session.title().to_owned()),
            )
            .children(self.render_unified_crew_count(&card.session, appearance, cx))
            .children(super::threads::folded_slot(card, appearance).filter(|_| action.is_none()))
            .child(action.unwrap_or(trailing))
            .when(focused, |row| mark_active(row, appearance.session_selected));
        // The first thread's tree line rises to the hat, centred in the 34px row.
        let hat = crate::app::native_sidebar::threads::TreeAnchor { icon_to_top: 17.0 };
        let threads = self.render_unified_thread_lines(card, hat, hud, appearance, cx);
        div()
            .w_full()
            .pb(px(1.0 * scale))
            .px(px(3.0 * scale))
            .child(self.unified_row_interactions(row, card, appearance, cx))
            .children(threads)
            .into_any_element()
    }
}
