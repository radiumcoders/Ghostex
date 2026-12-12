use super::super::window::ChatOptionMenuPanel;
use super::style::{
    BUTTON_GAP, DETAIL_PAD, DETAIL_WIDTH, ERROR_HEIGHT, HINTS_HEIGHT, ITEM_RADIUS, LIST_HEIGHT,
    Palette, ROW_GAP, TOP_HEIGHT, TRAIT_ROW_HEIGHT, button_lines, has_detail_column,
};
use crate::app::helpers::ThrottledAnimationExt as _;
use crate::app::native_chat::appearance::ChatAppearance;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px, svg, uniform_list,
};
use gpui_component::ElementExt as _;
use gpui_component::input::Input;
use serde_json::{Value, json};

/// A model row's height in the list, without the gap under it.
const MODEL_ROW_HEIGHT: f32 = 28.0;
/// The Reasoning slider's track.
const SLIDER_HEIGHT: f32 = 22.0;
/// The halftone dots in the slider's filled range: their pitch and size.
const SLIDER_DOT_PITCH: f32 = 4.0;
const SLIDER_DOT: f32 = 1.5;

thread_local! {
    /// The Reasoning level last picked by a press or drag on the slider, so a drag sends each
    /// level once as the pointer crosses into it.
    static SLIDER_DRAG_LEVEL: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}
/// A usage window's meter: this many ticks, lit for what is left.
const USAGE_TICKS: usize = 10;

/// A long tooltip (a model's description, a footer button's note from the core, a "Not applied"
/// reason) wraps at this width; a shorter one sizes to its text. It is a constant, never read from
/// the window: with glass on the bubble is drawn again in the frosted tooltip window, which is only
/// as wide as the bubble itself, so a cap taken from that width came out short of the text and
/// wrapped it. The overlay still narrows the bubble to the picker's own room.
const HINT_TOOLTIP_WIDTH: f32 = 220.0;

/// An agent's brand tone; a white mark turns dark on the light surface.
fn agent_tone(icon: &str, appearance: &ChatAppearance) -> u32 {
    let color = crate::app::helpers::workspace_tab_agent_icon_accent_color(icon);
    if appearance.light && matches!(color, 0xffffff | 0xedecec) {
        0x27272a
    } else {
        color
    }
}

/// An agent's logo in its brand tone.
fn agent_logo(icon: &str, appearance: &ChatAppearance) -> gpui::Svg {
    svg()
        .path(format!("agent-icons/{icon}.svg"))
        .flex_shrink_0()
        .text_color(gpui::rgb(agent_tone(icon, appearance)))
}

/// A usage window's name the way T3 Code writes it: the 5-hour window is the Session, the 7-day
/// one Weekly, and a model's own weekly window "Weekly · Fable" (gx-chat-core names them "5h",
/// "7d" and "Fable"); any other name is kept.
fn usage_name(window: &Value) -> String {
    let name = window["name"].as_str().unwrap_or_default();
    let label = window["label"].as_str().unwrap_or_default();
    match name {
        "5h" => "Session".to_owned(),
        "7d" => "Weekly".to_owned(),
        _ if !name.is_empty() && label.starts_with(&format!("{name} 7d")) => {
            format!("Weekly \u{b7} {name}")
        }
        _ => name.to_owned(),
    }
}

