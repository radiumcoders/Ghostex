use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_component::ElementExt as _;
use gpui_component::h_flex;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::tooltip::ManagedTooltipPlacement;
use serde_json::json;

use super::appearance::SidebarAppearance;
use crate::app::consts::*;
use crate::app::helpers::*;
use crate::app::render::window_drag_region::window_drag_region;
use crate::*;

/// The narrowest a top-row button gets when the sidebar is too narrow for the full 34pt slots:
/// its 15pt icon plus 2pt either side, so every button stays visible.
///
/// CDXC:Sidebar 2026-10-29 DECISION:
/// User, asked whether Claude's button may stay hidden at the default macOS sidebar width (235pt,
/// 1pt short of fitting Claude, Search and the menu at the old 20pt minimum): "Yes, make it fit".
/// The minimum is 19pt (was 20pt), which only matters while a row is squeezed: at any width where
/// the buttons fit at their full 34pt slots, nothing changed.
pub(crate) const SIDEBAR_TOP_ROW_BUTTON_MIN_WIDTH: f32 = 19.0;

/// A top-row button's full width, its height, its corners and its icon, before the zoom: the one
/// button size every row at the top of the sidebar shares (26 square, corner 6, 14pt icons).
///
/// CDXC:Sidebar 2026-12-12 DECISION:
/// User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything", choosing the full T3 layout, every feature still reachable with the extra buttons moved into one ⋯ menu. The top row reads Toggle sidebar, "Ghostex", Back and Forward, the workspace badge, then the bell only while it has something unread; the row under it is a plain Search row with Add project, New session and ⋯ (unified/header.rs). Buttons are 26pt squares with a 6pt corner and 14pt icons. Supersedes the 2026-11-11 decision ("one button height and one corner radius for every row (28 high, radius 7)", "Search stays in the top row and Add project moves up beside it"; "the bell and the menu stay"). The Project sidebar keeps Add project and its menu in this row, since it has no Search row.
/// SEE-ALSO: native_sidebar/new_session_row.rs, selectors.rs, machines.rs, bots.rs, unified/header.rs, navigation_history/mod.rs and notification_feed/mod.rs (the bell), which share these sizes.
pub(crate) const SIDEBAR_TOP_ROW_BUTTON_WIDTH: f32 = 26.0;
pub(crate) const SIDEBAR_TOP_ROW_BUTTON_HEIGHT: f32 = 26.0;
pub(crate) const SIDEBAR_TOP_ROW_BUTTON_RADIUS: f32 = 6.0;
pub(crate) const SIDEBAR_TOP_ROW_ICON: f32 = 14.0;
/// Where the menu button sits before the sidebar has drawn it (titlebar/menu_panels.rs), down and
/// in from the window's top left corner.
pub(crate) const SIDEBAR_TOP_EDGE_INSET: f32 = 8.0;

/// How far every element of the sidebar keeps from its visible left and right edges, before the
/// zoom: the top row's last button, New session, the Spaces, project headers, the right end of
/// session cards and section labels (which keep their indent under their project on the left), the
/// Unified sidebar's rows, the cards under the list, the workspace switcher and the usage cards.
///
/// CDXC:Sidebar 2026-11-20 DECISION:
/// User: "fix the gap from the right side to match the left side; even best to have 10px on either side, here and for the rest of the sidebar." Docked beside the work area card, everything sat about 8pt from the window's left edge but 14 to 16pt from the card, because the divider's 1pt and the frame's gutter (6pt in all) lie between the sidebar's own right edge and the card, which is the edge the user sees. Every row now takes both insets from `GhostexGpuiApp::native_sidebar_side_insets`: 10pt from the window's (or the floating panel's) left edge and 10pt from the card, the right one giving up that gutter. This supersedes the 8pt edges of the 2026-11-11 decision above and the usage strip's 2026-11-18 right-inset fix (usage.rs), which did the same for the strip alone.
pub(crate) const SIDEBAR_SIDE_INSET: f32 = 10.0;

