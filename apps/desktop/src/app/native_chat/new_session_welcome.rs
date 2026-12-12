/*!
The empty transcript region: the new-session welcome and the plain empty-state copy. The
loading hold that comes before either is transcript_reveal.rs.

CDXC:SessionChat 2026-09-18 WHY:
GPUI chat used to print `emptyState.title` / `.detail` for every transcript with
no rows, so a brand new session sat on "Loading conversation… / Reading the agent
transcript." while React showed the agent mark and "What should we build with X?".
The core now projects `newSessionWelcome` and `loadingStage` (packages/gx-chat-core/src/extras/welcome.rs),
and this module renders them. The sizes below come from the React welcome's
`.ghostex-chat-new-session*` rules in packages/core-ui/styles/chat.css (deleted 2026-09-25).
*/

use super::{appearance::ChatAppearance, state::NativeChatView};
use crate::app::helpers::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, FontWeight, Hsla, IntoElement, ParentElement as _, Styled as _};
use gpui::{div, px, rgb};
use serde_json::{Value, json};

/// The headline's size (unscaled) and weight: T3's large, regular-weight question.
///
/// CDXC:SessionChat 2026-12-12 DECISION: User: "I want a UI like this [T3 Code], a simple, minimal,
/// clean UI for everything." A new chat's empty screen is T3's: no agent mark, always "What should
/// we work on?" (gx-chat-core `new_session_welcome_title`) at 28px regular, the project under it in
/// 13px semibold muted (or "No project"), the chat box right below and both centred in the pane,
/// over a faint dot field in the top-left corner (welcome_dots.rs). The starter chips and the tips
/// card leave the default view, replacing the 2026-12-06 decision (User, approved
/// `finish_in_live_chat`) that brought "clean starter tasks" back to this screen ("Explore this
/// folder", "Plan something new", "Fix a bug"). Desktop only: the user waived the phone for this
/// redesign.
const TITLE_TEXT_SIZE: f32 = 28.0;

/// Port of `getBrandAgentLogoStyle` (packages/core-ui/agent-logos.ts (deleted 2026-10-01)) against the
/// chat's own theme tokens rather than the app chrome's.
/// CDXC:SessionChat 2026-09-13 DECISION:
/// User: the GPT/Codex icon is dark in light chat. Share the palette token across model pills, account panels and agent menus instead of colouring each instance separately. The model menu's `agent_logo` (option_menu/model_menu/render.rs) still carries its own copy of the white-mark rule.
/// CDXC:Icons 2026-09-15 DECISION:
/// User: the Z.ai/ZCode logo must be black on light UI and white on dark UI, including independently themed chat.
pub(super) fn brand_logo_color(icon: &str, p: &ChatAppearance) -> Hsla {
    match icon {
        // `--ghostex-zcode-logo` (styles/theme.css) is black on light chat, white on dark.
        "zcode" => {
            if p.light {
                rgb(0x000000).into()
            } else {
                rgb(0xffffff).into()
            }
        }
        // `--ghostex-codex-logo` resolved to the foreground on the React chat's light theme.
        "codex" if p.light => p.foreground,
        _ => {
            let accent = workspace_tab_agent_icon_accent_color(icon);
            // `--ghostex-light-icon-color`: the white and near-white marks would be
            // invisible on light chat, so they take the foreground there.
            if p.light && matches!(accent, 0xffffff | 0xedecec) {
                p.foreground
            } else {
                rgb(accent).into()
            }
        }
    }
}

