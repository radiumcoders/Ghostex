//! The quiet strip hanging off the chat box's bottom edge (composer.rs), T3 Code's: on the left the
//! computer's icon, the project with a dot for whether its computer answers, "·" and the mode (a
//! click opens the Mode menu); on the right a small circle tinted by the agent's terminal (a click
//! switches to Terminal View), with Copy Report before it while the terminal reads not ready. A
//! new chat's draft shows its breadcrumb here instead of the project (worktree_tray.rs
//! `worktree_tray_parts`), with any line under it (a worktree being made, a branch switch, the
//! Cloud Box card).
//!
//! CDXC:SessionChat 2026-12-12 DECISION:
//! User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything", picking the
//! full T3 layout. The project (the where pill's, which left the strip above the box), the mode
//! (no longer an icon pill on the box's row) and the terminal's readiness (no longer the Terminal
//! View glyph on the row) are this strip's. Desktop only: the user waived the phone for this
//! redesign.

use super::{appearance::ChatAppearance, cursor::ChatCursor as _, state::NativeChatView};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px, rgb, svg,
};
use serde_json::{Value, json};

/// The strip's inset from the box's sides, its padding at its own sides and the room its right end
/// keeps for the terminal's circle (unscaled); the draft breadcrumb fits what is left
/// (worktree_tray.rs).
pub(super) const STRIP_INSET: f32 = 10.0;
pub(super) const STRIP_PAD_X: f32 = 8.0;
pub(super) const END_ROOM: f32 = 24.0;

/// The terminal's tints (terminal_ready.rs drew the Terminal View glyph in them).
const READY_COLOR: u32 = 0xa6e3b1;
const NOT_READY_COLOR: u32 = 0xf0a3a3;
/// The project's dot: its computer answers, or not.
const ONLINE_COLOR: u32 = 0x22c55e;

impl NativeChatView {
    /// The mode's words, while this agent has a Mode menu (also the model picker's footer).
    pub(super) fn box_footer_mode(&self) -> Option<String> {
        self.snapshot["optionMenus"]["mode"]
            .as_array()
            .filter(|rows| !rows.is_empty())?;
        let labels = &self.snapshot["optionLabels"];
        let mode = labels["mode"]
            .as_str()
            .map(str::trim)
            .filter(|mode| !mode.is_empty())
            .unwrap_or("Mode");
        Some(match labels["modeNote"].as_str().filter(|note| !note.is_empty()) {
            Some(note) => format!("{mode} \u{b7} {note}"),
            None => mode.to_string(),
        })
    }

    /// Whether the strip has anything to show (pills_strip.rs `where_pill_project_in_strip` reads
    /// it for the work area header).
    pub(super) fn box_footer_strip_shown(&self) -> bool {
        if self.maximized_window.is_some() || self.collab_guest() {
            return false;
        }
        self.worktree_tray_shown()
            || self.where_pill().is_some()
            || self.box_footer_mode().is_some()
            || self.composer_control_available("terminal")
    }