/// The sidebar's side insets in window points, at the zoom: `left` from the sidebar's left edge,
/// `right` from its own right edge, which is `right_gutter` short of the edge the user sees there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SidebarSideInsets {
    pub(crate) left: f32,
    pub(crate) right: f32,
}

pub(crate) fn sidebar_side_insets(scale: f32, right_gutter: f32) -> SidebarSideInsets {
    SidebarSideInsets {
        left: SIDEBAR_SIDE_INSET * scale,
        right: (SIDEBAR_SIDE_INSET * scale - right_gutter).max(0.0),
    }
}

impl GhostexGpuiApp {
    /// What lies between the sidebar's own right edge and the edge the user sees there: docked
    /// beside the work area card, the divider's 1pt and the frame's gutter (6pt in all, not
    /// zoomed: the window's, not the sidebar's); nothing for the floating sidebar, a card of its
    /// own. The web build draws the same frame (apps/gpui-web/src/shell.rs).
    pub(crate) fn native_sidebar_right_gutter(&self) -> f32 {
        if !self.sidebar_layout_collapsed() {
            WORK_AREA_FRAME_MARGIN
        } else {
            0.0
        }
    }

    /// The side insets every sidebar row uses (`SIDEBAR_SIDE_INSET`).
    pub(crate) fn native_sidebar_side_insets(&self, scale: f32) -> SidebarSideInsets {
        sidebar_side_insets(scale, self.native_sidebar_right_gutter())
    }

    /// Where a tooltip under a row that fills the sidebar may spread: between the side insets, so
    /// it is as wide as the row's box.
    pub(super) fn native_sidebar_tooltip_span(
        &self,
        scale: f32,
    ) -> super::tooltips::SidebarTooltipSpan {
        super::tooltips::SidebarTooltipSpan::inside(
            self.sidebar_width,
            self.native_sidebar_side_insets(scale),
        )
    }
}
/// The room between the top row's buttons.
const TOP_ROW_GAP: f32 = 2.0;
/// The app's name at the top row's start, as T3 Code names itself there.
const TOP_ROW_TITLE: &str = "Ghostex";

/// The y the window corner's controls centre on, on every OS: the macOS traffic lights'
/// (`traffic_light_position` at 11.5pt, 14pt tall) and the workarea header's toggles.
const WINDOW_CORNER_CENTER_Y: f32 = 18.5;

/// The docked row's top padding at this sidebar zoom, which keeps its buttons on
/// `WINDOW_CORNER_CENTER_Y`. It is the row's usual 5pt at 100% and runs out at a zoom so large the
/// buttons would have to start above the window.
///
/// CDXC:Sidebar 2026-10-31 WHY:
/// GitHub #375: the sidebar zoom shrinks this row, so at 90% a padding that scaled with it put the buttons 1.85pt above the traffic lights and the workarea header's own buttons, whatever their size. The lights and the header do not zoom, so this row holds their centre line instead of scaling away from it.
pub(crate) fn corner_row_top_padding(scale: f32) -> f32 {
    (WINDOW_CORNER_CENTER_Y - TITLEBAR_CONTROL_HEIGHT * scale / 2.0).max(0.0)
}

/// More room under the top row in the window's corner on macOS, unscaled like the lights.
///
/// CDXC:Sidebar 2026-11-21 DECISION:
/// User: on macOS the traffic lights sit too close to the New session button; shift it, and
/// everything under it in the sidebar, 2px down, with the gaps between them unchanged. Windows and
/// Linux keep theirs. The top row's bottom padding grows by 2pt there (the full-height floating
/// panel keeps its even padding), which moves the New session row and the list below it. The rail
/// does not follow: its icons hang from Toggle sidebar's centre (sidebar_rail/render.rs).
const MAC_LIGHTS_ROW_EXTRA_BOTTOM: f32 = if cfg!(all(target_os = "macos", not(ghostex_web))) {
    2.0
} else {
    0.0
};