impl ChatOptionMenuPanel {
    /// The search row at the card's top: the model search (on a list long enough for it, else a
    /// quiet "Models"), Fetch latest models, and the agent menu's trigger at its right end, which
    /// names the open tab with its logo.
    ///
    /// CDXC:SessionChat 2026-12-12 DECISION: User: "make Ghostex's model picker like T3 Code's" ("I want a UI like this [T3 Code], a simple, minimal, clean UI for everything"). The row of agent tabs became a menu at the search row's right end, where T3 Code has its "By provider" menu: it lists Favorites and every agent with its logo, the open one checked and another agent's tab noted "Hands off", and ends with Add agents (the old "+", Settings > Agents). Tab and Shift+Tab still step through the same tabs in the same order. Supersedes CDXC:Drafts 2026-11-30 (a tab row that scrolls sideways).
    fn render_model_top(
        &mut self,
        view: &Value,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let Some(state) = self.model_menu.as_ref() else {
            return div().into_any_element();
        };
        let search = state.search.clone();
        let agent_bounds = state.agent_bounds.clone();
        let menu_open = state.flyout == Some(super::flyout::AGENT_MENU_FLYOUT)
            && self.menu.read(cx).windows.len() > self.depth + 1;
        let tabs = view["tabs"].as_array().cloned().unwrap_or_default();
        let open_tab = tabs.iter().find(|tab| tab["active"] == true);
        let name = open_tab
            .and_then(|tab| tab["name"].as_str())
            .unwrap_or("Agents")
            .to_owned();
        let logo = match open_tab.and_then(|tab| tab["icon"].as_str()) {
            Some(icon) => agent_logo(icon, appearance)
                .size(px(13.0 * scale))
                .into_any_element(),
            None => svg()
                .path("titlebar/star-filled.svg")
                .flex_shrink_0()
                .size(px(12.0 * scale))
                .text_color(palette.star)
                .into_any_element(),
        };
        let hover = palette.ink(0.06);
        let trigger = div()
            .id("model-menu-agent")
            .role(gpui::Role::ComboBox)
            .aria_label(format!("Agent: {name}"))
            .aria_expanded(menu_open)
            .flex_shrink_0()
            .max_w(px(150.0 * scale))
            .h(px(26.0 * scale))
            .px(px(7.0 * scale))
            .mr(px(-4.0 * scale))
            .rounded(px(ITEM_RADIUS * scale))
            .flex()
            .items_center()
            .gap(px(5.0 * scale))
            .text_size(px(12.0 * scale))
            .text_color(palette.muted)
            .cursor_pointer()
            .when(menu_open, |trigger| trigger.bg(hover))
            .hover(move |style| style.bg(hover))
            .tooltip(|window, cx| {
                gpui_component::tooltip::Tooltip::new("Switch agent")
                    .keys("Tab")
                    .build(window, cx)
            })
            .on_click(cx.listener(|panel, _, window, cx| {
                cx.stop_propagation();
                panel.open_model_agent_menu(window, cx);
            }))
            .child(logo)
            .child(div().min_w_0().truncate().child(name))
            .child(
                svg()
                    .path("titlebar/chevron-down.svg")
                    .flex_shrink_0()
                    .size(px(11.0 * scale))
                    .text_color(palette.muted),
            )
            .on_prepaint(move |bounds, _, _| agent_bounds.set(bounds));
        div()
            .flex_shrink_0()
            .h(px(TOP_HEIGHT * scale))
            .px(px(10.0 * scale))
            .flex()
            .items_center()
            .gap(px(6.0 * scale))
            .border_b_1()
            .border_color(palette.ink(0.08))
            .map(|row| {
                if view["searchEnabled"] == true {
                    row.child(
                        svg()
                            .path("titlebar/search.svg")
                            .flex_shrink_0()
                            .size(px(13.0 * scale))
                            .text_color(palette.muted),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&search)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .w_full()
                                .p_0()
                                .text_size(px(13.0 * scale))
                                .text_color(palette.text)
                                .placeholder_color(palette.muted.opacity(0.6)),
                        ),
                    )
                } else {
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0 * scale))
                            .text_color(palette.muted)
                            .child("Models"),
                    )
                }
            })
            .when_some(
                self.render_model_refresh(view, scale, palette, cx),
                |row, button| row.child(button),
            )
            .child(trigger)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_model_row(
        &self,
        index: usize,
        row: &Value,
        active: bool,
        wide: bool,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if row["sideList"].is_object() {
            return self.render_model_side_list_row(index, row, active, appearance, palette, cx);
        }
        let scale = appearance.scale;
        let label = row["label"].as_str().unwrap_or_default().to_owned();
        let description = row["description"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned);
        let selected = row["selected"] == true;
        let favorite = row["favorite"] == true;
        // A "Start with <agent>" row starts an agent on its own model, so it has nothing to star.
        let starrable = row["start"] != true;
        let key = row["key"].clone();
        // The model in use names its level after its name, muted, as T3 Code's current row does.
        let level = selected
            .then(|| {
                let effort = row["effort"].as_str().filter(|effort| !effort.is_empty())?;
                row["efforts"]
                    .as_array()?
                    .iter()
                    .find(|entry| entry["value"] == effort)?["label"]
                    .as_str()
                    .map(str::to_owned)
            })
            .flatten();
        let icon = row["icon"].as_str().filter(|icon| !icon.is_empty());
        let body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0 * scale))
            .when_some(icon, |body, icon| {
                body.child(agent_logo(icon, appearance).size(px(14.0 * scale)))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.0 * scale))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(label.clone()),
            )
            .when_some(level, |body, level| {
                body.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.0 * scale))
                        .text_color(palette.muted)
                        .child(level),
                )
            });
        // CDXC:SessionChat 2026-12-12 DECISION: User: "make Ghostex's model picker like T3 Code's". A model's description is written in the detail column beside the list for the highlighted model; the info-circle that showed it on hover (2026-09-24) is kept only on a card too narrow for that column.
        let about = description.filter(|_| !wide).map(|description| {
            let about_hover = palette.ink(0.08);
            div()
                .id(("model-menu-about", index))
                .role(gpui::Role::Button)
                .aria_label(format!("About {label}"))
                .flex_shrink_0()
                .size(px(20.0 * scale))
                .rounded(px(ITEM_RADIUS * scale))
                .flex()
                .items_center()
                .justify_center()
                .opacity(if active { 1.0 } else { 0.0 })
                .hover(move |style| style.bg(about_hover))
                .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                // The picker is its own small window and a tooltip cannot draw past it, so the text wraps
                // at a width that fits inside that window instead of running off its edge on one line.
                .tooltip_stays_on_press()
                .tooltip(move |window, cx| {
                    let description = description.clone();
                    gpui_component::tooltip::Tooltip::element(move |_, _| {
                        div()
                            .max_w(px(HINT_TOOLTIP_WIDTH * scale))
                            .whitespace_normal()
                            .child(description.clone())
                    })
                    .build(window, cx)
                })
                .child(
                    svg()
                        .path("titlebar/info-circle.svg")
                        .size(px(13.0 * scale))
                        .text_color(palette.muted),
                )
        });
        let star_hover = palette.ink(0.08);
        let item = div()
            .id(("model-menu-row", index))
            .role(gpui::Role::MenuItemRadio)
            .aria_label(label)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .h(px(MODEL_ROW_HEIGHT * scale))
            .pl(px(8.0 * scale))
            .pr(px(4.0 * scale))
            .rounded(px(ITEM_RADIUS * scale))
            .flex()
            .items_center()
            .gap(px(8.0 * scale))
            .when(active, |item| item.bg(palette.ink(0.07)))
            // Hover moves the keyboard cursor instead of painting its own wash, so two rows never look lit.
            // The detail column keeps the hovered model while the pointer goes on to its settings.
            .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                if let Some(state) = panel.model_menu.as_mut()
                    && state.active != index
                {
                    state.active = index;
                    state.last_row = state
                        .rows()
                        .get(index)
                        .and_then(|row| row["key"].as_str())
                        .map(str::to_owned);
                    cx.notify();
                }
            }))
            // A click keeps its old meaning; it carries a level only when the keyboard or the Reasoning list moved one.
            // CDXC:SessionChat 2026-10-17 WHY: a pick by mouse closes the pop-up as Enter does and as the phone's sheet does; it used to leave the pop-up open over the composer until the model pill was clicked again.
            .on_click(cx.listener(move |panel, _, _, cx| {
                let effort = panel.model_menu_browsed_effort(index, cx);
                if panel.model_menu_pick(index, false, effort, cx) {
                    panel.menu.update(cx, |menu, cx| menu.close(None, cx));
                }
            }))
            // Right-click takes the other scope from a click's (Settings > Chat > Picking a model), where the agent can.
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |panel, _, _, cx| {
                    let effort = panel.model_menu_browsed_effort(index, cx);
                    if panel.model_menu_pick(index, true, effort, cx) {
                        panel.menu.update(cx, |menu, cx| menu.close(None, cx));
                    }
                }),
            )
            .child(body)
            .children(about)
            .when(selected, |item| {
                item.child(
                    svg()
                        .path("titlebar/check.svg")
                        .flex_shrink_0()
                        .size(px(13.0 * scale))
                        .text_color(palette.text),
                )
            })
            // The binding is Option/Alt plus the row's number (`keys.rs`), so the label says Alt.
            .when_some(row["shortcut"].as_u64(), |item, slot| {
                item.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.5 * scale))
                        .text_color(palette.muted)
                        .child(if crate::app::native_chat::keyboard::chat_mac_keys() {
                            format!("⌥{slot}")
                        } else {
                            format!("Alt+{slot}")
                        }),
                )
            })
            // A starred row keeps its star lit; the others show theirs only under the cursor.
            .when(starrable, |item| {
                item.child(
                    div()
                        .id(("model-menu-star", index))
                        .role(gpui::Role::Button)
                        .aria_label(if favorite { "Remove star" } else { "Star" })
                        .flex_shrink_0()
                        .size(px(20.0 * scale))
                        .rounded(px(ITEM_RADIUS * scale))
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(if favorite || active { 1.0 } else { 0.0 })
                        .hover(move |style| style.bg(star_hover))
                        .on_mouse_down(gpui::MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |panel, _, _, cx| {
                            cx.stop_propagation();
                            panel
                                .model_menu_send(json!({"type":"modelMenuFavorite","key":key}), cx);
                        }))
                        .child(
                            svg()
                                .path(if favorite {
                                    "titlebar/star-filled.svg"
                                } else {
                                    "titlebar/star.svg"
                                })
                                .size(px(12.0 * scale))
                                .text_color(if favorite {
                                    palette.star
                                } else {
                                    palette.muted
                                }),
                        ),
                )
            });
        // The list measures one item for all of them, so the gap between rows is each item's own padding.
        div()
            .pb(px(ROW_GAP * scale))
            .child(item)
            .into_any_element()
    }

    fn render_model_traits(
        &self,
        view: &Value,
        traits: &[Value],
        active: usize,
        shake: f32,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let scale = appearance.scale;
        if traits.is_empty() {
            return None;
        }
        let rows = super::state::footer_start(view);
        let open = self
            .model_menu
            .as_ref()
            .and_then(|state| state.flyout)
            .filter(|_| self.menu.read(cx).windows.len() > self.depth + 1);
        let mut tray = div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(palette.ink(0.08))
            .p(px(4.0 * scale))
            .flex()
            .flex_col()
            .gap(px(BUTTON_GAP * scale));
        let per_line = button_lines(traits.len()).1.max(1);
        let setting_bounds = self
            .model_menu
            .as_ref()
            .map(|state| state.setting_bounds.clone())
            .unwrap_or_default();
        for (line, settings) in traits.chunks(per_line).enumerate() {
            let mut buttons = div().flex().gap(px(BUTTON_GAP * scale));
            for (offset, setting) in settings.iter().enumerate() {
                let index = line * per_line + offset;
                let disabled = setting["disabled"] == true || view["disabled"] == true;
                let label = setting["label"].as_str().unwrap_or_default().to_owned();
                let value = setting["valueLabel"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                let icon = match setting["icon"].as_str() {
                    Some("reasoning") => Some("titlebar/brain.svg"),
                    Some("context") => Some("titlebar/chart-bar.svg"),
                    Some("fast") => Some("titlebar/bolt.svg"),
                    Some("account") => Some("titlebar/user.svg"),
                    _ => None,
                };
                let letter = setting["icon"]
                    .as_str()
                    .and_then(super::keys::button_letter);
                let shaking = setting["id"] == "effort" && shake != 0.0;
                // Fast mode reads as a switch: lit in the pill's marker tone when on, dimmed when off.
                let fast = setting["icon"] == "fast";
                let on = fast
                    && setting["choices"].as_array().is_some_and(|choices| {
                        choices
                            .iter()
                            .any(|choice| choice["selected"] == true && choice["label"] == "On")
                    });
                let tone = if on {
                    palette.on
                } else if fast {
                    palette.muted
                } else {
                    palette.text
                };
                let lit = open == Some(index) || active == rows + index;
                // The value stays in the accessible name; the tooltip of a lettered button names
                // only the button, with its key as a key cap (CDXC:SessionChat 2026-12-12 below).
                let spoken = match (value.is_empty(), letter) {
                    (true, _) => label.clone(),
                    (false, Some(letter)) => format!("{label}: {value}, shortcut {letter}"),
                    (false, None) => format!("{label}: {value}"),
                };
                let tooltip = if value.is_empty() || letter.is_some() {
                    label.clone()
                } else {
                    format!("{label}: {value}")
                };
                // The core's note (Codex keeps Fast for new sessions) is a corner ⓘ on the icon and
                // a line in the tooltip, so the row gets no wider.
                let hint = setting["hint"].as_str().map(str::to_owned);
                let tooltip = match &hint {
                    Some(hint) => format!("{tooltip}\n{hint}"),
                    None => tooltip,
                };
                let wraps = hint.is_some();
                // CDXC:SessionChat 2026-09-24 DECISION:
                // User: the footer's values ("Default", "Medium") must not be cut short. Reasoning, Context Window and Fast keep their full width and grow into the spare room; only the Account button and labelled option buttons give way and truncate.
                let keeps_width = matches!(
                    setting["icon"].as_str(),
                    Some("reasoning" | "context" | "fast")
                );
                buttons = buttons.child(
                    div()
                        .id(("model-menu-setting", index))
                        .role(gpui::Role::MenuItem)
                        .aria_label(spoken)
                        .aria_expanded(open == Some(index))
                        .flex_auto()
                        .map(|button| {
                            if keeps_width {
                                button.flex_shrink_0()
                            } else {
                                button.min_w_0()
                            }
                        })
                        .h(px(TRAIT_ROW_HEIGHT * scale))
                        .px(px(6.0 * scale))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0 * scale))
                        .rounded(px(ITEM_RADIUS * scale))
                        .text_size(px(12.0 * scale))
                        .opacity(if disabled { 0.42 } else { 1.0 })
                        .when(lit, |button| button.bg(palette.ink(0.11)))
                        .when(shaking, |button| button.relative().left(px(shake * scale)))
                        // CDXC:SessionChat 2026-12-12 DECISION: User (W406, Q1466) picked "Key cap after the label" for the Reasoning, Context and Fast tooltips, noting "remove the word \": High\"": the tooltip names the button ("Reasoning") with its hotkey as the app's key cap on the right, and no value, which the button already shows.
                        .tooltip(move |window, cx| {
                            let keys = letter.unwrap_or_default();
                            if wraps {
                                // The picker is its own small window, so a long note wraps inside it.
                                let tooltip = tooltip.clone();
                                gpui_component::tooltip::Tooltip::element(move |_, _| {
                                    div()
                                        .max_w(px(HINT_TOOLTIP_WIDTH * scale))
                                        .whitespace_normal()
                                        .child(tooltip.clone())
                                })
                                .keys(keys)
                                .build(window, cx)
                            } else {
                                gpui_component::tooltip::Tooltip::new(tooltip.clone())
                                    .keys(keys)
                                    .build(window, cx)
                            }
                        })
                        .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                            if let Some(state) = panel.model_menu.as_mut()
                                && state.active != rows + index
                            {
                                state.active = rows + index;
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |panel, _, window, cx| {
                            panel.activate_model_button(index, false, window, cx)
                        }))
                        // Right-click takes the other scope from a click's, where the agent can.
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |panel, _, window, cx| {
                                panel.activate_model_button(index, true, window, cx)
                            }),
                        )
                        .map(|button| match icon {
                            Some(path) => button.child(
                                div()
                                    .relative()
                                    .flex_shrink_0()
                                    .child(
                                        svg()
                                            .path(path)
                                            .size(px(14.0 * scale))
                                            .text_color(if on { palette.on } else { palette.muted })
                                            .when(fast && !on, |icon| icon.opacity(0.6)),
                                    )
                                    // CDXC:SessionChat 2026-12-12 DECISION: User (W406, on the R / C / F circles): "don't show the R letter on the button itself please just show it in the tooltip when hovering. and remove empty space between icon and text". The buttons draw no hotkey letter and keep only the usual gap between icon and value; the letter is named in the button's tooltip only.
                                    .when(hint.is_some(), |icon| {
                                        icon.child(
                                            svg()
                                                .absolute()
                                                .right(px(-6.0 * scale))
                                                .top(px(-5.0 * scale))
                                                .path("titlebar/info-circle.svg")
                                                .size(px(9.0 * scale))
                                                .text_color(palette.muted),
                                        )
                                    }),
                            ),
                            None => button.child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(palette.muted)
                                    .child(label.clone()),
                            ),
                        })
                        .child(div().min_w_0().truncate().text_color(tone).child(value))
                        .on_prepaint({
                            let setting_bounds = setting_bounds.clone();
                            move |bounds, _, _| record_bounds(&setting_bounds, index, bounds)
                        }),
                );
            }
            tray = tray.child(buttons);
        }
        Some(tray.into_any_element())
    }

    /// A backend's row (fx): its name, lit while it holds the session's model, and a chevron; a
    /// click, Enter or Right opens its models beside the card.
    fn render_model_side_list_row(
        &self,
        index: usize,
        row: &Value,
        active: bool,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let label = row["label"].as_str().unwrap_or_default().to_owned();
        let selected = row["selected"] == true;
        let row_bounds = self
            .model_menu
            .as_ref()
            .map(|state| state.row_bounds.clone())
            .unwrap_or_default();
        // CDXC:SessionChat 2026-11-30 DECISION: User: "Make each agent family have the full row always, and the chevron to the right should be on the rightmost side, right-aligned." A backend's row, its hover and its highlight span the list's width like a model row, with the chevron at the right edge.
        let item = div()
            .id(("model-menu-side-list", index))
            .role(gpui::Role::MenuItem)
            .aria_label(label.clone())
            .w_full()
            .h(px(MODEL_ROW_HEIGHT * scale))
            .px(px(8.0 * scale))
            .rounded(px(ITEM_RADIUS * scale))
            .flex()
            .items_center()
            .gap(px(8.0 * scale))
            .when(active, |item| item.bg(palette.ink(0.07)))
            .on_prepaint(move |bounds, _, _| {
                row_bounds.borrow_mut().insert(index, bounds);
            })
            .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                if let Some(state) = panel.model_menu.as_mut()
                    && state.active != index
                {
                    state.active = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.open_model_side_list(index, window, cx)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.0 * scale))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(label),
            )
            // The backend holding the session's model is checked, as a model row in use is.
            .when(selected, |item| {
                item.child(
                    svg()
                        .path("titlebar/check.svg")
                        .flex_shrink_0()
                        .size(px(13.0 * scale))
                        .text_color(palette.text),
                )
            })
            .child(
                svg()
                    .path("titlebar/chevron-right.svg")
                    .flex_shrink_0()
                    .size(px(12.0 * scale))
                    .text_color(palette.muted),
            );
        // Wrapped like a model row (`render_model_row`), so it fills the list's width and keeps
        // the rows' gap.
        div()
            .w_full()
            .pb(px(ROW_GAP * scale))
            .child(item)
            .into_any_element()
    }

    /// The tab's Legacy models toggle, drawn as T3 Code's "Show more": pinned under the list while
    /// it is shut, and drawn in the list right after the current models, as "Show less" with its
    /// models under it, while it is open. It is one stop of the keyboard cursor (`index`, `lit`
    /// when the cursor is on it), so Up and Down reach it and Enter or Right opens it.
    ///
    /// CDXC:SessionChat 2026-12-12 DECISION: User: "make Ghostex's model picker like T3 Code's". The Legacy models row reads "Show more" with its count while shut and "Show less" while open (the phone keeps the core's "Legacy models" label); where it sits and what it lists are unchanged (CDXC:AgentModelCatalog 2026-11-12).
    #[allow(clippy::too_many_arguments)]
    fn render_model_legacy_toggle(
        &self,
        legacy: &serde_json::Map<String, Value>,
        index: usize,
        lit: bool,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let open = legacy.get("open") == Some(&Value::Bool(true));
        let title = legacy
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let count = legacy.get("count").and_then(Value::as_u64).unwrap_or(0);
        let aria = if open {
            format!("Show less: hide {title}")
        } else {
            format!("Show more: {title}, {count}")
        };
        let hover = palette.ink(0.06);
        div()
            .id("model-menu-legacy")
            .role(gpui::Role::Button)
            .aria_label(aria)
            .aria_expanded(open)
            .flex_shrink_0()
            // Shut, it sits under the list and lines up with its rows; open, it is a row of the
            // list (which pads its rows itself) and fills a model row's height.
            .when(!open, |row| {
                row.mx(px(4.0 * scale))
                    .mt(px(2.0 * scale))
                    .h(px(26.0 * scale))
            })
            .when(open, |row| row.w_full().h(px(MODEL_ROW_HEIGHT * scale)))
            .px(px(8.0 * scale))
            .rounded(px(ITEM_RADIUS * scale))
            .flex()
            .items_center()
            .gap(px(6.0 * scale))
            .text_size(px(12.5 * scale))
            .text_color(palette.muted)
            .when(lit, |row| row.bg(hover))
            .hover(move |style| style.bg(hover))
            // Hover moves the keyboard cursor here, as it does over a model.
            .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                if let Some(state) = panel.model_menu.as_mut()
                    && state.active != index
                {
                    state.active = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |panel, _, _, cx| {
                panel.model_menu_send(json!({"type":"modelMenuView","legacyOpen":!open}), cx);
            }))
            .child(if open { "Show less" } else { "Show more" })
            .when(!open && count > 0, |row| {
                row.child(
                    div()
                        .text_size(px(11.5 * scale))
                        .text_color(palette.muted.opacity(0.7))
                        .child(count.to_string()),
                )
            })
            .into_any_element()
    }

    /// Fetch latest models, at the right end of the search row: the core's `refresh` says whether
    /// the open tab's agent can be read again, whether it is being read, and the tooltip
    /// (packages/gx-chat-core/src/menus/picker/refresh.rs). The search text, the open tab and the
    /// highlighted row stay as they are while the new list arrives.
    fn render_model_refresh(
        &self,
        view: &Value,
        scale: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let refresh = view["refresh"].as_object()?;
        let available = refresh.get("available") == Some(&Value::Bool(true));
        let busy = refresh.get("busy") == Some(&Value::Bool(true));
        let tooltip = refresh
            .get("tooltip")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let tab = view["tab"].clone();
        let hover = palette.ink(0.08);
        let icon = svg().size(px(14.0 * scale)).text_color(if available {
            palette.muted
        } else {
            palette.muted.opacity(0.4)
        });
        let icon = if busy {
            icon.path("titlebar/loader2.svg")
                .with_throttled_animation(
                    "model-menu-refresh-spinner",
                    std::time::Duration::from_millis(900),
                    |svg, delta| {
                        svg.with_transformation(gpui::Transformation::rotate(gpui::radians(
                            delta * std::f32::consts::TAU,
                        )))
                    },
                )
                .into_any_element()
        } else {
            icon.path("titlebar/refresh.svg").into_any_element()
        };
        let label = tooltip.clone();
        Some(
            div()
                .id("model-menu-refresh")
                .role(gpui::Role::Button)
                .aria_label(label)
                .flex_shrink_0()
                .size(px(26.0 * scale))
                .rounded(px(ITEM_RADIUS * scale))
                .flex()
                .items_center()
                .justify_center()
                .when(available && !busy, |button| {
                    button
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(move |panel, _, _, cx| {
                            cx.stop_propagation();
                            panel.model_menu_send(
                                json!({"type":"modelMenuRefresh","tab":tab.clone()}),
                                cx,
                            );
                        }))
                })
                .tooltip(move |window, cx| {
                    let tooltip = tooltip.clone();
                    // CDXC:Tooltips 2026-11-21 DECISION:
                    // User: the "Fetch latest models" tooltip wrapped onto two lines; it must stay on one. A short tooltip sizes to its text and only the long reason of a fixed-list agent wraps, at `HINT_TOOLTIP_WIDTH`. The cap is a constant here, not `hint_tooltip_width`: with glass on the bubble is drawn again in the frosted tooltip window, which is only as wide as the bubble itself, so a cap read from that window's width came out 8px short of the text and wrapped it. The overlay still narrows the bubble to the picker's own room.
                    gpui_component::tooltip::Tooltip::element(move |_, _| {
                        div()
                            .max_w(px(HINT_TOOLTIP_WIDTH * scale))
                            .whitespace_normal()
                            .child(tooltip.clone())
                    })
                    .build(window, cx)
                })
                .child(icon)
                .into_any_element(),
        )
    }

    /// The detail column beside the list, for the highlighted model (else the one the cursor last
    /// rested on, else the one in use): its logo and name, its description, the session account's
    /// usage while it is a model of the session's own agent, then the settings: the Reasoning slider
    /// and a row per other setting (Context window, Fast mode with its switch, Account).
    #[allow(clippy::too_many_arguments)]
    fn render_model_detail(
        &self,
        view: &Value,
        traits: &[Value],
        active: usize,
        shake: f32,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let Some(state) = self.model_menu.as_ref() else {
            return div().into_any_element();
        };
        let row = state.browsed_row().cloned();
        let side = state.side.clone();
        let footer = state.footer_start();
        let mut column = div()
            .id("model-menu-detail")
            .flex_shrink_0()
            .w(px(DETAIL_WIDTH * scale))
            .h_full()
            .border_l_1()
            .border_color(palette.ink(0.08))
            .p(px(DETAIL_PAD * scale))
            .flex()
            .flex_col()
            .gap(px(4.0 * scale))
            .overflow_y_scroll();
        if let Some(row) = &row {
            let icon = row["icon"].as_str().filter(|icon| !icon.is_empty());
            column = column.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0 * scale))
                    .when_some(icon, |header, icon| {
                        header.child(agent_logo(icon, appearance).size(px(15.0 * scale)))
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.0 * scale))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(row["label"].as_str().unwrap_or_default().to_owned()),
                    ),
            );
            if let Some(description) = row["description"]
                .as_str()
                .map(str::trim)
                .filter(|text| !text.is_empty())
            {
                column = column.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.0 * scale))
                        .line_height(px(16.0 * scale))
                        .text_color(palette.muted)
                        // GPUI only clamps when the text also asks for an ellipsis.
                        .line_clamp(3)
                        .text_ellipsis()
                        .child(description.to_owned()),
                );
            }
            // The usage Ghostex reads for the session's signed-in account belongs to the agent the
            // session runs, so another agent's model shows none.
            let own_agent = !side["provider"].is_null() && row["provider"] == side["provider"];
            if own_agent
                && let Some(usage) = render_usage(&side["usage"], icon, appearance, palette)
            {
                column = column.child(usage);
            }
        }
        let setting_bounds = state.setting_bounds.clone();
        let open = state
            .flyout
            .filter(|_| self.menu.read(cx).windows.len() > self.depth + 1);
        if !traits.is_empty() {
            column = column.child(
                div()
                    .flex_shrink_0()
                    .my(px(4.0 * scale))
                    .h(px(1.0))
                    .bg(palette.ink(0.08)),
            );
        }
        for (index, setting) in traits.iter().enumerate() {
            let lit = open == Some(index) || active == footer + index;
            let disabled = setting["disabled"] == true || view["disabled"] == true;
            let bounds = setting_bounds.clone();
            let row = self
                .render_model_setting_row(index, setting, lit, disabled, appearance, palette, cx)
                .on_prepaint(move |rect, _, _| record_bounds(&bounds, index, rect));
            column = column.child(row);
            if setting["id"] == "effort" {
                let shaking = shake != 0.0;
                column = column.child(
                    self.render_reasoning_slider(setting, disabled, appearance, palette, cx)
                        .when(shaking, |slider| slider.relative().left(px(shake * scale))),
                );
            }
        }
        column.into_any_element()
    }

    /// One setting in the detail column: its icon and name, then its value; Fast mode draws the
    /// app's switch instead. A click, Enter or its letter flips a two-value setting and opens the
    /// others' list beside the card (`activate_model_button`), as the old footer buttons did; the
    /// letter is named in the tooltip (CDXC:SessionChat 2026-12-12 in `render_model_traits`).
    #[allow(clippy::too_many_arguments)]
    fn render_model_setting_row(
        &self,
        index: usize,
        setting: &Value,
        lit: bool,
        disabled: bool,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let scale = appearance.scale;
        let rows = self
            .model_menu
            .as_ref()
            .map_or(0, |state| state.footer_start());
        let label = setting["label"].as_str().unwrap_or_default().to_owned();
        let value = setting["valueLabel"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let reasoning = setting["id"] == "effort";
        let icon = match setting["icon"].as_str() {
            Some("context") => Some("titlebar/chart-bar.svg"),
            Some("fast") => Some("titlebar/bolt.svg"),
            Some("account") => Some("titlebar/user.svg"),
            _ => None,
        };
        let letter = setting["icon"]
            .as_str()
            .and_then(super::keys::button_letter);
        let fast = setting["icon"] == "fast";
        let on = fast
            && setting["choices"].as_array().is_some_and(|choices| {
                choices
                    .iter()
                    .any(|choice| choice["selected"] == true && choice["label"] == "On")
            });
        // A setting with a list (not a two-value flip) shows it opens one.
        let opens_list = !setting["toggle"].is_object() && !fast;
        let spoken = match (value.is_empty(), letter) {
            (true, _) => label.clone(),
            (false, Some(letter)) => format!("{label}: {value}, shortcut {letter}"),
            (false, None) => format!("{label}: {value}"),
        };
        let hint = setting["hint"].as_str().map(str::to_owned);
        let tooltip = match &hint {
            Some(hint) => format!("{label}\n{hint}"),
            None => label.clone(),
        };
        let wraps = hint.is_some();
        let mut row = div()
            .id(("model-menu-detail-setting", index))
            .role(if fast {
                gpui::Role::Switch
            } else {
                gpui::Role::MenuItem
            })
            .aria_label(spoken)
            .when(fast, |row| {
                row.aria_toggled(if on {
                    gpui::Toggled::True
                } else {
                    gpui::Toggled::False
                })
            })
            .flex_shrink_0()
            .relative()
            .h(px((if reasoning { 26.0 } else { TRAIT_ROW_HEIGHT }) * scale))
            .mx(px(-6.0 * scale))
            .px(px(6.0 * scale))
            .rounded(px(ITEM_RADIUS * scale))
            .flex()
            .items_center()
            .gap(px(8.0 * scale))
            .text_size(px(12.5 * scale))
            .opacity(if disabled { 0.42 } else { 1.0 })
            .when(lit, |row| row.bg(palette.ink(0.07)))
            .tooltip(move |window, cx| {
                let keys = letter.unwrap_or_default();
                if wraps {
                    let tooltip = tooltip.clone();
                    gpui_component::tooltip::Tooltip::element(move |_, _| {
                        div()
                            .max_w(px(HINT_TOOLTIP_WIDTH * scale))
                            .whitespace_normal()
                            .child(tooltip.clone())
                    })
                    .keys(keys)
                    .build(window, cx)
                } else {
                    gpui_component::tooltip::Tooltip::new(tooltip.clone())
                        .keys(keys)
                        .build(window, cx)
                }
            })
            .on_mouse_move(cx.listener(move |panel, _, _, cx| {
                if let Some(state) = panel.model_menu.as_mut()
                    && state.active != rows + index
                {
                    state.active = rows + index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.activate_model_button(index, false, window, cx)
            }))
            // Right-click takes the other scope from a click's, where the agent can.
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |panel, _, window, cx| {
                    panel.activate_model_button(index, true, window, cx)
                }),
            );
        if let Some(path) = icon {
            row = row.child(
                svg()
                    .path(path)
                    .flex_shrink_0()
                    .size(px(14.0 * scale))
                    .text_color(palette.muted),
            );
        }
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(palette.text)
                .child(label),
        );
        if hint.is_some() {
            row = row.child(
                svg()
                    .path("titlebar/info-circle.svg")
                    .flex_shrink_0()
                    .size(px(11.0 * scale))
                    .text_color(palette.muted),
            );
        }
        if fast {
            use crate::app::window::native_modal_kit::{SwitchOff, SwitchShape, draw_switch};
            row = row.child(draw_switch(
                SwitchShape::SMALL.scaled(scale),
                SwitchOff {
                    track: palette
                        .ink(if palette.light { 0.144 } else { 0.135 })
                        .into(),
                    edge: None,
                    thumb: palette.surface.into(),
                },
                palette.light,
                on,
                disabled,
            ));
        } else {
            row = row.child(
                div()
                    .flex_shrink_0()
                    .max_w(px(110.0 * scale))
                    .truncate()
                    .when(reasoning, |value| {
                        value.font_weight(gpui::FontWeight::SEMIBOLD)
                    })
                    .text_color(if reasoning {
                        palette.text
                    } else {
                        palette.muted
                    })
                    .child(value),
            );
            if opens_list && !reasoning {
                row = row.child(
                    svg()
                        .path("titlebar/chevron-right.svg")
                        .flex_shrink_0()
                        .size(px(11.0 * scale))
                        .text_color(palette.muted),
                );
            }
        }
        row
    }

    /// The Reasoning slider: the levels the highlighted model offers (the Reasoning list's choices,
    /// Default and Off included where the agent has them) as one bar, filled with a halftone up to
    /// the level picked, a thumb there and a tick at each level beyond it. A click on a level picks
    /// it (`set_model_level`); Left and Right on the Reasoning row move it.
    ///
    /// CDXC:SessionChat 2026-12-12 DECISION: User: "make Ghostex's model picker like T3 Code's". The Reasoning button's levels are T3 Code's Reasoning slider in the detail column, with the same levels and the same meaning as its list (a model not in use only takes the level for its pick); the list still opens from the Reasoning row, Enter or R.
    fn render_reasoning_slider(
        &self,
        setting: &Value,
        disabled: bool,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let scale = appearance.scale;
        let choices = setting["choices"].as_array().cloned().unwrap_or_default();
        let levels = choices.len();
        let at = choices.iter().position(|choice| choice["selected"] == true);
        // The column's inner width, which the dots are laid out across.
        let width = DETAIL_WIDTH - 2.0 * DETAIL_PAD - 1.0;
        let filled = match at {
            Some(at) if levels > 0 => width * (at + 1) as f32 / levels as f32,
            _ => 0.0,
        };
        let mut track = div()
            .id("model-menu-reasoning-slider")
            .role(gpui::Role::Slider)
            .aria_label(format!(
                "Reasoning: {}",
                setting["valueLabel"].as_str().unwrap_or_default()
            ))
            .relative()
            .w(px(width * scale))
            .h(px(SLIDER_HEIGHT * scale))
            .rounded(px(6.0 * scale))
            .bg(palette.ink(0.07))
            .overflow_hidden();
        if filled > 0.0 {
            // The halftone: a dot grid over the filled range that thins out toward the thumb.
            let columns = ((filled - 6.0) / SLIDER_DOT_PITCH).floor().max(0.0) as usize;
            let lines = ((SLIDER_HEIGHT - 4.0) / SLIDER_DOT_PITCH).floor() as usize;
            let mut fill = div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(px(filled * scale))
                .bg(palette.range);
            for column in 0..columns {
                let fade = 1.0 - column as f32 / columns.max(1) as f32;
                for line in 0..lines {
                    // Every other line is offset half a pitch, as a halftone screen is.
                    let x = 3.0
                        + column as f32 * SLIDER_DOT_PITCH
                        + if line % 2 == 1 {
                            SLIDER_DOT_PITCH / 2.0
                        } else {
                            0.0
                        };
                    fill = fill.child(
                        div()
                            .absolute()
                            .left(px(x * scale))
                            .top(px((3.0 + line as f32 * SLIDER_DOT_PITCH) * scale))
                            .size(px(SLIDER_DOT * scale))
                            .rounded_full()
                            .bg(palette.range_thumb.opacity(0.08 + 0.22 * fade)),
                    );
                }
            }
            track = track.child(fill);
        }
        // A tick at each level past the one picked.
        let first_tick = at.map_or(1, |at| at + 1);
        for level in first_tick..levels {
            let x = width * level as f32 / levels as f32;
            track = track.child(
                div()
                    .absolute()
                    .left(px(x * scale))
                    .top(px((SLIDER_HEIGHT - 8.0) / 2.0 * scale))
                    .w(px(1.0))
                    .h(px(8.0 * scale))
                    .bg(palette.ink(0.22)),
            );
        }
        if filled > 0.0 {
            track = track.child(
                div()
                    .absolute()
                    .left(px((filled - 7.0).max(0.0) * scale))
                    .top(px(3.0 * scale))
                    .w(px(6.0 * scale))
                    .h(px((SLIDER_HEIGHT - 6.0) * scale))
                    .rounded(px(2.0 * scale))
                    .bg(palette.range_thumb)
                    .border_1()
                    .border_color(palette.range),
            );
        }
        // A level's stretch of the bar picks it, on press and while dragged across.
        // CDXC:SessionChat 2026-12-12 DECISION: User: "i cant slide the slider". Pressing a level
        // picks it, and dragging with the button held picks each level the pointer crosses, as
        // T3 Code's slider does; each level is sent once per crossing.
        if !disabled && levels > 0 {
            for (index, choice) in choices.into_iter().enumerate() {
                let setting = setting.clone();
                let drag_setting = setting.clone();
                let drag_choice = choice.clone();
                let label = choice["label"].as_str().unwrap_or_default().to_owned();
                track = track.child(
                    div()
                        .id(("model-menu-reasoning-level", index))
                        .absolute()
                        .top_0()
                        .h_full()
                        .left(px(width * index as f32 / levels as f32 * scale))
                        .w(px(width / levels as f32 * scale))
                        .cursor_pointer()
                        .tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(label.clone()).build(window, cx)
                        })
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |panel, _, _, cx| {
                                SLIDER_DRAG_LEVEL.with(|level| level.set(Some(index)));
                                cx.stop_propagation();
                                panel.set_model_level(&setting, &choice, false, cx)
                            }),
                        )
                        .on_mouse_move(cx.listener(
                            move |panel, event: &gpui::MouseMoveEvent, _, cx| {
                                if event.pressed_button != Some(gpui::MouseButton::Left)
                                    || SLIDER_DRAG_LEVEL.with(|level| level.get()) == Some(index)
                                {
                                    return;
                                }
                                SLIDER_DRAG_LEVEL.with(|level| level.set(Some(index)));
                                panel.set_model_level(&drag_setting, &drag_choice, false, cx)
                            },
                        )),
                );
            }
        }
        div()
            .flex_shrink_0()
            .pb(px(6.0 * scale))
            .opacity(if disabled { 0.42 } else { 1.0 })
            .child(track)
    }

    /// The model picker: the list column (search row, models, Show more) and, when the card is
    /// wide enough, the detail column beside it, over a footer with the key reminder and the
    /// access mode.
    ///
    /// CDXC:SessionChat 2026-12-12 DECISION: User, sharing T3 Code's model picker: "make Ghostex's model picker like T3 Code's" (and earlier "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything"). One card in T3 Code's shape: the search row with the agent menu at its right (the old tab row), a plain list whose rows lead with the agent's logo and end with a check on the model in use (its level muted after its name), the Option+number shortcut and a star; Legacy models as "Show more"; a detail column for the highlighted model (description, the session account's usage, the Reasoning slider and the other settings as rows and a switch); and the access mode at the footer's right, which opens the Mode menu. A card too narrow for the detail column keeps the row of setting buttons under the list. Desktop only: the user waived the rule that the phone's sheet changes with it. Every key, click and right-click keeps its meaning.
    pub(in crate::app::native_chat::option_menu) fn render_model_menu(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let appearance = self.menu.read(cx).appearance.clone();
        let scale = appearance.scale;
        let palette = Palette::new(&appearance);
        // A tab picked from the agent menu empties the search field, which needs the window.
        if let Some(state) = self.model_menu.as_mut()
            && std::mem::take(&mut state.clear_search)
        {
            let search = state.search.clone();
            if !search.read(cx).value().is_empty() {
                search.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
        let wide = has_detail_column(window.bounds().size.width.as_f32() / scale);
        let Some(state) = self.model_menu.as_ref() else {
            return div().into_any_element();
        };
        let view = state.view.clone();
        let active = state.active;
        let traits = state.display_traits(self.menu.read(cx).model_effort.as_deref());
        state
            .setting_bounds
            .borrow_mut()
            .resize(traits.len(), gpui::Bounds::default());
        let effort_keys = state.browsed_row().is_some_and(super::state::has_efforts);
        let degraded_note = state.degraded_note(self.menu.read(cx).model_effort.as_deref());
        let mode = state.side["mode"].as_str().map(str::to_owned);
        let shake = state
            .shake_at
            .map_or(0.0, |at| shake_offset(at.elapsed().as_secs_f32()));
        if shake != 0.0 {
            window.request_animation_frame();
        }
        let scroll = state.scroll.clone();
        let count = state.rows().len();
        let fold = state.fold_stop();
        let split = state.fold_split();
        // The list's room: the card's list area less its padding and, while it is shut, the
        // Show more row pinned under it.
        let pinned_fold = state.has_fold() && split.is_none();
        let list_room = LIST_HEIGHT - 8.0 - if pinned_fold { 28.0 } else { 0.0 };
        let list = if count == 0 {
            div()
                .px(px(8.0 * scale))
                .py(px(24.0 * scale))
                .text_size(px(12.0 * scale))
                .text_color(palette.muted)
                .text_center()
                .child(view["emptyText"].as_str().unwrap_or_default().to_owned())
                .into_any_element()
        } else {
            // CDXC:AgentModelCatalog 2026-11-12 DECISION:
            // User: the open Legacy models list drew Fable 5.1 above its Legacy models row, after the current models, with an empty gap before the row; its models belong under it. While it is open the row is an item of the list itself, right after the current models and right above its own models, so no gap opens between them and they scroll together.
            uniform_list(
                "model-menu-rows",
                count + usize::from(split.is_some()),
                cx.processor(move |panel, range: std::ops::Range<usize>, window, cx| {
                    let appearance = panel.menu.read(cx).appearance.clone();
                    let palette = Palette::new(&appearance);
                    let wide =
                        has_detail_column(window.bounds().size.width.as_f32() / appearance.scale);
                    let Some(state) = panel.model_menu.as_ref() else {
                        return Vec::new();
                    };
                    let active = state.active;
                    let split = state.fold_split();
                    let fold = state.fold_stop();
                    let legacy = state.view["legacy"].as_object().cloned();
                    // The list's items are the rows, with the open Show less row before the
                    // first of its models.
                    enum Item {
                        Row(usize, Value),
                        Fold(usize, serde_json::Map<String, Value>),
                    }
                    let items: Vec<Item> = range
                        .filter_map(|item| match split {
                            Some(split) if item == split => {
                                Some(Item::Fold(fold?, legacy.clone()?))
                            }
                            Some(split) if item > split => {
                                Some(Item::Row(item - 1, state.rows().get(item - 1)?.clone()))
                            }
                            _ => Some(Item::Row(item, state.rows().get(item)?.clone())),
                        })
                        .collect();
                    items
                        .iter()
                        .map(|item| match item {
                            Item::Row(index, row) => panel.render_model_row(
                                *index,
                                row,
                                *index == active,
                                wide,
                                &appearance,
                                &palette,
                                cx,
                            ),
                            // Wrapped like a model row, so it keeps the rows' height and gap.
                            Item::Fold(index, legacy) => div()
                                .pb(px(ROW_GAP * appearance.scale))
                                .child(panel.render_model_legacy_toggle(
                                    legacy,
                                    *index,
                                    *index == active,
                                    &appearance,
                                    &palette,
                                    cx,
                                ))
                                .into_any_element(),
                        })
                        .collect()
                }),
            )
            // Its height is its rows' (or the room it is given, when they do not fit).
            .with_sizing_behavior(gpui::ListSizingBehavior::Infer)
            .w_full()
            .max_h(px(list_room * scale))
            .px(px(4.0 * scale))
            .track_scroll(&scroll)
            .into_any_element()
        };
        let top = self.render_model_top(&view, &appearance, &palette, cx);
        let mut list_column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top);
        if let Some(error) = view["error"].as_str() {
            // A choice the agent's own list could not offer is said here, where it was made.
            // The card keeps its height (the menu and its side lists are placed from it), so a long
            // reason ends its second line in an ellipsis and hovering it shows all of it.
            let reason = error.to_owned();
            list_column = list_column.child(
                div()
                    .flex_shrink_0()
                    .h(px(ERROR_HEIGHT * scale))
                    .px(px(12.0 * scale))
                    .py(px(8.0 * scale))
                    .border_b_1()
                    .border_color(palette.ink(0.08))
                    .overflow_hidden()
                    .text_size(px(11.0 * scale))
                    .text_color(palette.muted)
                    .child("Not applied")
                    .child(
                        div()
                            .id("model-menu-error-reason")
                            .mt(px(2.0 * scale))
                            .text_size(px(12.0 * scale))
                            .line_height(px(16.0 * scale))
                            // GPUI only clamps when the row also asks for an ellipsis.
                            .line_clamp(2)
                            .text_ellipsis()
                            .text_color(palette.text)
                            .tooltip(move |window, cx| {
                                let reason = reason.clone();
                                gpui_component::tooltip::Tooltip::element(move |_, _| {
                                    div()
                                        .max_w(px(HINT_TOOLTIP_WIDTH * scale))
                                        .whitespace_normal()
                                        .child(reason.clone())
                                })
                                .build(window, cx)
                            })
                            .child(error.to_owned()),
                    ),
            );
        }
        list_column = list_column.child(
            div()
                .flex_shrink_0()
                .h(px(LIST_HEIGHT * scale))
                .py(px(4.0 * scale))
                // Picks wait while the agent cannot take one; the rows say so by dimming.
                .opacity(if view["disabled"] == true { 0.5 } else { 1.0 })
                .flex()
                .flex_col()
                // CDXC:AgentModelCatalog 2026-11-12 DECISION:
                // User: "please align legacy models item to the bottom of the picker always". The shut Legacy models row (Show more) is pinned to the bottom of the list's room, right above the footer, however short the list; the models scroll above it. Opened, it stays the last thing after the current models and its models are listed under it (the list draws it then, above).
                .child(div().flex_1().min_h_0().child(list))
                .when(pinned_fold, |area| {
                    let legacy = view["legacy"].as_object().cloned().unwrap_or_default();
                    let index = fold.unwrap_or(count);
                    area.child(self.render_model_legacy_toggle(
                        &legacy,
                        index,
                        active == index,
                        &appearance,
                        &palette,
                        cx,
                    ))
                }),
        );
        if !wide {
            list_column = list_column.children(self.render_model_traits(
                &view,
                &traits,
                active,
                shake,
                &appearance,
                &palette,
                cx,
            ));
        }
        let detail = wide.then(|| {
            self.render_model_detail(&view, &traits, active, shake, &appearance, &palette, cx)
        });
        let footer =
            self.render_model_footer(effort_keys, degraded_note, mode, &appearance, &palette, cx);
        div()
            .id("chat-model-menu")
            .key_context(super::keys::KEY_CONTEXT)
            .track_focus(&self.focus)
            .role(gpui::Role::Menu)
            .capture_action(cx.listener(Self::model_menu_key_action))
            .size_full()
            .flex()
            .flex_col()
            .rounded(self.card_radius)
            .border_1()
            .border_color(palette.border)
            .bg(palette.surface)
            .overflow_hidden()
            .font_family(appearance.font.clone())
            .text_color(palette.text)
            .text_size(px(13.0 * scale))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(list_column)
                    .children(detail),
            )
            .child(footer)
            .into_any_element()
    }

    /// The footer along the card's bottom edge: the key reminder (or a coordinator's degraded note)
    /// at the left and, while the chat has a Mode menu, the access mode at the right, where T3
    /// Code has its "Full access". Pressing it closes the picker and opens the Mode menu against
    /// the mode in the strip under the chat box, the menu that strip's own press opens.
    fn render_model_footer(
        &self,
        effort_keys: bool,
        degraded_note: Option<String>,
        mode: Option<String>,
        appearance: &ChatAppearance,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = appearance.scale;
        let hover = palette.ink(0.06);
        let mode = mode.map(|mode| {
            div()
                .id("model-menu-mode")
                .role(gpui::Role::Button)
                .aria_label(format!("Mode: {mode}"))
                .flex_shrink_0()
                .max_w(px(170.0 * scale))
                .h(px(22.0 * scale))
                .px(px(6.0 * scale))
                .mr(px(-4.0 * scale))
                .rounded(px(ITEM_RADIUS * scale))
                .flex()
                .items_center()
                .gap(px(4.0 * scale))
                .text_size(px(11.5 * scale))
                .text_color(palette.muted)
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(|panel, _, _, cx| panel.open_mode_menu_from_model_menu(cx)))
                .child(div().min_w_0().truncate().child(mode))
                .child(
                    svg()
                        .path("titlebar/chevron-up.svg")
                        .flex_shrink_0()
                        .size(px(11.0 * scale))
                        .text_color(palette.muted),
                )
        });
        div()
            .flex_shrink_0()
            .h(px(HINTS_HEIGHT * scale))
            .px(px(10.0 * scale))
            .border_t_1()
            .border_color(palette.ink(0.08))
            .flex()
            .items_center()
            .gap(px(8.0 * scale))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(match degraded_note {
                        Some(note) => render_degraded_note(note, appearance, palette),
                        None => render_key_hints(effort_keys, appearance, palette),
                    }),
            )
            .children(mode)
            .into_any_element()
    }

    /// The footer's access mode: closes the picker, then opens the chat's Mode menu where the strip
    /// under the chat box opens it.
    fn open_mode_menu_from_model_menu(&mut self, cx: &mut Context<Self>) {
        let (chat, source) = {
            let menu = self.menu.read(cx);
            (menu.chat.clone(), menu.source)
        };
        self.menu.update(cx, |menu, cx| menu.close(None, cx));
        // After the close's own deferred work, so the picker is gone before the Mode menu opens.
        cx.defer(move |cx| {
            let _ = source.update(cx, |_, window, cx| {
                let _ = chat.update(cx, |chat, cx| {
                    let trigger = chat.composer_button_bounds.mode.get();
                    chat.show_option_menu("mode", trigger, window, cx);
                });
            });
        });
    }
}