    /// The strip, or `None` when it has nothing to show.
    pub(super) fn render_box_footer_strip(
        &self,
        p: &ChatAppearance,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.box_footer_strip_shown() {
            return None;
        }
        let s = p.scale;
        let (left, lines) = match self.worktree_tray_parts(p, window, cx) {
            Some((breadcrumb, lines)) => (breadcrumb, lines),
            None => (self.box_footer_place(p, cx), Vec::new()),
        };
        let right = self.box_footer_terminal(p, cx);
        if left.is_none() && right.is_none() && lines.is_empty() {
            return None;
        }
        Some(
            div()
                .id("chat-box-footer")
                .mx(px(STRIP_INSET * s))
                .flex()
                .flex_col()
                .min_w_0()
                .px(px(STRIP_PAD_X * s))
                .py(px(3.0 * s))
                .gap(px(2.0 * s))
                .rounded_b(px(8.0 * s))
                .border_1()
                .border_t_0()
                .border_color(p.composer_border)
                // Solid like the box above it (CDXC:SessionChat 2026-12-12 in composer.rs): the
                // chat's own colour, so artwork never shows through the strip.
                .bg(p.background.alpha(1.0))
                .text_size(px(12.0 * s))
                .line_height(px(16.0 * s))
                .text_color(p.muted)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .min_h(px(22.0 * s))
                        .gap(px(8.0 * s))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .children(left),
                        )
                        .children(right),
                )
                .children(lines)
                .into_any_element(),
        )
    }

    /// The running chat's left side: the computer, the project and its dot, "·", the mode.
    fn box_footer_place(&self, p: &ChatAppearance, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = p.scale;
        let pill = self.where_pill().cloned();
        let project = pill.as_ref().and_then(|pill| {
            pill["project"]
                .as_str()
                .map(str::trim)
                .filter(|project| !project.is_empty())
                .map(str::to_string)
        });
        let mode = self.box_footer_mode();
        if project.is_none() && mode.is_none() {
            return None;
        }
        let place = pill.zip(project).map(|(pill, project)| {
            let offline = pill["machine"]["offline"] == Value::Bool(true);
            let dot = if offline {
                p.muted.opacity(0.6)
            } else {
                rgb(ONLINE_COLOR).into()
            };
            let icon = if pill["mainHub"] == Value::Bool(true) {
                crate::app::native_sidebar::chief_row_view::FLOWER_ICON.to_string()
            } else {
                super::where_pill::machine_icon(&pill)
            };
            let measured = self.composer_button_bounds.project.clone();
            let aria = pill["ariaLabel"].as_str().unwrap_or_default().to_string();
            let card = pill.clone();
            let open = self.chat_menu_is_open(super::where_pill::WHERE_TRIGGER);
            let place = div()
                .id("chat-box-footer-project")
                .relative()
                .role(gpui::Role::Button)
                .aria_label(aria)
                .flex()
                .items_center()
                .min_w_0()
                .gap(px(6.0 * s))
                .px(px(4.0 * s))
                .h(px(20.0 * s))
                .rounded(px(5.0 * s))
                .chat_cursor_pointer()
                .hover(|style| style.bg(p.foreground.opacity(0.06)))
                .child(
                    svg()
                        .path(icon)
                        .size(px(13.0 * s))
                        .flex_shrink_0()
                        .text_color(p.muted),
                )
                .child(div().min_w_0().truncate().child(project))
                .child(
                    div()
                        .size(px(6.0 * s))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(dot),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    let bounds = this.composer_button_bounds.project.get();
                    this.pill_bounds
                        .cell(super::where_pill::WHERE_MENU)
                        .set(bounds);
                    this.toggle_pill_menu(super::where_pill::WHERE_MENU, bounds, window, cx);
                }))
                .child(
                    canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                // The where pill's hover card (where_pill.rs), not while its details are open.
                .when(!open, |element| {
                    element.tooltip(move |window, cx| {
                        let card = card.clone();
                        crate::app::native_sidebar::tooltips::frosted_element_tooltip(
                            move |ink, _, _| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(super::where_pill::card_header(&card, ink, 1.0))
                                    .child(super::where_pill::card_rows(&card, ink, 1.0))
                            },
                            super::where_pill::CARD_WIDTH,
                            window,
                            cx,
                        )
                    })
                });
            (place, self.box_footer_branch(&pill, p, cx))
        });
        let (place, branch) = match place {
            Some((place, branch)) => (Some(place), branch),
            None => (None, None),
        };
        let has_place = place.is_some();
        let mode = mode.map(|mode| {
            let measured = self.composer_button_bounds.mode.clone();
            div()
                .id("chat-box-footer-mode")
                .relative()
                .role(gpui::Role::Button)
                .aria_label(format!("Mode: {mode}"))
                .flex()
                .items_center()
                .min_w_0()
                .px(px(4.0 * s))
                .h(px(20.0 * s))
                .rounded(px(5.0 * s))
                .chat_cursor_pointer()
                .hover(|style| style.bg(p.foreground.opacity(0.06)))
                .child(div().min_w_0().truncate().child(mode))
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    let bounds = this.composer_button_bounds.mode.get();
                    this.show_option_menu("mode", bounds, window, cx);
                }))
                .child(
                    canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
        });
        Some(
            div()
                .flex()
                .items_center()
                .min_w_0()
                .gap(px(2.0 * s))
                .ml(px(-4.0 * s))
                .children(place)
                .children(branch)
                .when(has_place && mode.is_some(), |row| {
                    row.child(div().flex_shrink_0().child("\u{b7}"))
                })
                .children(mode)
                .into_any_element(),
        )
    }

    /// The branch after the project: a button opening the branch list while gxserver offers it
    /// (CDXC:Git 2026-11-30 in gx-chat-core extras/branch_picker.rs), else the where details.
    fn box_footer_branch(
        &self,
        pill: &Value,
        p: &ChatAppearance,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let branch = pill["branch"]
            .as_str()
            .map(str::trim)
            .filter(|branch| !branch.is_empty())?
            .to_string();
        let s = p.scale;
        let switchable = pill["branchMenu"].is_object();
        let busy = switchable && pill["branchMenu"]["busy"] == true;
        let measured = self.where_branch_bounds.clone();
        let icon = if busy {
            "titlebar/loader2.svg".to_string()
        } else {
            super::where_pill::branch_icon(pill)
        };
        Some(
            div()
                .id(super::where_pill::BRANCH_TRIGGER)
                .relative()
                .role(gpui::Role::Button)
                .aria_label(if switchable {
                    format!("Switch branch, now on {branch}")
                } else {
                    format!("Branch {branch}")
                })
                .flex()
                .items_center()
                .min_w_0()
                .gap(px(4.0 * s))
                .px(px(4.0 * s))
                .h(px(20.0 * s))
                .rounded(px(5.0 * s))
                .chat_cursor_pointer()
                .hover(|style| style.bg(p.foreground.opacity(0.06)))
                .child(
                    svg()
                        .path(icon)
                        .size(px(12.0 * s))
                        .flex_shrink_0()
                        .text_color(p.muted),
                )
                .child(div().min_w_0().max_w(px(160.0 * s)).truncate().child(branch))
                .when(switchable, |row| {
                    row.child(
                        svg()
                            .path("titlebar/chevron-down.svg")
                            .size(px(10.0 * s))
                            .flex_shrink_0()
                            .text_color(p.muted),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if switchable {
                        this.press_branch_chip(window, cx);
                    } else {
                        let bounds = this.composer_button_bounds.project.get();
                        this.toggle_pill_menu(super::where_pill::WHERE_MENU, bounds, window, cx);
                    }
                }))
                .child(
                    canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .into_any_element(),
        )
    }

    /// The right side: Copy Report while the terminal reads not ready, then the terminal's circle.
    fn box_footer_terminal(&self, p: &ChatAppearance, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.composer_control_available("terminal") {
            return None;
        }
        let s = p.scale;
        let tint: gpui::Hsla = match self.snapshot["terminalTail"]["readiness"].as_str() {
            Some("ready") => rgb(READY_COLOR).into(),
            Some("notReady") => rgb(NOT_READY_COLOR).into(),
            _ => p.muted.opacity(0.7),
        };
        let label = if self.snapshot["nonCliMode"] == true {
            "Switch to Terminal-based"
        } else {
            "Switch to Terminal"
        };
        let circle = div()
            .id("chat-box-footer-terminal")
            .role(gpui::Role::Button)
            .aria_label(label)
            .size(px(20.0 * s))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .rounded_full()
            .chat_cursor_pointer()
            .hover(|style| style.bg(p.foreground.opacity(0.06)))
            .child(
                div()
                    .size(px(10.0 * s))
                    .rounded_full()
                    .border(px(1.5 * s))
                    .border_color(tint),
            )
            // CDXC:SessionChat 2026-09-24 DECISION: The user asked for the Terminal View button's
            // tooltip to say only "Switch to Terminal" (no "Agent CLI Preview" with the readiness
            // reason and screen tail); the circle that took the button's place says the same.
            .tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(label)
                    .keys(super::composer::hotkey_chord(Some("toggleChatView")))
                    .build(window, cx)
            })
            // Pointing at it reads the terminal's tail again, so the tint stays current.
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if *hovered && this.snapshot["nonCliMode"] != true {
                    this.invoke(json!({"type":"terminalTailHover"}), cx);
                }
            }))
            .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                this.perform_composer_action("terminalView", event.position(), window, cx);
            }));
        Some(
            div()
                .flex()
                .items_center()
                .flex_shrink_0()
                .gap(px(4.0 * s))
                .mr(px(-4.0 * s))
                .when(self.copy_report_pill_shown(), |row| {
                    row.child(self.render_copy_report_pill(p, cx))
                })
                .child(circle)
                .into_any_element(),
        )
    }
}
