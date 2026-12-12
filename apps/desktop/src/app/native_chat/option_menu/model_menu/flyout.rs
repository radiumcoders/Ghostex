use super::super::window::ChatOptionMenuPanel;
use super::style::{
    ERROR_HEIGHT, FLYOUT_WIDTH, ITEM_RADIUS, LIST_HEIGHT, Palette, ROW_GAP, TOP_HEIGHT,
    TRAIT_ROW_HEIGHT,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, svg,
};
use serde_json::{Value, json};

const HEADING_HEIGHT: f32 = 26.0;
/// `state.flyout` for a backend's side list is this plus its row, so it never names a footer button.
const SIDE_LIST_FLYOUT: usize = 10_000;
/// `state.flyout` while the agent menu (the old tab row) is open under its trigger.
pub(super) const AGENT_MENU_FLYOUT: usize = 20_000;
/// The agent menu's width; it grows for a long agent name or a "Hands off" note.
const AGENT_MENU_WIDTH: f32 = 220.0;
/// A model row's height in the list (its text, 4px above and below and the selected ring).
const MODEL_ROW_HEIGHT: f32 = 30.0;

/// A side list's anchor: the card's own left and right edges (so the list opens beside the card,
/// never over it) at the height of `row`, a frame in window coordinates; `fallback_top` when the
/// row has not been drawn yet.
fn beside_card(
    window: &Window,
    row: Option<gpui::Bounds<gpui::Pixels>>,
    fallback_top: f32,
    fallback_height: f32,
    scale: f32,
) -> gpui::Bounds<gpui::Pixels> {
    let mut anchor = window.bounds();
    match row.filter(|row| row.size.height > px(0.0)) {
        Some(row) => {
            anchor.origin.y += row.origin.y;
            anchor.size.height = row.size.height;
        }
        None => {
            anchor.origin.y += px(fallback_top * scale);
            anchor.size.height = px(fallback_height * scale);
        }
    }
    anchor
}
const CHOICES_MAX_HEIGHT: f32 = 240.0;

fn choices_height(choices: usize) -> f32 {
    let choices = choices as f32;
    (choices * TRAIT_ROW_HEIGHT + (choices - 1.0).max(0.0) * ROW_GAP).min(CHOICES_MAX_HEIGHT)
}

/// The side list's height without the 14px `open_panel_at` adds for a row menu.
pub(in crate::app::native_chat::option_menu) fn flyout_height(setting: &Value) -> f32 {
    let choices = setting["choices"].as_array().map_or(0, Vec::len);
    10.0 + HEADING_HEIGHT + ROW_GAP + choices_height(choices) - 14.0
}

impl ChatOptionMenuPanel {
    fn model_flyout_is_open(&self, index: usize, cx: &Context<Self>) -> bool {
        self.model_menu
            .as_ref()
            .is_some_and(|state| state.flyout == Some(index))
            && self.menu.read(cx).windows.len() > self.depth + 1
    }

    /// A footer button with at most two values flips to the other one; a longer list opens beside the card.
    pub(super) fn activate_model_button(
        &mut self,
        index: usize,
        secondary: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.model_menu.as_ref() else {
            return;
        };
        let traits = state.display_traits(self.menu.read(cx).model_effort.as_deref());
        let Some(setting) = traits.get(index) else {
            return;
        };
        if setting["disabled"] == true || state.view["disabled"] == true {
            return;
        }
        if !setting["toggle"].is_object() {
            self.open_model_flyout(index, window, cx);
            return;
        }
        let command = json!({
            "type": "modelMenuTrait",
            "id": setting["id"],
            "value": setting["toggle"]["value"],
            "exitPlan": setting["toggle"]["exitPlan"],
            "secondary": secondary,
        });
        self.model_menu_send(command, cx);
    }