/// Stores a setting's frame as drawn, for the side list that opens level with it.
fn record_bounds(
    bounds: &std::rc::Rc<std::cell::RefCell<Vec<gpui::Bounds<gpui::Pixels>>>>,
    index: usize,
    rect: gpui::Bounds<gpui::Pixels>,
) {
    if let Some(slot) = bounds.borrow_mut().get_mut(index) {
        *slot = rect;
    }
}

/// The session account's usage windows as T3 Code draws them: the window's name, a meter of ten
/// ticks lit in the agent's tone for what is left, and "96% left"; then when the first window
/// resets. `None` when Ghostex has no usage for this login.
fn render_usage(
    usage: &Value,
    icon: Option<&str>,
    appearance: &ChatAppearance,
    palette: &Palette,
) -> Option<AnyElement> {
    let scale = appearance.scale;
    let windows: Vec<&Value> = usage
        .as_array()?
        .iter()
        .filter(|window| window["percent"].is_number())
        .take(4)
        .collect();
    if windows.is_empty() {
        return None;
    }
    let tone: gpui::Hsla = icon.map_or(palette.text, |icon| {
        gpui::rgb(agent_tone(icon, appearance)).into()
    });
    let mut block = div()
        .flex_shrink_0()
        .mt(px(6.0 * scale))
        .flex()
        .flex_col()
        .gap(px(2.0 * scale))
        .text_size(px(12.0 * scale));
    for window in &windows {
        let used = window["percent"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0);
        let left = 100.0 - used;
        let lit = ((left / 100.0) * USAGE_TICKS as f64).round() as usize;
        let mut meter = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.0 * scale));
        for tick in 0..USAGE_TICKS {
            meter = meter.child(
                div()
                    .w(px(3.0 * scale))
                    .h(px(10.0 * scale))
                    .rounded(px(1.0 * scale))
                    .bg(if tick < lit { tone } else { palette.ink(0.14) }),
            );
        }
        block = block.child(
            div()
                .h(px(20.0 * scale))
                .flex()
                .items_center()
                .gap(px(8.0 * scale))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(palette.muted)
                        .child(usage_name(window)),
                )
                .child(meter)
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(58.0 * scale))
                        .text_right()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(format!("{}% left", left.round() as i64)),
                ),
        );
    }
    if let Some(reset) = windows.iter().find_map(|window| window["resetIn"].as_str()) {
        block = block.child(
            div()
                .h(px(20.0 * scale))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_color(palette.muted).child("Resets"))
                .child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(if reset == "due" {
                            "now".to_owned()
                        } else {
                            format!("in {reset}")
                        }),
                ),
        );
    }
    Some(block.into_any_element())
}

