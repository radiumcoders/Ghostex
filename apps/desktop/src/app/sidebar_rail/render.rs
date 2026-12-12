//! Drawing the rail's buttons in the sidebar's bottom row: the gear and Usage while pinned, the
//! pinned icons, a gap that takes drops, the account usage switch and ⋯.
//!
//! CDXC:Sidebar 2026-12-12 DECISION:
//! User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything", choosing the full T3 layout ("every feature stays reachable but extra buttons move into one '+' or '…' menu"). The rail's column at the window's left edge is gone: its pins are small buttons (26pt, 15pt glyphs, 2pt apart) in a 32pt row at the bottom of the sidebar, under the account usage tiles, with the rail's ⋯ (every item, links, pins and separators, as before) at the row's right end. They keep their clicks, right-click menus, dragging to reorder and hotkey tooltips; their menus are sidebar menus hung from the row. Toggle sidebar moves to the sidebar's top row (native_sidebar/navigation.rs), and while the sidebar is hidden the work area's header draws it. Supersedes CDXC:Sidebar 2026-11-21 (the 52pt column, its measures, Toggle sidebar in its top slot, the divider beside the docked sidebar, the hover reveal from its halves), CDXC:Sidebar 2026-11-25 WHY (the rail drawing its own menus beside its icons) and CDXC:Sidebar 2026-12-07 (the macOS lights in its top slot).

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use gpui_component::ElementExt as _;
use gpui_component::h_flex;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::tooltip::ManagedTooltipPlacement;

use ghostex_gx_core::sidebar_rail::{
    RAIL_FOOT_ITEM, RAIL_USAGE_ITEM, RailSection, is_rail_foot_item, rail_item,
};

use super::model::*;
use crate::GhostexGpuiApp;
use crate::app::helpers::*;
use crate::app::native_sidebar::appearance::SidebarAppearance;

/// The bottom row's measures, before the sidebar's zoom.
const FOOTER_HEIGHT: f32 = 32.0;
const FOOTER_BUTTON: f32 = 26.0;
const FOOTER_BUTTON_RADIUS: f32 = 6.0;
const FOOTER_ICON: f32 = 15.0;
/// Between two buttons: the width of the drop line a drag shows there.
const FOOTER_GAP: f32 = 2.0;
const RAIL_DROP_LINE_COLOR: u32 = 0x60a5fa;

impl Render for RailDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match &self.artwork {
            RailDragArtwork::Button(face) => div()
                .size(px(RAIL_BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RAIL_BUTTON_RADIUS))
                .bg(self.fill)
                .border_1()
                .border_color(self.border)
                .child(rail_button_artwork(face, self.color, 1.0))
                .into_any_element(),
            RailDragArtwork::Separator => div()
                .w(px(18.0))
                .h(px(RAIL_BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .bg(self.fill)
                .border_1()
                .border_color(self.border)
                .child(div().w(px(1.5)).h(px(22.0)).rounded_full().bg(self.color))
                .into_any_element(),
        }
    }
}

/// A button's artwork: its image (a link's site icon) or its outline icon, `scale` times its
/// size in the rail's 20pt box.
fn rail_button_artwork(face: &RailButtonFace, color: Hsla, scale: f32) -> AnyElement {
    match &face.image {
        Some(image) => gpui::img(image.clone())
            .size(px(16.0 * scale))
            .rounded(px(3.0 * scale))
            .into_any_element(),
        None => gpui::svg()
            .size(px(face.icon_size * scale))
            .path(face.icon.clone())
            .text_color(color)
            .into_any_element(),
    }
}

/// The face of rail item `key`.
fn rail_item_face(key: &'static str) -> RailButtonFace {
    RailButtonFace {
        label: rail_item(key).map_or(key, |item| item.label).to_string(),
        icon: gpui::SharedString::new_static(rail_item_icon(key)),
        icon_size: rail_item_icon_size(key),
        image: None,
    }
}