/// The height of the sidebar's top row in the window's corner (Toggle sidebar's line, the traffic
/// lights' on macOS): its top padding, a titlebar button and its bottom padding.
pub(crate) fn corner_row_height(scale: f32) -> f32 {
    corner_row_top_padding(scale)
        + TITLEBAR_CONTROL_HEIGHT * scale
        + 3.0 * scale
        + MAC_LIGHTS_ROW_EXTRA_BOTTOM
}

/// The floating sidebar's top row's top padding while the panel carries the traffic lights: the
/// docked row's, which centres its buttons on the lights, `gutter` lower (the work area frame's,
/// which moves the lights down too; `floating_sidebar_lights_row`).
fn lights_row_top_padding(scale: f32, gutter: f32) -> f32 {
    corner_row_top_padding(scale) + gutter
}

/// Where the red light's visible edge starts from the floating sidebar's left edge: its button sits
/// at the window's own light position (`workspace_traffic_light_position`; the panel moves in by
/// the frame's gutter, the same as the lights) and AppKit draws the light's rim
/// half a point inside it (measured at 2x). The lights do not scale with the sidebar's zoom.
const FLOATING_ROW_EDGE_INSET: f32 = 11.5;

/// The floating sidebar's top row's right padding, so its last icon ends as far from the panel's
/// right edge as the red light starts from its left: the inset less what lies between a top-row
/// button's edge and the glyph it draws, at this zoom (`FLOATING_ROW_ICON_INSET`).
///
/// Never below 0: from about 147% the room between a button's edge and its glyph alone is wider
/// than the inset, so there the gap is that room. Running the row past the
/// sidebar's edge instead would cut the menu button's hover fill and click area at the panel's edge.
///
/// CDXC:Sidebar 2026-11-07 WHY:
/// A contributor change from the GitHub #432 follow-up PR, not a maintainer decision (promote it to a DECISION if you agree with it). The traffic lights and the row's icons sit symmetrically in the floating sidebar's top row: the last icon (the menu) ends as far from the panel's right edge as the red light starts from its left, and the lights and icons share one centre line with as much room under them as above (`lights_row_top_padding`), so the lights read as part of the row rather than as something laid over it.
fn floating_row_trailing_padding(scale: f32) -> f32 {
    (FLOATING_ROW_EDGE_INSET - FLOATING_ROW_ICON_INSET * scale).max(0.0)
}

/// From a top-row button's edge to the visible edge of the glyph it shows, at 100%: the button
/// centres its icon, whose menu glyph shows about 1.85pt inside its box (fitted to the menu
/// icon measured at 2x at 90%, 100% and 110%, within a device pixel).
const FLOATING_ROW_ICON_INSET: f32 =
    (SIDEBAR_TOP_ROW_BUTTON_WIDTH - SIDEBAR_TOP_ROW_ICON) / 2.0 + 1.85;

/// The build's channel, for the top row's badge while no workspace badge shows: "Dev" for a
/// development build, nothing for a release.
///
/// CDXC:Sidebar 2026-12-12 DECISION:
/// User: "Give me a sidebar like T3 Code and the screenshot that I shared". T3 Code's top row reads its name in medium weight, Back and Forward arrows, then a small rounded "Nightly" badge. Ghostex's badge is the workspace's name while there are two or more (workspace_tile.rs), else the release channel when the build has one: "Dev" on a development build; a release build shows none, as it has no channel of its own.
fn render_channel_badge(appearance: &SidebarAppearance) -> Option<AnyElement> {
    if !cfg!(debug_assertions) && option_env!("GHOSTEX_LOCAL_START").is_none() {
        return None;
    }
    let scale = appearance.scale;
    Some(
        div()
            .flex_shrink_0()
            .h(px(18.0 * scale))
            .px(px(6.0 * scale))
            .ml(px(4.0 * scale))
            .flex()
            .items_center()
            .rounded(px(5.0 * scale))
            .bg(appearance.opaque(super::usage::usage_card_fills(appearance.light).rest))
            .text_size(px(11.0 * scale))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(appearance.chrome_label)
            .child("Dev")
            .into_any_element(),
    )
}