    /// Opens the footer button's side list, or shuts it when it is the one already open.
    fn open_model_flyout(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let depth = self.depth;
        if self.model_flyout_is_open(index, cx) {
            if let Some(state) = self.model_menu.as_mut() {
                state.flyout = None;
            }
            self.menu
                .update(cx, |menu, cx| menu.truncate(depth + 1, true, cx));
            cx.notify();
            return;
        }
        let effort = self.menu.read(cx).model_effort.clone();
        let Some(state) = self.model_menu.as_mut() else {
            return;
        };
        let Some(setting) = state.display_traits(effort.as_deref()).get(index).cloned() else {
            return;
        };
        if setting["disabled"] == true
            || state.view["disabled"] == true
            || setting["choices"].as_array().is_none_or(Vec::is_empty)
        {
            return;
        }
        state.flyout = Some(index);
        state.active = state.footer_start() + index;
        let error = if state.view["error"].is_string() {
            ERROR_HEIGHT
        } else {
            0.0
        };
        let scale = self.menu.read(cx).appearance.scale;
        // Level with the setting as last drawn (a detail column row, or a button under the list).
        let drawn = state.setting_bounds.borrow().get(index).copied();
        let anchor = beside_card(
            window,
            drawn,
            1.0 + TOP_HEIGHT + error + LIST_HEIGHT,
            TRAIT_ROW_HEIGHT,
            scale,
        );
        self.menu.update(cx, |menu, cx| {
            menu.open_panel(
                vec![json!({"modelMenuFlyout":setting})],
                anchor,
                FLYOUT_WIDTH,
                depth + 1,
                cx,
            )
        });
        cx.notify();
    }

    /// Opens the side list of the backend on row `index` (fx), or shuts it when it is the one open:
    /// its models beside the card, level with the row (CDXC:AgentProviders 2026-11-29 in
    /// gx-chat-core picker/model_menu.rs).
    pub(super) fn open_model_side_list(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let depth = self.depth;
        let flyout = SIDE_LIST_FLYOUT + index;
        if self.model_flyout_is_open(flyout, cx) {
            if let Some(state) = self.model_menu.as_mut() {
                state.flyout = None;
            }
            self.menu
                .update(cx, |menu, cx| menu.truncate(depth + 1, true, cx));
            cx.notify();
            return;
        }
        let Some(state) = self.model_menu.as_mut() else {
            return;
        };
        let Some(setting) = state
            .rows()
            .get(index)
            .map(|row| row["sideList"].clone())
            .filter(Value::is_object)
        else {
            return;
        };
        if state.view["disabled"] == true || setting["choices"].as_array().is_none_or(Vec::is_empty)
        {
            return;
        }
        state.flyout = Some(flyout);
        state.active = index;
        let error = if state.view["error"].is_string() {
            ERROR_HEIGHT
        } else {
            0.0
        };
        let scale = self.menu.read(cx).appearance.scale;
        let drawn = state.row_bounds.borrow().get(&index).copied();
        let anchor = beside_card(
            window,
            drawn,
            1.0 + TOP_HEIGHT + error + 4.0 + index as f32 * MODEL_ROW_HEIGHT,
            MODEL_ROW_HEIGHT,
            scale,
        );
        self.menu.update(cx, |menu, cx| {
            menu.open_panel(
                vec![json!({"modelMenuFlyout":setting})],
                anchor,
                FLYOUT_WIDTH,
                depth + 1,
                cx,
            )
        });
        cx.notify();
    }