/// A coordinator picker's quiet note, in the key reminder's place along the card's bottom edge
/// (same height, so the card never moves), while the highlighted pick may give a degraded
/// experience.
///
/// CDXC:Coordinators 2026-11-18 DECISION: GitHub #665, user: "let's just show a warning in the model picker if it's a low end model ... just say you might get degraded experience that's all". A small amber mark and muted words, never red and never a dialog. SEE-ALSO: gx-protocol `coordinator_model_may_degrade` (the rule).
fn render_degraded_note(
    note: String,
    appearance: &ChatAppearance,
    palette: &Palette,
) -> AnyElement {
    let scale = appearance.scale;
    div()
        .id("model-menu-degraded-note")
        .flex()
        .items_center()
        .gap(px(6.0 * scale))
        .text_size(px(11.0 * scale))
        .text_color(palette.muted)
        .child(
            svg()
                .path("titlebar/alert-triangle.svg")
                .flex_shrink_0()
                .size(px(11.0 * scale))
                .text_color(palette.star),
        )
        .child(div().min_w_0().truncate().child(note))
        .into_any_element()
}

/// The compact key reminder at the footer's left. Left and Right are listed only while the
/// highlighted model has levels to move (CDXC:SessionChat 2026-11-25 in `reasoning_for`,
/// state.rs).
///
/// CDXC:SessionChat 2026-12-12 DECISION: User (W406): "remove \"default and session\" hotkeys from being mentioned here in the model picker please". Enter and Option+Enter are not listed; they still work (Enter picks the way Settings > Chat > Picking a model says, Option+Enter does the other), as do click and right-click.
fn render_key_hints(
    effort_keys: bool,
    appearance: &ChatAppearance,
    palette: &Palette,
) -> AnyElement {
    let hints: [(&str, &str); 4] = [
        ("↑↓", "model"),
        ("←→", "effort"),
        ("⇥", "agent"),
        ("esc", "close"),
    ];
    let scale = appearance.scale;
    div()
        .flex()
        .items_center()
        .gap(px(12.0 * scale))
        .text_size(px(11.0 * scale))
        .text_color(palette.muted)
        .children(
            hints
                .into_iter()
                .filter(|(keys, _)| effort_keys || *keys != "←→")
                .map(|(keys, label)| {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(4.0 * scale))
                        .child(div().text_color(palette.text).child(keys))
                        .child(label)
                }),
        )
        .into_any_element()
}

/// The Reasoning button's shake when Left or Right can go no further: 3px left, 3px right, back,
/// over 220ms (`ghostex-chat-model-menu-shake` in session-chat-model-menu.css). Zero once it is over.
fn shake_offset(seconds: f32) -> f32 {
    const DURATION: f32 = 0.22;
    if !(0.0..DURATION).contains(&seconds) {
        return 0.0;
    }
    let t = seconds / DURATION;
    let offset = if t < 0.3 {
        -3.0 * t / 0.3
    } else if t < 0.6 {
        -3.0 + 6.0 * (t - 0.3) / 0.3
    } else {
        3.0 * (1.0 - t) / 0.4
    };
    // Zero is "not shaking", so the last frames settle at a hair off it instead.
    if offset == 0.0 { 0.01 } else { offset }
}