impl GhostexGpuiApp {
    /// CDXC:Sidebar 2026-09-19 DECISION:
    /// User: the Search row and the Commands row are each one pixel taller.
    /// Both rows keep those heights now that the hairlines are gone; the pixel each border used to
    /// take out of the border-box went back into the padding, so neither row's content moved.
    /// (The Commands row left on 2026-11-11: CDXC:Sidebar 2026-11-11 DECISION in usage.rs.)
    pub(crate) fn render_native_sidebar_navigation(
        &self,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let owns_window_corner = !self.sidebar_layout_collapsed();
        self.render_native_sidebar_row(appearance, owns_window_corner, cx)
    }

    /// Whether the bell sits in the top row: it is on, and it has something unread
    /// (CDXC:Sidebar 2026-12-12 on `SIDEBAR_TOP_ROW_BUTTON_WIDTH`). With nothing unread the ⋯
    /// menu carries a Notifications row instead (`native_sidebar_notifications_row`).
    pub(crate) fn native_sidebar_bell_in_row(&self) -> bool {
        let feed = &self.notification_feed_state;
        self.titlebar_notification_bell_visible()
            && (feed.unseen_count > 0 || feed.items.iter().any(|item| !item.read))
    }

    /// The ⋯ menu's Notifications row while the bell is out of the top row.
    pub(crate) fn native_sidebar_notifications_row(&self) -> Option<serde_json::Value> {
        (self.titlebar_notification_bell_visible() && !self.native_sidebar_bell_in_row()).then(
            || json!({"label": "Notifications", "icon": "bell", "command": {"type": "openNotifications"}}),
        )
    }