impl NativeChatView {
    /// Everything the chat draws when the transcript has no rows.
    pub(crate) fn render_empty_transcript_region(
        &mut self,
        state: &Value,
        p: &ChatAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let s = p.scale;
        // `.ghostex-chat-new-session`: `padding: 1.5rem 1.5rem var(--ghostex-chat-composer-overlay)`.
        // The band below already reserves its own height, so the welcome has no bottom padding of
        // its own; adding one lifts the whole block off centre.
        let region = div()
            .flex_1()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.0 * s))
            .pt(px(24.0 * s))
            .px(px(24.0 * s));

        // Ask Ghostex AI's own card in place of the mark, the headline and the tips
        // (chief_welcome.rs).
        if let Some(card) = state
            .get("chiefWelcome")
            .filter(|card| card.is_object())
            .and_then(|card| {
                serde_json::from_value::<ghostex_gx_chat_core::extras::chief_welcome::ChiefWelcome>(
                    card.clone(),
                )
                .ok()
            })
        {
            return self.render_chief_welcome(&card, p, cx);
        }

        if let Some(welcome) = state["newSessionWelcome"].as_object() {
            // The width the headline may take: the pane less the region's padding.
            let room = (self.bounds.get().size.width.as_f32() - 48.0 * s).max(0.0);
            let title = welcome
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("What should we work on?")
                .replace('\n', " ");
            let title_size = welcome_title_size(&title, room, s);
            let show_title = welcome.get("showTitle").and_then(Value::as_bool) != Some(false);
            let subtitle = show_title.then(|| self.welcome_project_label(cx)).flatten();
            // Heading and box sit together in the pane's middle: the region keeps the heading on
            // the box (render.rs gives the room under the box the same share).
            return region
                .justify_end()
                .gap(px(4.0 * s))
                .pb(px(20.0 * s))
                .when(show_title, |this| {
                    this.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_center()
                            .whitespace_nowrap()
                            .truncate()
                            .text_size(px(title_size))
                            .line_height(px(title_size * 1.25))
                            .font_weight(gpui::FontWeight::NORMAL)
                            .text_color(p.foreground)
                            .child(title),
                    )
                })
                .when_some(subtitle, |this, subtitle| {
                    this.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_center()
                            .truncate()
                            .text_size(px(13.0 * s))
                            .line_height(px(18.0 * s))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted)
                            .child(subtitle),
                    )
                })
                .into_any_element();
        }

        // `.ghostex-chat-empty-state` keeps the bottom padding the welcome drops.
        let region = region.pb(px(24.0 * s));

        /*
        A transcript that is ready but has no rows yet was React's message list with nothing in it,
        so it draws nothing rather than the empty-state copy ("Start a chat with …").
        */
        if state["view"]["kind"] == "ready" {
            return region.into_any_element();
        }

        region
            .child(
                state["emptyState"]["title"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
            .child(
                div().text_color(p.muted).child(
                    state["emptyState"]["detail"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                ),
            )
            .when(state["status"] == "error", |this| {
                this.child(
                    self.chat_button(
                        "retry-chat".into(),
                        state["emptyState"]["action"]
                            .as_str()
                            .unwrap_or("Try again")
                            .to_owned(),
                        json!({"type":"retry"}),
                        p,
                        cx,
                    ),
                )
            })
            .into_any_element()
    }

    /// The project the new chat works in, under the headline: the draft's pick, the session's
    /// project, or "No project".
    fn welcome_project_label(&self, cx: &Context<Self>) -> Option<String> {
        if self.draft_is_no_project(cx) {
            return Some(ghostex_gx_core::NO_PROJECT_NAME.to_string());
        }
        let named = |value: &Value, key: &str| {
            value[key]
                .as_str()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
        };
        self.effective_draft_tray()
            .and_then(|tray| named(&tray, "projectName"))
            .or_else(|| self.where_pill().and_then(|pill| named(pill, "project")))
            .or_else(|| self.draft_choice(cx).map(|choice| choice.label))
    }
}

/// The headline's size (scaled): `TITLE_TEXT_SIZE`, or smaller when the title, on one line, would
/// not fit `room` (about 0.54em a glyph at this weight), never under 14px.
/// CDXC:SessionChat 2026-11-20 DECISION: User, of "What should we / build with Claude?": "this
/// looks very ugly, make the text there not wrap". The headline is one line at every width; a
/// narrow chat shrinks it instead of breaking it (supersedes the 2026-09-20 two-line wrap), and
/// below 14px it ends in an ellipsis.
/// SEE-ALSO: packages/gx-chat-core/src/extras/welcome.rs (the title, no longer wrapped).
fn welcome_title_size(title: &str, room: f32, s: f32) -> f32 {
    let full = TITLE_TEXT_SIZE * s;
    let natural = title.chars().count() as f32 * 0.54 * full;
    if natural <= room || natural <= 0.0 {
        full
    } else {
        (full * room / natural).max(14.0 * s)
    }
}
