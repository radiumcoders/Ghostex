use super::super::super::appearance::ChatAppearance;
use gpui::{Hsla, rgb};

/// The model list's column: its search row, models and Show more.
pub(super) const LIST_WIDTH: f32 = 300.0;
/// The model list's narrowest width beside the detail column; a card with less room drops the
/// detail column and draws the settings as the old row of buttons under the list.
const LIST_MIN_WIDTH: f32 = 264.0;
/// The detail column right of the list: the highlighted model, its usage, Reasoning and toggles.
pub(super) const DETAIL_WIDTH: f32 = 240.0;
/// The detail column's inner padding, which the Reasoning slider's dots are laid out inside.
pub(super) const DETAIL_PAD: f32 = 12.0;
/// The card asks for both columns; `open_panel_at` narrows it to the room beside its trigger.
pub(super) const CARD_WIDTH: f32 = LIST_WIDTH + DETAIL_WIDTH;
pub(super) const FLYOUT_WIDTH: f32 = 232.0;
pub(crate) const CARD_RADIUS: f32 = crate::app::window::native_modal_kit::UI_RADIUS_PANEL;
pub(super) const ITEM_RADIUS: f32 = crate::app::window::native_modal_kit::UI_RADIUS_SMALL;
/// The search row at the card's top, which also holds Fetch latest models and the agent menu.
pub(super) const TOP_HEIGHT: f32 = 40.0;
/// The model list keeps one height whatever the tab holds, so switching tabs never moves the card.
pub(super) const LIST_HEIGHT: f32 = 248.0;
pub(super) const TRAIT_ROW_HEIGHT: f32 = 30.0;
pub(super) const ROW_GAP: f32 = 2.0;
pub(super) const BUTTON_GAP: f32 = 4.0;
/// Past this many, the footer's buttons wrap onto another line rather than squeeze their values.
const BUTTONS_PER_LINE: usize = 4;

/// Whether a card this wide (logical px, the window's width) draws the detail column. The card's
/// height is measured from the same width (`menu_height`), so the two always agree.
pub(super) fn has_detail_column(width: f32) -> bool {
    width + 0.5 >= LIST_MIN_WIDTH + DETAIL_WIDTH
}

/// How many lines the footer's buttons take, and how many sit on each.
pub(super) fn button_lines(buttons: usize) -> (usize, usize) {
    let lines = buttons.div_ceil(BUTTONS_PER_LINE);
    (
        lines,
        if lines == 0 {
            0
        } else {
            buttons.div_ceil(lines)
        },
    )
}
pub(super) const ERROR_HEIGHT: f32 = 58.0;
/// The footer along the card's bottom edge: the key reminder and the access mode, one row.
pub(super) const HINTS_HEIGHT: f32 = 30.0;

/// The picker's tones, from the same two surfaces the chat's other menus use.
pub(super) struct Palette {
    pub(super) text: Hsla,
    pub(super) muted: Hsla,
    pub(super) surface: Hsla,
    pub(super) border: Hsla,
    pub(super) star: Hsla,
    /// The tone the merged pill's fast marker uses, for a footer button that is switched on.
    pub(super) on: Hsla,
    /// The Reasoning slider's filled range and its thumb: the app's on-switch colours, which
    /// CDXC:Switches 2026-11-11 also gives the slider range.
    pub(super) range: Hsla,
    pub(super) range_thumb: Hsla,
    pub(super) light: bool,
    ink: Hsla,
}

impl Palette {
    pub(super) fn new(appearance: &ChatAppearance) -> Self {
        let light = appearance.light;
        let text: Hsla = rgb(if light { 0x292929 } else { 0xfcfcfc }).into();
        let ink: Hsla = rgb(if light { 0x000000 } else { 0xffffff }).into();
        Self {
            text,
            muted: text.opacity(0.64),
            surface: appearance.menu_surface(),
            border: ink.opacity(0.12),
            star: rgb(if light { 0xd97706 } else { 0xfbbf24 }).into(),
            on: appearance.primary,
            range: crate::app::window::native_modal_kit::switch_on_track(light).into(),
            range_thumb: crate::app::window::native_modal_kit::switch_on_thumb(light).into(),
            light,
            ink,
        }
    }

    /// A wash of the surface's contrast colour: hairlines, hover and selection fills.
    pub(super) fn ink(&self, alpha: f32) -> Hsla {
        self.ink.opacity(alpha)
    }
}