/// The rail-coloured tab under the macOS lights, for a surface whose top-left corner is at window
/// (`left`, `top`) and steps around them: the work area card with the sidebar hidden
/// (`work_area_card_notch`) and the floating panels that join the rail (`floating_reveal_lights_tab`).
/// One shape for both, so the panel's step lands exactly on the card's: it ends
/// `mac_lights_tab_right` in from the window's left, at the header's bottom.
#[cfg(not(ghostex_web))]
pub(crate) fn window_lights_tab(left: f32, top: f32) -> crate::app::element::WorkAreaCardNotch {
    crate::app::element::WorkAreaCardNotch {
        width: crate::app::helpers::mac_lights_tab_right() - left,
        height: WORK_AREA_FRAME_MARGIN + crate::app::consts::WORKAREA_HEADER_HEIGHT - top,
    }
}

/// Wraps a bottom-row entry (pinned icon, separator, or ⋯) in a drop slot whose left edge draws a
/// plain straight upright line while a dragged pin hovers over it: the pin lands before it.
///
/// CDXC:Sidebar 2026-11-22 DECISION:
/// User: the curved drop-position line (from `border_t_2` on a rounded rail button) looked wrong;
/// use a plain straight line between icons (and separators), matching the sidebar's
/// drag-reorder line (`native_sidebar/drag.rs::drop_line`). Upright since the pins moved into the
/// bottom row (CDXC:Sidebar 2026-12-12 at the top of this file).
fn rail_drop_slot(
    child: AnyElement,
    drop_target: Option<RailDropTarget>,
    scale: f32,
    cx: &mut Context<GhostexGpuiApp>,
) -> AnyElement {
    let slot = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .border_l(px(FOOTER_GAP * scale))
        .border_color(gpui::transparent_black())
        .child(child);
    let Some(target) = drop_target.filter(|_| !cfg!(ghostex_web)) else {
        return slot.into_any_element();
    };
    slot.drag_over::<DraggedRailItem>(|style, _, _, _| {
        style.border_color(gpui::rgb(RAIL_DROP_LINE_COLOR))
    })
    .on_drop(
        cx.listener(move |app, dragged: &DraggedRailItem, _window, cx| {
            app.move_sidebar_rail_pin(&dragged.key, target, cx);
        }),
    )
    .into_any_element()
}

/// How one button is drawn.
#[derive(Clone, Copy)]
struct RailButtonLook {
    on: bool,
    temporary: bool,
}

impl GhostexGpuiApp {
    /// The rail's width in this window: none since the rail's buttons moved into the sidebar's
    /// bottom row (CDXC:Sidebar 2026-12-12 at the top of this file).
    pub(crate) fn sidebar_rail_width(&self) -> f32 {
        RAIL_WIDTH
    }

    /// macOS, the sidebar hidden, outside full screen: the step the work area card's top-left corner
    /// takes around the traffic lights in the rail's top slot, the rail's glass reaching into it as a
    /// tab (CDXC:Titlebar 2026-12-07 DECISION in app/element/work_area_frame.rs). Since 2026-12-12 the
    /// lights are never in the rail (`window_lights_in_rail`), so there is no step. It runs from the
    /// rail's edge to just short of the header's first button (`sidebar_toggle_leading_x`) and down
    /// the header's height, so the lights sit in its middle.
    ///
    /// While the sidebar slides open the card moves right from the rail's edge, and the step stays,
    /// narrowed by as much, so its edge keeps its window x and the green light never sits on the
    /// card; it is gone once the card's edge passes it. Closing, the card draws no step until the
    /// sidebar is fully hidden (root.rs), as before.
    #[cfg(not(ghostex_web))]
    pub(crate) fn work_area_card_notch(&self) -> Option<crate::app::element::WorkAreaCardNotch> {
        if !self.window_lights_in_rail() {
            return None;
        }
        let full = self.work_area_card_notch_full_width();
        let width = if self.sidebar_layout_collapsed() {
            full
        } else {
            let frame = self.panel_motion.sidebar.frame();
            if !(frame.animating && frame.opening) {
                return None;
            }
            // The card's edge this frame: past the sliding sidebar and its divider, and the
            // frame's gutter beside it (`work_area_frame_left_gutter`).
            full - frame.extent - self.work_area_frame_left_gutter(true)
        };
        // Narrower than the card's border it has nothing to step around (the header's band
        // spacer takes the border off it, render/workarea_header/band.rs).
        (width > WORK_AREA_FRAME_BORDER).then(|| crate::app::element::WorkAreaCardNotch {
            width,
            ..window_lights_tab(self.sidebar_rail_width(), WORK_AREA_FRAME_MARGIN)
        })
    }