    /// A 26pt top-row icon button (`SIDEBAR_TOP_ROW_BUTTON_WIDTH`) with the sidebar's hover and
    /// icon grey. Windows: it occludes the row's Drag region, so WM_NCHITTEST keeps it a client
    /// press (CDXC:Sidebar 2026-09-23 WHY below).
    pub(crate) fn native_sidebar_top_row_button(
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        icon: &'static str,
        appearance: &SidebarAppearance,
    ) -> gpui::Stateful<gpui::Div> {
        let scale = appearance.scale;
        div()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label)
            .when(cfg!(target_os = "windows"), |button| button.occlude())
            .size(px(SIDEBAR_TOP_ROW_BUTTON_HEIGHT * scale))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(SIDEBAR_TOP_ROW_BUTTON_RADIUS * scale))
            .cursor_default()
            .hover(|button| button.bg(appearance.hover))
            .child(titlebar_svg_icon(
                icon,
                SIDEBAR_TOP_ROW_ICON * scale,
                appearance.chrome_icon,
            ))
    }

    /// Add project, in the Unified sidebar's Search row and the Project sidebar's top row.
    pub(crate) fn render_native_sidebar_add_project_button(
        &self,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let tooltip_delay = appearance.tooltip_delay;
        Self::native_sidebar_top_row_button(
            "native-sidebar-add-project",
            "Add project",
            "titlebar/folder-plus.svg",
            appearance,
        )
        .on_click(cx.listener(|app, _, _, cx| {
            cx.stop_propagation();
            app.dispatch_native_sidebar_ui(
                json!({"type": "sidebarAction", "action": "addProject"}),
                cx,
            );
        }))
        .map(|button| {
            self.sidebar_focus_stop(
                button,
                "navigation:add-project",
                super::focus_order::SidebarStopPlace::Fixed,
                appearance,
                cx,
            )
        })
        .managed_discrete_tooltip_with_placement(
            ManagedTooltipPlacement::BelowLeft,
            tooltip_delay,
            |window, cx| super::tooltips::sidebar_style_tooltip("Add project".to_string(), window, cx),
        )
        .into_any_element()
    }

    /// The menu button: ⋯ in the Unified sidebar's Search row, ☰ in the Project sidebar's top row.
    /// It opens `menu` (already trimmed by `native_sidebar_more_menu_now`) on the press, and from
    /// the keyboard on Enter and Space.
    pub(crate) fn render_native_sidebar_more_button(
        &self,
        menu: serde_json::Value,
        icon: &'static str,
        appearance: &SidebarAppearance,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let more_open = self
            .native_sidebar
            .menu
            .as_ref()
            .is_some_and(|menu| menu.opened_by(super::menus::SIDEBAR_MORE_TRIGGER));
        let keyboard_menu = menu.clone();
        Self::native_sidebar_top_row_button("native-sidebar-more", "Sidebar menu", icon, appearance)
            .aria_expanded(more_open)
            .when(more_open, |button| button.bg(appearance.hover))
            .on_prepaint({
                let bounds = self.native_sidebar.more_button_bounds.clone();
                move |painted, _, _| bounds.set(Some(painted))
            })
            .on_mouse_down(MouseButton::Left, {
                let bounds = self.native_sidebar.more_button_bounds.clone();
                move |event: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    let trigger = bounds.get().unwrap_or_else(|| gpui::Bounds {
                        origin: event.position,
                        size: gpui::size(gpui::px(1.0), gpui::px(1.0)),
                    });
                    Self::toggle_native_sidebar_more_menu(
                        &menu,
                        trigger,
                        event.position,
                        scale,
                        window,
                        cx,
                    );
                }
            })
            // The menu opens on the press; Enter and Space reach it as a click.
            .on_click({
                let bounds = self.native_sidebar.more_button_bounds.clone();
                move |event: &gpui::ClickEvent, window, cx| {
                    if !event.is_keyboard() {
                        return;
                    }
                    cx.stop_propagation();
                    let Some(trigger) = bounds.get() else {
                        return;
                    };
                    Self::toggle_native_sidebar_more_menu(
                        &keyboard_menu,
                        trigger,
                        trigger.center(),
                        scale,
                        window,
                        cx,
                    );
                }
            })
            .map(|button| {
                self.sidebar_focus_stop(
                    button,
                    "navigation:more",
                    super::focus_order::SidebarStopPlace::Fixed,
                    appearance,
                    cx,
                )
            })
            .into_any_element()
    }

    /// The top row. `owns_window_corner` draws it as the docked sidebar's top row, in the window's
    /// top-left corner: the desktop's Claude header draws that same row while Claude has the
    /// sidebar hidden (app/claude_web/header.rs).
    pub(crate) fn render_native_sidebar_row(
        &self,
        appearance: &SidebarAppearance,
        owns_window_corner: bool,
        cx: &mut gpui::Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let snapshot = self
            .native_sidebar
            .snapshot
            .as_ref()
            .expect("navigation follows a snapshot");
        /*
        CDXC:Sidebar 2026-09-20 DECISION:
        User: with the titlebar row deleted, the sidebar's Search row is what sits in the window's
        top-left corner, so it reserves the macOS traffic lights and is the window's drag handle
        there. It does so only while the sidebar is docked: the hover-reveal panel renders this same
        row below the workarea header, where there are no lights to clear.
        Superseded in part by CDXC:Titlebar 2026-11-07 DECISION in helpers/work_area_frame.rs: on
        macOS the floating sidebar starts at the window's top and shows the lights at this row's
        start, which it keeps clear (`lights_reserve`), and in full screen no row reserves them.
        CDXC:Sidebar 2026-09-23 DECISION:
        User: on Windows and Linux too, the Toggle sidebar button sits at the top
        left of the sidebar, and dragging the sidebar's top row moves the window. So this row owns
        the corner on every OS; only the traffic-light reserve is macOS's own
        (`SIDEBAR_TOGGLE_LEADING_X`). This supersedes the 2026-09-20 rule that kept the row a plain
        row off macOS, with the toggle in the workarea header.
        CDXC:Sidebar 2026-11-10 DECISION:
        User: "please remove this icon from the top of the sidebar it's confusing" (the chat icon,
        Toggle Agents Panel, that sat right of Toggle sidebar here and in the collapsed header).
        Both draw only Toggle sidebar now; the Agents Panel still folds with Expand side panel
        (Cmd+Ctrl+E, the view tab strip's expand button, the command palette).
        CDXC:Sidebar 2026-09-23 WHY:
        On Windows WM_NCHITTEST reports the Drag region as caption wherever no interactive child
        occludes it, and a caption press never reaches an `on_click`, so every button in this row
        occludes there.
        */
        /*
        CDXC:Sidebar 2026-12-12 DECISION:
        User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything". The rail
        is gone, so Toggle sidebar is this row's first button again, on every OS, docked and in the
        floating panel that carries the lights (right after the macOS lights, at the x the collapsed
        header gives it: `sidebar_toggle_leading_x`), followed by "Ghostex", Back and Forward and the
        workspace badge. Supersedes the 2026-11-21 decision that moved Toggle sidebar to the rail
        ("please move the toggle sidebar button to the top of the rail") and the 2026-12-07 decision
        that put the macOS lights in the rail's top slot ("the window buttons take the rail's top
        slot"); the lights are at AppKit's place in the sidebar's corner again
        (`window_lights_in_rail` is false). The bell stays right-aligned (CDXC:Sidebar 2026-11-20:
        "the bell moves to the right side of the top bar") but shows only while it has something
        unread (`native_sidebar_bell_in_row`).
        */
        // Each sidebar extension with a mode has its button here (extension_panel/).
        let extension_modes = self.native_extension_sidebar_view().modes;
        let bell_visible = self.native_sidebar_bell_in_row();
        let tooltip_delay = appearance.tooltip_delay;
        // The toggle's window x while this row owns the corner: past the traffic lights where the
        // window draws them, at the edge strip's width otherwise (sidebar hidden, full screen).
        let reserved = self.window_controls_reserved();
        let corner_leading_x = crate::app::helpers::sidebar_toggle_leading_x(reserved);
        let corner_toggle_x = owns_window_corner
            .then(|| (corner_leading_x - self.sidebar_rail_width()).max(5.0 * scale));
        // The floating sidebar's top row while the panel carries the traffic lights at its start
        // (`floating_sidebar_lights_row`). It holds the lights' centre line
        // (`lights_row_top_padding`).
        let lights_row = (!owns_window_corner)
            .then(|| self.floating_sidebar_lights_row())
            .flatten();
        // On macOS the hidden sidebar's top row is the floating panel's, which runs from the
        // window's top with or without the lights (full screen has none): it centres its buttons on
        // the lights' line with as much room under them as above, and keeps the lights' inset on
        // its right (`floating_row_trailing_padding`). A panel under the header, while the window
        // keeps its own lights (`floating_sidebar_full_height`), keeps the plain row.
        let floating_row = !owns_window_corner
            && self.sidebar_layout_collapsed()
            && self.floating_sidebar_full_height();
        // CDXC:Sidebar 2026-11-21 DECISION:
        // User: "When the sidebar is collapsed and floats out on hover, show the sidebar expand
        // (toggle) button at the top of the floating sidebar, right of the macOS traffic lights, so
        // one click docks it." The full-height panel covers the header's own toggle, so its top row
        // draws Toggle sidebar at the window x the docked row gives it (right after the lights the
        // panel carries, at the edge strip's x in full screen), less the panel's own left inset
        // (`floating_reveal_left_inset`). A panel under the header leaves the header's toggle in
        // view and keeps none.
        let floating_toggle_x = floating_row.then(|| {
            (lights_row.map_or(
                crate::app::helpers::sidebar_toggle_leading_x(false),
                |(x, _)| x,
            ) - self.floating_reveal_left_inset())
            .max(5.0 * scale)
        });
        let toggle_here = owns_window_corner || floating_toggle_x.is_some();
        let (row_height, top_padding, bottom_padding) =
            if owns_window_corner || lights_row.is_some() || floating_row {
                let top_padding = match lights_row {
                    Some((_, gutter)) => lights_row_top_padding(scale, gutter),
                    None => corner_row_top_padding(scale),
                };
                // A panel from the window's top under a frame gutter (`floating_panel_joins_rail`)
                // keeps the docked row's bottom padding, so its rows sit where the docked sidebar's
                // do.
                let joins_rail = lights_row.is_some_and(|(_, gutter)| gutter > 0.0);
                let bottom_padding = if floating_row && !joins_rail {
                    top_padding
                } else {
                    3.0 * scale + MAC_LIGHTS_ROW_EXTRA_BOTTOM
                };
                (
                    top_padding + TITLEBAR_CONTROL_HEIGHT * scale + bottom_padding,
                    top_padding,
                    bottom_padding,
                )
            } else {
                (35.0 * scale, 5.0 * scale, 3.0 * scale)
            };
        let trailing = if floating_row {
            floating_row_trailing_padding(scale)
        } else {
            self.native_sidebar_side_insets(scale).right
        };
        let leading = corner_toggle_x
            .or(floating_toggle_x)
            .unwrap_or_else(|| self.native_sidebar_side_insets(scale).left);
        // The Project sidebar has no Search row, so Add project and its menu stay here.
        let project_sidebar = self.native_sidebar.unified.is_none();
        let project_menu = project_sidebar.then(|| {
            let mut menu = self.native_sidebar_more_menu_now(
                &snapshot.more_menu,
                true,
                snapshot.commands_shortcut.as_deref(),
                cx,
            );
            if let (Some(rows), Some(row)) =
                (menu.as_array_mut(), self.native_sidebar_notifications_row())
            {
                rows.insert(0, row);
            }
            menu
        });
        let toggle_tooltip = titlebar_tooltip_label("Toggle sidebar", "toggleSidebarCollapsed");
        let toggle = toggle_here.then(|| {
            Self::native_sidebar_top_row_button(
                "native-sidebar-toggle",
                "Toggle sidebar",
                TITLEBAR_ICON_LAYOUT_SIDEBAR,
                appearance,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, _, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    // With Claude on, showing the sidebar leaves Claude (app/claude_web/takeover.rs).
                    app.toggle_sidebar_from_user(cx);
                }),
            )
            .managed_discrete_tooltip_with_placement(
                ManagedTooltipPlacement::BelowLeft,
                tooltip_delay,
                move |window, cx| {
                    super::tooltips::sidebar_style_tooltip(toggle_tooltip.to_string(), window, cx)
                },
            )
        });
        // Back and Forward walk the app's trail (navigation_history/); the web build has none.
        #[cfg(not(ghostex_web))]
        let history = Some(
            self.render_sidebar_navigation_history_buttons(appearance, cx)
                .into_any_element(),
        );
        #[cfg(ghostex_web)]
        let history: Option<AnyElement> = None;
        h_flex()
            .w_full()
            .h(px(row_height))
            .pt(px(top_padding))
            .pb(px(bottom_padding))
            .pl(px(leading))
            .pr(px(trailing))
            .gap(px(TOP_ROW_GAP * scale))
            .when_some(corner_toggle_x, |row, _| window_drag_region(row))
            /*
            CDXC:Sidebar 2026-10-24 WHY:
            GitHub #288: a right-aligned row that is wider than the sidebar overflows at its start,
            which slid the Toggle sidebar button left by the shortfall and under the macOS green
            window button. The row therefore starts at the left, its spacer right-aligns the
            buttons, and the words give way first (the title shrinks to nothing before any button
            moves), so the toggle keeps its reserved x at every width.
            */
            .overflow_hidden()
            /*
            CDXC:Sidebar 2026-09-20 DECISION:
            User: there is no rule under the Search row and none above the usage strip or the
            Commands row. The session list fades out at its bottom end only
            (native_sidebar/scroll_fade.rs) and nothing shades its top, so these rows draw no border
            at all. This supersedes the 2026-09-19 rule that framed the list with a hairline at each
            end.
            */
            .flex_shrink_0()
            .items_center()
            .text_color(appearance.chrome_icon)
            .children(toggle.map(|toggle| {
                self.sidebar_focus_stop(
                    toggle,
                    "navigation:toggle",
                    super::focus_order::SidebarStopPlace::Fixed,
                    appearance,
                    cx,
                )
            }))
            .child(
                div()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .ml(px(2.0 * scale))
                    .mr(px(2.0 * scale))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(13.5 * scale))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(appearance.foreground)
                    .child(TOP_ROW_TITLE),
            )
            .children(history)
            .children(
                self.render_native_sidebar_workspace_badge(appearance, cx)
                    .or_else(|| render_channel_badge(appearance)),
            )
            .child(div().flex_1().min_w_0())
            // The slow computer warning, left of the buttons (app/computer_load_warning.rs).
            .when_some(
                crate::app::computer_load_warning::current(),
                |row, warning| {
                    row.child(self.render_computer_load_chip(warning, appearance, scale, cx))
                },
            )
            .children(extension_modes.iter().map(|button| {
                self.render_native_sidebar_extension_mode_button(button, appearance, cx)
            }))
            .when(project_sidebar, |row| {
                row.child(self.render_native_sidebar_add_project_button(appearance, cx))
            })
            // CDXC:Notifications 2026-09-20 DECISION:
            // User: the notification bell sits in the sidebar's top row, before the sidebar menu button.
            .when(bell_visible, |row| {
                row.child(self.render_sidebar_notification_bell(appearance, true, cx))
            })
            .children(project_menu.map(|menu| {
                self.render_native_sidebar_more_button(menu, "titlebar/menu-2.svg", appearance, cx)
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_keeps_the_docked_row_on_the_window_corner_centre_line() {
        for scale in [0.5, 0.8, 0.9, 1.0, 1.1, 1.25] {
            let centre = corner_row_top_padding(scale) + TITLEBAR_CONTROL_HEIGHT * scale / 2.0;
            assert!((centre - WINDOW_CORNER_CENTER_Y).abs() < 0.001, "{scale}");
        }
    }

    #[test]
    fn the_floating_row_centres_on_the_lights_it_carries() {
        // The lights are 14pt tall at AppKit's (11, 11.5) in the panel, which sits one gutter in
        // like them, or one 6pt gutter lower for a row that does not move with them.
        for (gutter, lights_top) in [(0.0, 11.5), (6.0, 17.5)] {
            for scale in [0.9, 1.0, 1.1] {
                let centre =
                    lights_row_top_padding(scale, gutter) + TITLEBAR_CONTROL_HEIGHT * scale / 2.0;
                assert!(
                    (centre - (lights_top + 7.0)).abs() < 0.001,
                    "{gutter} {scale}"
                );
            }
        }
        // At full size and with no gutter the row keeps the floating row's 5pt padding.
        assert_eq!(lights_row_top_padding(1.0, 0.0), 5.0);
    }

    #[test]
    fn the_floating_row_ends_its_last_icon_at_the_lights_inset() {
        for scale in [0.9, 1.0] {
            let gap = floating_row_trailing_padding(scale) + FLOATING_ROW_ICON_INSET * scale;
            assert!((gap - FLOATING_ROW_EDGE_INSET).abs() < 0.001, "{scale}");
        }
        // Larger, the buttons stay inside the sidebar: the gap is their own room.
        for scale in [1.5, 1.6] {
            assert_eq!(floating_row_trailing_padding(scale), 0.0);
        }
    }

    #[test]
    fn the_docked_row_is_unchanged_at_full_size() {
        assert_eq!(corner_row_top_padding(1.0), 5.0);
    }

    #[test]
    fn a_very_large_zoom_keeps_the_docked_row_inside_the_window() {
        assert_eq!(corner_row_top_padding(2.0), 0.0);
    }
}