    /// A choice applies and only the side list closes, so the picker stays up for the next change.
    /// A model from a backend's side list is a model pick, which closes the picker as a row does.
    fn choose_model_flyout(&mut self, index: usize, secondary: bool, cx: &mut Context<Self>) {
        let Some(setting) = self.rows.first().map(|row| &row["modelMenuFlyout"]) else {
            return;
        };
        let Some(choice) = setting["choices"].get(index) else {
            return;
        };
        let depth = self.depth;
        // The Reasoning list follows the highlighted model; for any model but the one in use it only
        // sets the level that model's pick will carry.
        if let (true, Some(value)) = (setting["browse"].is_string(), choice["value"].as_str()) {
            let value = value.to_owned();
            let current = setting["browseCurrent"] == true;
            self.menu.update(cx, |menu, cx| {
                menu.model_effort = Some(value);
                if !current {
                    menu.truncate(depth, true, cx);
                    if let Some(handle) = menu.windows.get(depth.saturating_sub(1)).copied() {
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, _| window.refresh());
                        });
                    }
                }
            });
            if !current {
                return;
            }
        }
        let command = json!({
            "type": "modelMenuTrait",
            "id": setting["id"],
            "value": choice["value"],
            "exitPlan": choice["exitPlan"],
            "secondary": secondary,
        });
        let model_pick = setting["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("modelGroup:"));
        self.menu.update(cx, |menu, cx| {
            menu.dispatch(command, cx);
            if model_pick {
                menu.close(None, cx);
            } else {
                menu.truncate(depth, true, cx);
            }
        });
    }

    /// A level picked on the detail column's Reasoning slider (a click, or Left and Right on the
    /// Reasoning row): what the Reasoning list's choice does, without a list to close. For any
    /// model but the one in use it only sets the level that model's pick will carry.
    pub(super) fn set_model_level(
        &mut self,
        setting: &Value,
        choice: &Value,
        secondary: bool,
        cx: &mut Context<Self>,
    ) {
        if self.model_menu.as_ref().is_none_or(|state| state.view["disabled"] == true)
            || setting["disabled"] == true
        {
            return;
        }
        let Some(value) = choice["value"].as_str() else {
            return;
        };
        if setting["browse"].is_string() {
            let value = value.to_owned();
            self.menu.update(cx, |menu, _| menu.model_effort = Some(value));
            cx.notify();
            if setting["browseCurrent"] != true {
                return;
            }
        }
        self.model_menu_send(
            json!({
                "type": "modelMenuTrait",
                "id": setting["id"],
                "value": choice["value"],
                "exitPlan": choice["exitPlan"],
                "secondary": secondary,
            }),
            cx,
        );
    }

    /// Opens the agent menu under its trigger at the search row's right end (the old tab row: the
    /// favorites, each agent with its logo, and Add agents), or shuts it when it is open.
    pub(super) fn open_model_agent_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let depth = self.depth;
        if self.model_flyout_is_open(AGENT_MENU_FLYOUT, cx) {
            if let Some(state) = self.model_menu.as_mut() {
                state.flyout = None;
            }
            self.menu
                .update(cx, |menu, cx| menu.truncate(depth + 1, true, cx));
            cx.notify();
            return;
        }
        let Some(state) = self.model_menu.as_mut() else {
            return;
        };
        let mut rows: Vec<Value> = state.view["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tab| {
                let mut row = json!({
                    "label": tab["name"],
                    "checked": tab["active"] == true,
                    "keepOpen": true,
                    "command": {"type":"modelMenuView","tab":tab["id"],"query":""},
                });
                match tab["icon"].as_str() {
                    Some(icon) => row["icon"] = icon.into(),
                    None => row["iconPath"] = "titlebar/star-filled.svg".into(),
                }
                // CDXC:SessionChat 2026-12-12 DECISION: User: "make Ghostex's model picker like T3 Code's" ("a simple, minimal, clean UI for everything"). The agent tab row became this menu, so another agent's handoff mark (2026-09-24: "just show it on the agent icons up top") is its "Hands off" note here; model rows still carry none.
                if tab["handoff"] == true {
                    row["detail"] = "Hands off".into();
                }
                row
            })
            .collect();
        if rows.is_empty() {
            return;
        }
        if state.view["addAgent"] == true {
            rows.push(json!({"separator": true}));
            rows.push(json!({
                "iconPath": "titlebar/plus.svg",
                "label": "Add agents",
                "command": {"type":"openAgentSettings"},
            }));
        }
        state.flyout = Some(AGENT_MENU_FLYOUT);
        let rect = state.agent_bounds.get();
        let anchor = gpui::Bounds::new(window.bounds().origin + rect.origin, rect.size);
        self.menu.update(cx, |menu, cx| {
            menu.open_select_list_right_aligned(rows, anchor, AGENT_MENU_WIDTH, depth + 1, cx)
        });
        cx.notify();
    }

    fn model_flyout_cursor(&self, choices: &[Value]) -> usize {
        self.selected
            .or_else(|| choices.iter().position(|choice| choice["selected"] == true))
            .unwrap_or(0)
    }

    /// True when this panel is a side list and took the key.
    pub(in crate::app::native_chat::option_menu) fn model_flyout_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(choices) = self
            .rows
            .first()
            .and_then(|row| row["modelMenuFlyout"]["choices"].as_array())
            .cloned()
        else {
            return false;
        };
        let key = &event.keystroke;
        let cursor = self.model_flyout_cursor(&choices);
        match key.key.as_str() {
            "escape" | "left" => {
                let depth = self.depth;
                self.menu
                    .update(cx, |menu, cx| menu.truncate(depth, true, cx));
            }
            "up" | "down" | "n" | "p" if !choices.is_empty() => {
                if matches!(key.key.as_str(), "n" | "p") && !key.modifiers.control {
                    return true;
                }
                // The ends stop rather than wrap, as the picker's own list does.
                let next = if matches!(key.key.as_str(), "up" | "p") {
                    cursor.saturating_sub(1)
                } else {
                    (cursor + 1).min(choices.len() - 1)
                };
                self.selected = Some(next);
                self.scroll.scroll_to_item(next);
            }
            "enter" | "space" => self.choose_model_flyout(cursor, key.modifiers.alt, cx),
            _ => {}
        }
        true
    }

    pub(in crate::app::native_chat::option_menu) fn render_model_flyout(
        &mut self,
        setting: &Value,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let appearance = self.menu.read(cx).appearance.clone();
        let scale = appearance.scale;
        let palette = Palette::new(&appearance);
        let choices = setting["choices"].as_array().cloned().unwrap_or_default();
        let cursor = self.model_flyout_cursor(&choices);
        // Uppercase with hair spaces between the letters stands in for letter spacing, which gpui text lacks.
        let heading = setting["label"]
            .as_str()
            .unwrap_or_default()
            .to_uppercase()
            .chars()
            .map(String::from)
            .collect::<Vec<_>>()
            .join("\u{200a}");
        let mut list = div()
            .id("model-menu-flyout-choices")
            .flex()
            .flex_col()
            .gap(px(ROW_GAP * scale))
            .h(px(choices_height(choices.len()) * scale))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        for (index, choice) in choices.iter().enumerate() {
            let label = choice["label"].as_str().unwrap_or_default().to_owned();
            list = list.child(
                div()
                    .id(("model-menu-flyout-choice", index))
                    .role(gpui::Role::MenuItemRadio)
                    .aria_label(label.clone())
                    .flex_shrink_0()
                    .h(px(TRAIT_ROW_HEIGHT * scale))
                    .px(px(8.0 * scale))
                    .flex()
                    .items_center()
                    .gap(px(10.0 * scale))
                    .rounded(px(ITEM_RADIUS * scale))
                    .when(index == cursor, |row| row.bg(palette.ink(0.11)))
                    .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                        if panel.selected != Some(index) {
                            panel.selected = Some(index);
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |panel, _, _, cx| {
                        panel.choose_model_flyout(index, false, cx)
                    }))
                    // Right-click takes the other scope from a click's, where the agent can.
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |panel, _, _, cx| {
                            panel.choose_model_flyout(index, true, cx)
                        }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .when(choice["isDefault"] == true, |row| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(11.0 * scale))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(palette.muted)
                                .child("Default"),
                        )
                    })
                    .when(choice["selected"] == true, |row| {
                        row.child(
                            svg()
                                .path("titlebar/check.svg")
                                .flex_shrink_0()
                                .size(px(14.0 * scale))
                                .text_color(palette.text),
                        )
                    }),
            );
        }
        div()
            .id("chat-model-menu-flyout")
            .role(gpui::Role::Menu)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .gap(px(ROW_GAP * scale))
            .rounded(self.card_radius)
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .p(px(4.0 * scale))
            .overflow_hidden()
            .font_family(appearance.font)
            .text_color(palette.text)
            .text_size(px(13.0 * scale))
            .on_key_down(cx.listener(|panel, event, window, cx| {
                if panel.model_flyout_key(event, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex_shrink_0()
                    .h(px(HEADING_HEIGHT * scale))
                    .px(px(8.0 * scale))
                    .pt(px(8.0 * scale))
                    .text_size(px(11.0 * scale))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(palette.muted)
                    .child(heading),
            )
            .child(list)
            .into_any_element()
    }
}