    /// The step's width with the sidebar hidden, from the rail's edge.
    #[cfg(not(ghostex_web))]
    pub(crate) fn work_area_card_notch_full_width(&self) -> f32 {
        window_lights_tab(self.sidebar_rail_width(), WORK_AREA_FRAME_MARGIN).width
    }

    /// The work area frame's gutter left of the card: the frame's gutter, less the divider's 1pt
    /// that counts toward it while the sidebar is in the row. With the sidebar hidden the card keeps
    /// the whole gutter from the window's edge, as on its other sides: there is no rail beside it
    /// any more (CDXC:Sidebar 2026-12-12 at the top of this file).
    pub(crate) fn work_area_frame_left_gutter(&self, sidebar_in_row: bool) -> f32 {
        use crate::app::consts::SIDEBAR_DIVIDER_WIDTH;
        if sidebar_in_row {
            WORK_AREA_FRAME_MARGIN - SIDEBAR_DIVIDER_WIDTH
        } else {
            WORK_AREA_FRAME_MARGIN
        }
    }

    /// The docked Unified sidebar shows Main Hub's row at the top of its list
    /// (native_sidebar/chief.rs), so the bottom row leaves out its own Main Hub button then.
    ///
    /// CDXC:Sidebar 2026-11-21 DECISION:
    /// User (main-hub-rail page): hide the rail's Main Hub button in the Unified sidebar only, where the fixed Chief of Staff row already shows above the list. The Project sidebar keeps it, and so does a hidden or floating sidebar: there it is the only one-click way to Chief of Staff (it carries no status dot since 2026-11-27, host.rs). Only the rail button goes; the ⋯ menu still lists Main Hub with its pin.
    pub(super) fn sidebar_rail_main_hub_in_sidebar(&self) -> bool {
        !self.sidebar_layout_collapsed()
            && self.native_sidebar.unified.is_some()
            && self
                .native_sidebar
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| {
                    crate::app::native_sidebar::chief_row_view::chief_row_shown(
                        snapshot.bots_mode || snapshot.gbots_mode,
                    )
                })
    }

    /// A menu of the bottom row's (⋯, a pinned icon's, a separator's, empty space's): a sidebar
    /// menu hung from the row (above it, as there is no room below), lined up with `button`, or
    /// at the pointer without one.
    pub(super) fn show_sidebar_rail_menu(
        &self,
        menu: &serde_json::Value,
        button: Option<gpui::Bounds<gpui::Pixels>>,
        pointer: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        self.show_sidebar_footer_menu(menu, button, pointer, None, window, cx);
    }

    /// The same, toggled by the button `trigger` when given (with the press that opened it).
    pub(super) fn show_sidebar_footer_menu(
        &self,
        menu: &serde_json::Value,
        button: Option<gpui::Bounds<gpui::Pixels>>,
        pointer: gpui::Point<gpui::Pixels>,
        trigger: Option<(&str, Option<gpui::Point<gpui::Pixels>>)>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        use crate::app::native_sidebar::menus::SidebarMenuOpener;
        let scale = self
            .native_sidebar
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.hud.get("agentManagerZoomPercent"))
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(100.0) as f32
            / 100.0;
        let point = gpui::Bounds {
            origin: pointer,
            size: gpui::size(px(0.0), px(0.0)),
        };
        let owner = self.sidebar_rail.footer.get().or(button).unwrap_or(point);
        let opener = SidebarMenuOpener::below(owner);
        let opener = match button {
            Some(button) => opener.from_button(button),
            None => opener.at_pointer(pointer),
        };
        let opener = match trigger {
            Some((trigger, press)) => opener.toggled_by(trigger, press),
            None => opener,
        };
        Self::show_native_sidebar_menu_from(menu, opener, scale, window, cx);
    }

    /// One section's pinned entries (separators, links, built-in rail items) in order, each in a
    /// drop slot targeting its exact `(section, index)`.
    fn render_sidebar_rail_section_entries(
        &self,
        section: RailSection,
        keys: &[String],
        main_hub_in_sidebar: bool,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let on_rail = |key: &str| !(main_hub_in_sidebar && key == "mainHub");
        let mut entries = Vec::new();
        for (index, key) in keys.iter().enumerate() {
            let target = RailDropTarget { section, index };
            // A rail separator (`sep:<id>`): non-clickable thin line, draggable, right-click menu.
            if ghostex_gx_core::sidebar_rail::is_rail_separator_key(key) {
                entries.push(self.render_sidebar_rail_separator(
                    key.clone(),
                    target,
                    appearance,
                    cx,
                ));
                continue;
            }
            // A pinned link (`link:<id>`): its chosen app icon or site icon, its name, its page.
            if let Some(link) = self.sidebar_rail_link_pin(key) {
                let face = RailButtonFace {
                    label: link.label,
                    icon: link
                        .icon
                        .unwrap_or_else(|| gpui::SharedString::new_static("titlebar/world.svg")),
                    icon_size: RAIL_ICON,
                    image: link.image,
                };
                entries.push(self.render_sidebar_rail_button(
                    key.clone(),
                    face,
                    RailButtonLook {
                        on: link.showing,
                        temporary: false,
                    },
                    Some(target),
                    appearance,
                    cx,
                ));
                continue;
            }
            // A pinned extension view (`ext:<id>`): its icon and title, its view in the side
            // panel. Not drawn while the extension is off or its view can't open here.
            if ghostex_gx_core::sidebar_rail::rail_extension_pin_id(key).is_some() {
                let Some(view) = self.sidebar_rail_extension_pin(key) else {
                    continue;
                };
                let face = RailButtonFace {
                    label: view.title,
                    icon: gpui::SharedString::new_static("titlebar/puzzle.svg"),
                    icon_size: RAIL_ICON,
                    image: view.image,
                };
                entries.push(self.render_sidebar_rail_button(
                    key.clone(),
                    face,
                    RailButtonLook {
                        on: view.showing,
                        temporary: false,
                    },
                    Some(target),
                    appearance,
                    cx,
                ));
                continue;
            }
            // The gear's and Usage's pins show them at the foot, wherever they sit in the list.
            let Some(item) = rail_item(key).filter(|item| !is_rail_foot_item(item.key)) else {
                continue;
            };
            let state = self.sidebar_rail_item_state(item.key, cx);
            if !state.available || !on_rail(item.key) {
                continue;
            }
            let look = RailButtonLook {
                on: state.showing,
                temporary: false,
            };
            entries.push(self.render_sidebar_rail_button(
                item.key.to_string(),
                rail_item_face(item.key),
                look,
                Some(target),
                appearance,
                cx,
            ));
        }
        entries
    }
}

