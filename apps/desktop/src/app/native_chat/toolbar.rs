use super::{appearance::ChatAppearance, cursor::ChatCursor as _, state::NativeChatView};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use serde_json::{Value, json};

/// CDXC:SessionChat 2026-10-20 DECISION:
/// User: "please remove the summary mode button from the composer (it's already there under view mode) also please remove the stash prompt button and instead move it under the ... more actions button as the 2nd from the bottom there". Summary mode lives only in More actions > View, Stash prompt is a More actions row (actions.rs, `stash_menu_row`); supersedes the 2026-09-11 decision that put Summary mode on this row.
/// This order is also the order controls fold into the + menu. Files and links left this row for More actions on 2026-10-15 (actions.rs, `files_links_row`).
///
/// CDXC:SessionChat 2026-12-12 DECISION:
/// User: "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything", and chose that the chat box's extra buttons move into one '+' menu. The desktop row is '+' (left), the model chip, and one round Send on the right; Note, Attach, Maximize and Terminal View always fold into the '+' menu (`composer_control_overflowed`), and Dictate is Send itself while the box is empty and nothing runs (send_control.rs). Supersedes the 2026-10-20 decision "Please make the dictation button always show up here. At the bottom right next to the send button." Desktop only: the user waived the phone for this redesign (apps/mobile/app/src/chat/native/composer/menus.ts keeps its row).
pub(super) const COMPOSER_CONTROLS: [(&str, &str, &str, &str); 4] = [
    ("note", "sessionNote", "Note", "titlebar/note.svg"),
    (
        "attach",
        "attachPath",
        "Attach a file or folder",
        "titlebar/paperclip.svg",
    ),
    (
        "maximize",
        "maximizeComposer",
        "Maximize chat box",
        "titlebar/maximize.svg",
    ),
    (
        "terminal",
        "terminalView",
        "Terminal View",
        "titlebar/terminal-2.svg",
    ),
];

/// Send's size at scale 1 (send_control.rs).
pub(super) const SEND_SIZE: f32 = 28.0;
/// How far the '+' is pulled left of the box's inset (its inner padding), at scale 1.
pub(super) const PLUS_LEAD_IN: f32 = 6.0;
/// Reserved width at scale 1 for a converted v1 coordinator's "Open v2" button. The offer to move
/// to v2 is the strip's chip (coordinator_v2_chip.rs).
const OPEN_V2_PILL_WIDTH: f32 = 76.0;

pub(super) fn busy_wait_phrase(busy_coordinator: bool, busy_threads: usize) -> String {
    match (busy_coordinator, busy_threads) {
        (true, 0) => "this coordinator".to_string(),
        (false, 1) => "1 active helper".to_string(),
        (false, n) => format!("{n} active helpers"),
        (true, 1) => "this coordinator and 1 active helper".to_string(),
        (true, n) => format!("this coordinator and {n} active helpers"),
    }
}

/// Where the composer buttons that open a menu were last painted: each menu lines up with its
/// button's right edge (`MenuSide::Right`).
#[derive(Default)]
pub(super) struct ComposerButtonBounds {
    /// The '+' button at the row's left (action `moreActions`), which the + menu and the panel
    /// menus it opens line up with.
    pub(super) more_actions: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// The mode label in the strip under the box (box_footer_strip.rs), which the Mode menu opens
    /// against.
    pub(super) mode: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// The project in the strip under the box, which the where details open against.
    pub(super) project: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    pub(super) attach: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    pub(super) send: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    pub(super) dictate: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
}

impl ComposerButtonBounds {
    pub(super) fn cell(
        &self,
        action: &str,
    ) -> Option<std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>> {
        match action {
            "moreActions" => Some(self.more_actions.clone()),
            "attachPath" => Some(self.attach.clone()),
            "dictate" => Some(self.dictate.clone()),
            _ => None,
        }
    }
}

/// The button's painted bounds, or a point at `position` before its first paint.
pub(super) fn button_trigger(
    bounds: gpui::Bounds<gpui::Pixels>,
    position: gpui::Point<gpui::Pixels>,
) -> gpui::Bounds<gpui::Pixels> {
    if bounds.size.width > px(0.0) {
        bounds
    } else {
        gpui::Bounds::new(position, gpui::size(px(0.0), px(0.0)))
    }
}

