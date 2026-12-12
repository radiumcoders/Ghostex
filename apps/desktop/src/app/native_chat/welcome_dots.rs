//! The faint dot field behind a new chat's empty screen (new_session_welcome.rs has the user's
//! words): small accent dots on a 7px grid over the pane's top-left corner, thinning out away from
//! the corner and broken into soft clusters, as T3 Code's empty screen shows. Painted only while the
//! chat is empty and the window has no art theme (an art theme brings its own picture).
//!
//! CDXC:SessionChat 2026-12-12 WHY: one `canvas` paints the dots as plain quads straight from a
//! hash of each grid cell, so the field costs nothing to lay out and stays put as the pane resizes;
//! it is never built while the chat has rows.

use super::{appearance::ChatAppearance, state::NativeChatView};
use gpui::{AnyElement, IntoElement, Styled as _, canvas, point, px, size};

/// The grid step and a dot's side (unscaled).
const STEP: f32 = 7.0;
const DOT: f32 = 1.6;
/// How much of the pane the field covers, from its top-left corner.
const WIDTH_SHARE: f32 = 0.55;
const HEIGHT_SHARE: f32 = 0.6;
/// The strongest dot's opacity.
const ALPHA: f32 = 0.22;
/// The soft clusters' size (unscaled).
const CLUSTER: f32 = 90.0;

fn fract(value: f32) -> f32 {
    value - value.floor()
}

/// A stable pseudo-random number in 0..1 for a grid point.
fn hash(x: f32, y: f32) -> f32 {
    fract((x * 127.1 + y * 311.7).sin() * 43_758.547)
}

/// Smooth value noise in 0..1, for the clusters.
fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash(ix, iy);
    let b = hash(ix + 1.0, iy);
    let c = hash(ix, iy + 1.0);
    let d = hash(ix + 1.0, iy + 1.0);
    let top = a + (b - a) * ux;
    let bottom = c + (d - c) * ux;
    top + (bottom - top) * uy
}

impl NativeChatView {
    /// The field over the whole pane, or `None` when an art theme is on.
    pub(super) fn render_welcome_dots(&self, p: &ChatAppearance) -> Option<AnyElement> {
        if crate::app::helpers::window_art_active() {
            return None;
        }
        let s = p.scale;
        let accent = p.accent;
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let step = STEP * s;
                    let dot = DOT * s;
                    let width = f32::from(bounds.size.width) * WIDTH_SHARE;
                    let height = f32::from(bounds.size.height) * HEIGHT_SHARE;
                    if width <= 0.0 || height <= 0.0 {
                        return;
                    }
                    let columns = (width / step) as i32;
                    let rows = (height / step) as i32;
                    for row in 0..rows {
                        for column in 0..columns {
                            let x = column as f32 * step;
                            let y = row as f32 * step;
                            // Strongest in the corner, gone by the field's far edges.
                            let reach = ((x / width).powi(2) + (y / height).powi(2)).sqrt();
                            let fade = (1.0 - reach).clamp(0.0, 1.0);
                            if fade <= 0.0 {
                                continue;
                            }
                            let cluster = noise(x / (CLUSTER * s), y / (CLUSTER * s));
                            let density = fade * (0.25 + 0.95 * cluster);
                            if hash(column as f32, row as f32) >= density {
                                continue;
                            }
                            window.paint_quad(gpui::fill(
                                gpui::Bounds::new(
                                    point(bounds.left() + px(x), bounds.top() + px(y)),
                                    size(px(dot), px(dot)),
                                ),
                                accent.opacity(ALPHA * (0.45 + 0.55 * fade)),
                            ));
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }
}
