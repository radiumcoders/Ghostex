//! The terminal's circle in the strip under the chat box (box_footer_strip.rs) is the agent CLI's
//! readiness light. It comes from the session-scoped terminal-tail read the
//! `composerNotReady` card uses; the read happens on hover or focus, and again on
//! its own only while it reads not ready, so a red verdict clears itself
//! (gx-chat-core `extras/terminal_tail.rs`).
//!
//! Only a measured verdict tints the glyph: `unknown`, an unreadable screen and
//! the time before the first hover keep the inherited footer color, because the
//! daemon fails open on `unknown` and a red button would accuse a session that
//! sends fine. Colors match the React chat's
//! `.ghostex-chat-footer-control[data-terminal-ready]` (packages/core-ui/styles/chat.css until
//! 2026-09-25; the sheet was deleted 2026-11-06).

use super::{appearance::ChatAppearance, state::NativeChatView};
use crate::app::native_chat::cursor::ChatCursor as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use serde_json::json;

impl NativeChatView {
    /// The Copy Report pill beside the terminal's circle under the box (box_footer_strip.rs), drawn
    /// while the terminal reads not ready (gx-chat-core `extras/report.rs`).
    pub(super) fn copy_report_pill_shown(&self) -> bool {
        self.snapshot["terminalTail"]["readiness"] == "notReady"
    }

    pub(super) fn render_copy_report_pill(
        &self,
        p: &ChatAppearance,
        cx: &Context<Self>,
    ) -> AnyElement {
        let tint = gpui::rgb(0xf0a3a3);
        div()
            .id("copyReport")
            .role(gpui::Role::Button)
            .aria_label("Copy Report")
            .chat_cursor_pointer()
            .h(px(20.0 * p.scale))
            .px(px(8.0 * p.scale))
            .flex()
            .items_center()
            .gap(px(4.0 * p.scale))
            .rounded_full()
            .border_1()
            .border_color(p.border)
            .text_size(px(12.0 * p.scale))
            .text_color(tint)
            .hover(|style| style.bg(p.border))
            .child(
                gpui::svg()
                    .path("titlebar/copy.svg")
                    .size(px(12.0 * p.scale))
                    .text_color(tint),
            )
            .child("Copy Report")
            .tooltip(|window, cx| {
                gpui_component::tooltip::Tooltip::new(
                    "The agent's input box is not ready. Copy a report about it to send to us.",
                )
                .build(window, cx)
            })
            .on_click(cx.listener(|this, _, _, cx| this.invoke(json!({"type":"copyReport"}), cx)))
            .into_any_element()
    }
}