/// The Linux Attach button's trigger id, so a second press closes its Files/Folders menu.
const ATTACH_PATH_TRIGGER: &str = "chat-attach-path";

impl NativeChatView {
    /// Every toolbar control sits in the + menu on the desktop (`COMPOSER_CONTROLS` has the
    /// user's words); anything else follows the core's fit.
    pub(super) fn composer_control_overflowed(&self, id: &str) -> bool {
        COMPOSER_CONTROLS.iter().any(|(control, ..)| *control == id)
            || self.snapshot["composerOverflow"]["overflowed"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|value| value.as_str() == Some(id)))
            || self.composer_control_folded(id)
    }

    /// A control Settings > Experience keeps in More actions instead of the row (gx-chat-core
    /// `composer/row.rs`).
    pub(super) fn composer_control_folded(&self, id: &str) -> bool {
        self.snapshot["composerRow"]["folded"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|value| value.as_str() == Some(id)))
    }

    /// React rendered each of these controls only when the host handed it the handler
    /// (`onSessionNote`, `onStash`, `onAttach`, the Terminal View switch); the core projects
    /// the same answer under `composerActions` so a control that cannot do anything is not drawn.
    pub(super) fn composer_control_available(&self, id: &str) -> bool {
        // Dictation is the platform's own (`dictation.rs`), so the core does not gate it.
        if id == "dictate" {
            return super::dictation::dictation_drawn();
        }
        let actions = &self.snapshot["composerActions"];
        actions.is_null() || actions[id] != false
    }

    /// Stash prompt: stashes the draft, or opens the saved prompts when the chat box is empty.
    /// The More actions row, the Stash Prompt hotkey and the toolbar all end here.
    pub(crate) fn stash_prompt_or_open_saved(&mut self, cx: &mut Context<Self>) {
        if self.draft.trim().is_empty() {
            self.host("stashedPrompts", json!({}), cx);
        } else {
            self.invoke(json!({"type":"stash","text":self.draft,"draftVersion":{"draftId":self.draft_id,"revision":self.draft_revision}}),cx);
        }
    }

    pub(super) fn perform_composer_action(
        &mut self,
        action: &str,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            "moreActions" => self.show_actions(position, window, cx),
            "maximizeComposer" => self.toggle_maximized(window, cx),
            "dictate" => self.toggle_dictation(window, cx),
            "transcribePreviousDictation" => self.transcribe_previous_dictation(window, cx),
            "dictationHistory" => self.open_dictation_history(cx),
            "attachPath"
                if cfg!(target_os = "linux")
                    && self.chat_menu_toggled_shut(ATTACH_PATH_TRIGGER, cx) => {}
            "attachPath" if cfg!(target_os = "linux") => {
                self.menu_side = Some(super::option_menu::MenuSide::Right);
                let trigger = button_trigger(self.composer_button_bounds.attach.get(), position);
                self.show_chat_menu(vec![
                    json!({"label":"Images or files…","iconPath":"titlebar/photo.svg","command":{"type":"host","action":"pickAttachments","requestId":"native-chat-attachments","selection":"files"}}),
                    json!({"label":"Folders…","iconPath":"titlebar/folder.svg","command":{"type":"host","action":"pickAttachments","requestId":"native-chat-attachments","selection":"folders"}}),
                ], trigger, 200.0, window, cx)
            }
            "attachPath" => self.host(
                "pickAttachments",
                json!({"requestId":"native-chat-attachments"}),
                cx,
            ),
            "stashPrompt" => self.stash_prompt_or_open_saved(cx),
            "sessionNote" => self.invoke(json!({"type":"toggleNote"}), cx),
            "filesLinks" => self.invoke(json!({"type":"filesLinks"}), cx),
            // The draft toggles, rows of the + menu (actions.rs `plus_menu_rows`).
            "draftNoProject" => self.toggle_draft_no_project(cx),
            "draftCoordinator" => self.toggle_draft_coordinator(cx),
            // A panel pill's row in the + menu: its menu opens against the '+' button.
            pill if pill.starts_with("pill:") => {
                let id = pill.trim_start_matches("pill:").to_string();
                self.open_panel_from_plus(&id, position, window, cx);
            }
            _ => self.host(action, json!({}), cx),
        }
    }

    /// Non-interactive visual mirror of the collapsed toolbar ('+' and Send) positioned in its
    /// exact collapsed slot, faded in as the box settles shut and faded out as it lifts open.
    pub(super) fn render_compact_toolbar_overlay(
        &self,
        opacity: f32,
        p: &ChatAppearance,
    ) -> AnyElement {
        let s = p.scale;
        let metrics = &*super::composer_animation::METRICS;
        let mut row = div()
            .absolute()
            .top(px(metrics.collapsed_padding_block_px * s))
            .right(px(16.0 * s))
            .h(px(
                super::composer_animation::COLLAPSED_ROW_MIN_HEIGHT_PX * s
            ))
            .flex()
            .items_center()
            .gap(px(6.0 * s))
            .opacity(opacity);
        if !self.collab_guest() {
            let issue_tint = self.snapshot["composerRow"]["terminalIssue"]
                .as_str()
                .map(|_| gpui::Hsla::from(gpui::rgb(0xf0a3a3)));
            let pressed = self.chat_menu_is_open(super::actions::MORE_ACTIONS_TRIGGER);
            let mut dots = div()
                .size(px(28.0 * s))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full();
            if pressed {
                dots = dots.bg(p.border);
            }
            dots = dots.child(
                gpui::svg()
                    .path("titlebar/plus.svg")
                    .size(px(16.0 * s))
                    .text_color(if let Some(tint) = issue_tint {
                        tint
                    } else if pressed {
                        p.control_primary
                    } else {
                        p.primary
                    }),
            );
            row = row.child(dots);
        }
        row.child(self.render_send_control_visual(p))
            .into_any_element()
    }

    fn coordinator_v2_toolbar_width(&self) -> f32 {
        let v2 = &self.snapshot["coordinatorV2"];
        if v2["eligible"] != true && v2["convertedTo"].is_object() {
            OPEN_V2_PILL_WIDTH + 6.0
        } else {
            0.0
        }
    }

    fn render_coordinator_v2_toolbar_button(
        &self,
        p: &ChatAppearance,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let v2 = &self.snapshot["coordinatorV2"];
        if !v2.is_object() || v2["eligible"] == true {
            return None;
        }
        let s = p.scale;
        let target = v2["convertedTo"].as_object()?;
        let target_pid = target.get("projectId")?.as_str()?.trim().to_string();
        let target_sid = target.get("sessionId")?.as_str()?.trim().to_string();
        if target_pid.is_empty() || target_sid.is_empty() {
            return None;
        }
        Some(
            div()
                .id("chat-coordinator-open-v2")
                .role(gpui::Role::Button)
                .aria_label("Open v2 coordinator")
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(28.0 * s))
                .px(px(9.0 * s))
                .rounded_full()
                .border(px(s))
                .border_color(p.foreground.opacity(0.14))
                .bg(p.foreground.opacity(0.03))
                .text_size(px(12.0 * s))
                .line_height(px(16.0 * s))
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .text_color(p.foreground)
                .chat_cursor_pointer()
                .hover(|style| style.bg(p.foreground.opacity(0.1)))
                .tooltip(|window, cx| {
                    crate::app::native_sidebar::tooltips::compact_card_tooltip(
                        "Open your new v2 coordinator. Open items left on this v1 backup stay silenced.".to_string(),
                        260.0,
                        window,
                        cx,
                    )
                })
                .child("Open v2")
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.host(
                        "openAgentSession",
                        json!({
                            "projectId": target_pid,
                            "sessionId": target_sid,
                        }),
                        cx,
                    );
                }))
                .into_any_element(),
        )
    }

    pub(super) fn render_toolbar(&self, p: &ChatAppearance, cx: &Context<Self>) -> AnyElement {
        // A Ghostex Collab guest's chat box: how their message is handled, and Send. Nothing the
        // owner's chat box does to the agent, its model or this computer.
        if self.collab_guest() {
            return div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap(px(8.0 * p.scale))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(12.0 * p.scale))
                        .text_color(p.muted)
                        .truncate()
                        .children(self.collab_guest_note()),
                )
                .child(self.render_send_control(p, cx))
                .into_any_element();
        }
        let mut toolbar = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.0 * p.scale));
        if !self.composer_animation.shown_collapsed()
            && let Some(v2_button) = self.render_coordinator_v2_toolbar_button(p, cx)
        {
            toolbar = toolbar.child(v2_button);
        }
        // Shut, the box is one line: '+' moves beside Send (open, it leads the row on the left,
        // `render_plus_button`).
        if self.composer_animation.shown_collapsed() {
            toolbar = toolbar.child(self.render_plus_button(p, cx));
        }
        toolbar
            .child(self.render_send_control(p, cx))
            .into_any_element()
    }

    /// The '+' at the row's left: the + menu (actions.rs `open_actions`), quiet until hovered.
    ///
    /// CDXC:SessionChat 2026-11-14 DECISION: User: the first pill's icon sits as far from the box's
    /// left border as the send/stop button sits from its right one. Since 2026-12-12 the '+' is
    /// that first control: the row pulls it left by its own inner padding (`PLUS_LEAD_IN`), so its
    /// glyph sits at the box's 16px inset, as Send's edge does on the right.
    pub(super) fn render_plus_button(&self, p: &ChatAppearance, cx: &Context<Self>) -> AnyElement {
        self.host_button("moreActions", "titlebar/plus.svg", p, cx)
    }

    pub(super) fn composer_measurement(
        &self,
        p: &ChatAppearance,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let options_width = self.option_pills_width(p, window);
        let scale = p.scale;
        // With the merged model picker there is no options pill to move into More actions.
        let has_overflow_options = (self.snapshot["optionLabels"]["showOptions"] == true
            && !self.snapshot["modelMenu"].is_object())
            || self.snapshot["contextMeter"].is_object();
        // Every control sits in the + menu (`COMPOSER_CONTROLS`), so none claims room on the row.
        let controls: Vec<Value> = Vec::new();
        // The '+' leads the options side, pulled left by its padding (`render_plus_button`).
        let options_width = options_width + (28.0 + 2.0 - PLUS_LEAD_IN) * scale;
        // Send (Dictate while the box is empty), and the "Open v2" button while it shows.
        let v2_pill = self.coordinator_v2_toolbar_width();
        let actions_width = (SEND_SIZE + v2_pill) * scale;
        let chat = cx.weak_entity();
        gpui::canvas(
            move |bounds, window, cx| {
                let measurements = json!({
                    "available":bounds.size.width.as_f32(), "options":options_width,
                    "actions":actions_width, "footerGap":8.0*scale, "actionGap":6.0*scale,
                    "clearance":16.0*scale, "hasOverflowOptions":has_overflow_options,
                    "controls":controls.clone(),
                });
                let chat = chat.clone();
                window.defer(cx, move |_, cx| {
                    let _ = chat.update(cx, |chat, cx| {
                        if chat.composer_measurements.as_ref() == Some(&measurements) {
                            return;
                        }
                        // CDXC:SessionChat 2026-10-10 WHY: while a panel slides the composer's width changes every frame, and each measurement the core hears makes it rebuild the whole thread's document, which in a very long thread made the slide stutter. The fit below is applied every frame; the core hears the width the slide settles at (the settling frame refreshes every view).
                        let sliding = crate::terminal_element::grid_resize_held();
                        if !sliding {
                            chat.composer_measurements = Some(measurements.clone());
                        }
                        // Geometry is available before the session is. Apply the fit rules
                        // immediately, including while the controller is still booting.
                        if let Ok(measured) = serde_json::from_value(measurements.clone()) {
                            let fit = json!(
                                ghostex_gx_chat_core::composer::layout::fit_composer_controls(
                                    &measured,
                                )
                            );
                            if chat.snapshot["composerOverflow"] != fit {
                                std::sync::Arc::make_mut(&mut chat.snapshot)["composerOverflow"] =
                                    fit;
                                cx.notify();
                            }
                        }
                        if chat.composer_ready && !sliding {
                            chat.invoke(
                                json!({"type":"measureComposer","measurements":measurements}),
                                cx,
                            );
                        }
                    });
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }
}
