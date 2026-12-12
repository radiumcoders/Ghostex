//! The composer's merged model pill opens this picker, drawn after T3 Code's: a search row with
//! the agent menu, starred rows, and a detail column (or, on a narrow card, a row of buttons) whose
//! settings flip or open their side list.

mod flyout;
mod keys;
mod render;
mod state;
mod style;

pub(super) use flyout::flyout_height;
pub(super) use state::{ModelMenuState, menu_height};
pub(super) use style::CARD_RADIUS;