impl GhostexGpuiApp {
    /// The sidebar's bottom row (CDXC:Sidebar 2026-12-12 at the top of this file): the gear and
    /// Usage while pinned, the pinned icons of both sections in order, a gap that takes a pin
    /// dropped after the last, the account usage switch while there are meters, and ⋯.
    pub(crate) fn render_sidebar_rail_footer(
        &self,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let layout = sidebar_rail_layout();
        let main_hub_in_sidebar = self.sidebar_rail_main_hub_in_sidebar();
        // CDXC:Sidebar 2026-11-25 DECISION in gx-core `RAIL_MENU_GROUPS`: the Settings gear neither
        // drags nor takes drops, and its own menu only unpins it; with Usage it leads the row.
        let gear = layout
            .contains(RAIL_FOOT_ITEM)
            .then(|| self.render_sidebar_rail_foot_item(RAIL_FOOT_ITEM, appearance, cx))
            .flatten();
        let usage_window = layout
            .contains(RAIL_USAGE_ITEM)
            .then(|| self.render_sidebar_rail_foot_item(RAIL_USAGE_ITEM, appearance, cx))
            .flatten();
        let top = self.render_sidebar_rail_section_entries(
            RailSection::Top,
            &layout.top,
            main_hub_in_sidebar,
            appearance,
            cx,
        );
        let bottom = self.render_sidebar_rail_section_entries(
            RailSection::Bottom,
            &layout.bottom,
            main_hub_in_sidebar,
            appearance,
            cx,
        );
        let usage = (!self.account_usage_meters().is_empty())
            .then(|| self.render_sidebar_rail_usage_toggle(appearance, cx));
        let more = self.render_sidebar_rail_more_button(layout.top.len(), appearance, cx);
        let end = RailDropTarget {
            section: RailSection::Bottom,
            index: layout.bottom.len(),
        };
        // The gap pushes the switch and ⋯ to the right, and takes a pin dropped after the last.
        let spacer = div()
            .id("ghostex-gpui-sidebar-rail-spacer")
            .flex_1()
            .min_w(px(8.0 * scale))
            .h(px(FOOTER_BUTTON * scale))
            .border_l(px(FOOTER_GAP * scale))
            .border_color(gpui::transparent_black())
            .when(!cfg!(ghostex_web), |spacer| {
                spacer
                    .drag_over::<DraggedRailItem>(|style, _, _, _| {
                        style.border_color(gpui::rgb(RAIL_DROP_LINE_COLOR))
                    })
                    .on_drop(cx.listener(move |app, dragged: &DraggedRailItem, _window, cx| {
                        app.move_sidebar_rail_pin(&dragged.key, end, cx);
                    }))
            });
        let insets = self.native_sidebar_side_insets(scale);
        let footer = self.sidebar_rail.footer.clone();
        h_flex()
            .id("ghostex-gpui-sidebar-rail")
            .on_prepaint(move |rect, _, _| footer.set(Some(rect)))
            .w_full()
            .h(px(FOOTER_HEIGHT * scale))
            .flex_shrink_0()
            .items_center()
            .pl(px(insets.left + 2.0 * scale))
            .pr(px(insets.right + 4.0 * scale))
            .children(gear)
            .children(usage_window)
            .child(
                h_flex()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .items_center()
                    .children(top)
                    .children(bottom),
            )
            .child(spacer)
            .children(usage)
            .child(more)
            // Right-clicking the row's empty space opens its menu (Add separator, Add link…).
            // Buttons, separators and ⋯ stop propagation so their own menus open instead.
            .when(!cfg!(ghostex_web), |row| {
                row.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|app, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let menu = app.sidebar_rail_background_menu(RailSection::Bottom);
                        app.show_sidebar_rail_menu(&menu, None, event.position, window, cx);
                    }),
                )
            })
            .into_any_element()
    }

    /// The gear or Usage, while it applies here.
    fn render_sidebar_rail_foot_item(
        &self,
        key: &'static str,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.sidebar_rail_item_state(key, cx);
        state.available.then(|| {
            self.render_sidebar_rail_button(
                key.to_string(),
                rail_item_face(key),
                RailButtonLook {
                    on: state.showing,
                    temporary: false,
                },
                None,
                appearance,
                cx,
            )
        })
    }

    fn render_sidebar_rail_button(
        &self,
        key: String,
        face: RailButtonFace,
        look: RailButtonLook,
        drop_target: Option<RailDropTarget>,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let label = face.label.clone();
        let name = if look.temporary {
            format!("{label} (not pinned)")
        } else {
            label.clone()
        };
        // The chord goes last, where the tooltip draws a trailing "(⌘P)" as key caps.
        let tooltip = match rail_item_hotkey(&key) {
            Some(hotkey) => titlebar_tooltip_label(&name, hotkey).to_string(),
            None => name,
        };
        let color = if look.on {
            appearance.foreground
        } else {
            appearance.chrome_icon
        };
        let hover = appearance.hover;
        let selected = appearance.selected;
        let temporary_border = appearance.muted.opacity(0.55);
        let bounds = self.sidebar_rail.item_bounds(&key);
        // Autopilot's button carries a dot while one of its rows needs the user (host.rs).
        let dot = key == "autopilot" && self.sidebar_rail_item_state("autopilot", cx).dot;
        let button = div()
            .id(gpui::SharedString::from(format!(
                "ghostex-gpui-sidebar-rail-{key}"
            )))
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_selected(look.on)
            .relative()
            .flex_shrink_0()
            .size(px(FOOTER_BUTTON * scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(FOOTER_BUTTON_RADIUS * scale))
            .cursor_default()
            .when(look.on && !look.temporary, move |button| {
                button.bg(selected)
            })
            .when(look.temporary, move |button| {
                button.border_1().border_color(temporary_border)
            })
            .hover(move |button| button.bg(if look.on { selected } else { hover }))
            .on_prepaint({
                let bounds = bounds.clone();
                move |rect, _, _| {
                    bounds.set(Some(rect));
                }
            })
            .child(
                div()
                    .size(px(FOOTER_ICON * scale))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(look.temporary, |icon| icon.opacity(0.8))
                    .child(rail_button_artwork(&face, color, FOOTER_ICON / RAIL_ICON * scale)),
            )
            .when(dot, |button| {
                button.child(
                    div()
                        .absolute()
                        .right(px(2.0 * scale))
                        .bottom(px(2.0 * scale))
                        .size(px(6.0 * scale))
                        .rounded_full()
                        .bg(gpui::rgb(
                            crate::app::native_sidebar::status::APPROVAL_COLOR,
                        )),
                )
            })
            .on_click({
                let key = key.clone();
                let bounds = bounds.clone();
                cx.listener(move |app, _, window, cx| {
                    cx.stop_propagation();
                    // A pinned Theme button opens the Theme editor beside itself (host.rs).
                    if key == "theme" {
                        app.sidebar_rail.theme_editor_anchor.set(bounds.get());
                    }
                    if let Some(item) = rail_item(&key) {
                        app.run_sidebar_rail_item(item.key, window, cx);
                    } else if let Some(id) = ghostex_gx_core::sidebar_rail::rail_link_pin_id(&key) {
                        app.run_sidebar_rail_link(id, window, cx);
                    } else if let Some(id) =
                        ghostex_gx_core::sidebar_rail::rail_extension_pin_id(&key)
                    {
                        app.run_sidebar_rail_extension(id, window, cx);
                    }
                })
            })
            // Move, separator and unpin save the pins, which the web build cannot (menu.rs), so it
            // offers neither them nor dragging.
            .when(!cfg!(ghostex_web), |button| {
                let key_mouse = key.clone();
                let key_a11y = key.clone();
                let bounds_mouse = bounds.clone();
                let bounds_a11y = bounds.clone();
                let rail = cx.entity().downgrade();
                button
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let menu = app.sidebar_rail_item_menu(&key_mouse);
                            app.show_sidebar_rail_menu(
                                &menu,
                                bounds_mouse.get(),
                                event.position,
                                window,
                                cx,
                            );
                        }),
                    )
                    .on_a11y_action(
                        gpui::AccessibleAction::ShowContextMenu,
                        move |_, window, cx| {
                            let _ = rail.update(cx, |app, cx| {
                                let menu = app.sidebar_rail_item_menu(&key_a11y);
                                app.show_sidebar_rail_menu(
                                    &menu,
                                    bounds_a11y.get(),
                                    gpui::point(px(RAIL_WIDTH), px(80.0)),
                                    window,
                                    cx,
                                );
                            });
                        },
                    )
            })
            .managed_tooltip_with_placement(ManagedTooltipPlacement::Auto, move |window, cx| {
                crate::app::native_sidebar::link_chips::sidebar_style_tooltip(
                    tooltip.clone(),
                    window,
                    cx,
                )
            });
        let Some(target) = drop_target.filter(|_| !cfg!(ghostex_web)) else {
            return rail_drop_slot(button.into_any_element(), None, scale, cx);
        };
        let preview_fill = appearance.selected;
        let preview_border = appearance.muted.opacity(0.4);
        let draggable = button
            .on_drag(
                DraggedRailItem {
                    key,
                    artwork: RailDragArtwork::Button(face),
                },
                move |dragged, _offset, _window, cx| {
                    cx.new(|_| RailDragPreview {
                        artwork: dragged.artwork.clone(),
                        fill: preview_fill,
                        border: preview_border,
                        color,
                    })
                },
            )
            .into_any_element();
        rail_drop_slot(draggable, Some(target), scale, cx)
    }

    /// A thin upright divider line in the bottom row (`sep:<id>`): disabled (not clickable),
    /// draggable to reorder like any pinned icon (top or bottom), and right-clickable for Move,
    /// Add separator and Remove.
    fn render_sidebar_rail_separator(
        &self,
        key: String,
        drop_target: RailDropTarget,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let hover = appearance.hover;
        let line_color = appearance.muted.opacity(0.42);
        let bounds = self.sidebar_rail.item_bounds(&key);
        let separator = div()
            .id(gpui::SharedString::from(format!(
                "ghostex-gpui-sidebar-rail-{key}"
            )))
            .role(gpui::Role::Button)
            .aria_label("Rail separator")
            .flex_shrink_0()
            .w(px(9.0 * scale))
            .h(px(FOOTER_BUTTON * scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .cursor_default()
            // CDXC:Sidebar 2026-11-26 DECISION:
            // User: "please lets show regular pointer for the separator and not the grab handle".
            // A separator shows the arrow, as the rail's icons do, and still drags to reorder.
            .when(!cfg!(ghostex_web), |el| el.hover(move |el| el.bg(hover)))
            .on_prepaint({
                let bounds = bounds.clone();
                move |rect, _, _| bounds.set(Some(rect))
            })
            .child(div().w(px(1.5)).h(px(14.0 * scale)).rounded_full().bg(line_color));
        if cfg!(ghostex_web) {
            return rail_drop_slot(separator.into_any_element(), None, scale, cx);
        }
        let preview_fill = appearance.selected;
        let preview_border = appearance.muted.opacity(0.4);
        let preview_line = appearance.foreground.opacity(0.75);
        let key_mouse = key.clone();
        let key_a11y = key.clone();
        let bounds_mouse = bounds.clone();
        let rail = cx.entity().downgrade();
        let draggable = separator
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let menu = app.sidebar_rail_item_menu(&key_mouse);
                    app.show_sidebar_rail_menu(
                        &menu,
                        bounds_mouse.get(),
                        event.position,
                        window,
                        cx,
                    );
                }),
            )
            .on_a11y_action(
                gpui::AccessibleAction::ShowContextMenu,
                move |_, window, cx| {
                    let _ = rail.update(cx, |app, cx| {
                        let menu = app.sidebar_rail_item_menu(&key_a11y);
                        app.show_sidebar_rail_menu(
                            &menu,
                            bounds.get(),
                            gpui::point(px(RAIL_WIDTH), px(80.0)),
                            window,
                            cx,
                        );
                    });
                },
            )
            .on_drag(
                DraggedRailItem {
                    key,
                    artwork: RailDragArtwork::Separator,
                },
                move |dragged, _offset, _window, cx| {
                    cx.new(|_| RailDragPreview {
                        artwork: dragged.artwork.clone(),
                        fill: preview_fill,
                        border: preview_border,
                        color: preview_line,
                    })
                },
            )
            .into_any_element();
        rail_drop_slot(draggable, Some(drop_target), scale, cx)
    }

    /// ⋯, which also takes a dragged pin dropped on it: after the last top pin.
    fn render_sidebar_rail_more_button(
        &self,
        top_pin_count: usize,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let bounds = self.sidebar_rail.more_bounds.clone();
        let bounds_right = bounds.clone();
        let hover = appearance.hover;
        // ⋯ is no anchor of the notifications feed: it wrote the bell's on every frame and won
        // whenever the cached docked sidebar did not repaint (CDXC:Notifications 2026-11-21 on
        // `toggle_gpui_titlebar_notifications_popup_at`).
        let more = div()
            .id("ghostex-gpui-sidebar-rail-more")
            .role(gpui::Role::Button)
            .aria_label("More")
            .flex_shrink_0()
            .size(px(FOOTER_BUTTON * scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(FOOTER_BUTTON_RADIUS * scale))
            .cursor_default()
            .hover(move |button| button.bg(hover))
            .on_prepaint({
                let bounds = bounds.clone();
                move |rect, _, _| bounds.set(Some(rect))
            })
            .child(titlebar_svg_icon(
                "titlebar/dots.svg",
                FOOTER_ICON * scale,
                appearance.chrome_icon,
            ))
            .on_click(
                cx.listener(move |app, event: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    app.open_sidebar_rail_more_menu(
                        bounds.get(),
                        event.position(),
                        crate::app::native_sidebar::menus::press_position(event),
                        window,
                        cx,
                    );
                }),
            )
            .when(!cfg!(ghostex_web), |more| {
                more.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |app, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let menu = app.sidebar_rail_background_menu(RailSection::Top);
                        app.show_sidebar_rail_menu(
                            &menu,
                            bounds_right.get(),
                            event.position,
                            window,
                            cx,
                        );
                    }),
                )
            })
            .managed_tooltip_with_placement(ManagedTooltipPlacement::Auto, |window, cx| {
                crate::app::native_sidebar::link_chips::sidebar_style_tooltip(
                    "More: pin anything to this bar".to_string(),
                    window,
                    cx,
                )
            })
            .into_any_element();
        rail_drop_slot(
            more,
            Some(RailDropTarget {
                section: RailSection::Top,
                index: top_pin_count,
            }),
            scale,
            cx,
        )
    }

    /// The account usage tiles' switch: one click shows or hides them above the bottom row.
    ///
    /// CDXC:Sidebar 2026-11-20 DECISION:
    /// User (rail page): "account usage pinning at the bottom of the sidebar can be a toggle there in that bar at the bottom of it instead of the hidden button we have now". The chart at the rail's foot (since 2026-12-12 in the sidebar's bottom row) shows and hides the tiles in one click; the sidebar's hidden handle and its hover peek are not drawn (native_sidebar/usage.rs).
    ///
    /// CDXC:Sidebar 2026-11-21 DECISION:
    /// User: "make this button for the usages not have a background when it is enabled or disabled. No need for that. Just make it a toggle. Should stay the same look, basically, if it is enabled, if it is pinned or not pinned." The chart looks the same whether the tiles show or not: no fill and the rail's usual icon ink, with the rail's hover fill under the pointer. This supersedes "filled while they show" above; the tooltip still says Show or Hide, and the button still reports its state to screen readers.
    fn render_sidebar_rail_usage_toggle(
        &self,
        appearance: &SidebarAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let on = self.sidebar_usage_visible;
        let hover = appearance.hover;
        let tooltip = if on {
            "Hide account usage"
        } else {
            "Show account usage"
        };
        // Hovering peeks the unpinned strip at the sidebar's bottom
        // (`set_sidebar_rail_usage_hovered`). A GPUI element holds one hover listener and the
        // tooltip takes the button's, so the hover lives on this wrapper, as for the sidebar's
        // usage handle (native_sidebar/usage.rs).
        let button = div()
            .id("ghostex-gpui-sidebar-rail-usage")
            .role(gpui::Role::Button)
            .aria_label(tooltip)
            .aria_selected(on)
            .flex_shrink_0()
            .size(px(FOOTER_BUTTON * scale))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(FOOTER_BUTTON_RADIUS * scale))
            .cursor_default()
            .hover(move |button| button.bg(hover))
            .child(titlebar_svg_icon(
                "titlebar/chart-bar.svg",
                FOOTER_ICON * scale,
                appearance.chrome_icon,
            ))
            .on_click(cx.listener(|app, _, _, cx| {
                cx.stop_propagation();
                app.toggle_native_sidebar_usage_visible(cx);
            }))
            .managed_tooltip_with_placement(ManagedTooltipPlacement::Auto, move |window, cx| {
                crate::app::native_sidebar::link_chips::sidebar_style_tooltip(
                    tooltip.to_string(),
                    window,
                    cx,
                )
            });
        div()
            .id("ghostex-gpui-sidebar-rail-usage-hover")
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_hover(cx.listener(|app, hovered: &bool, _, cx| {
                app.set_sidebar_rail_usage_hovered(*hovered, cx);
            }))
            .child(button)
            .into_any_element()
    }
}
