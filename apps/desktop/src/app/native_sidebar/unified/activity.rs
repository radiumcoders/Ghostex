//! The Unified sidebar's Activity and Tokens cards, above its bottom row, as T3 Code draws them.
//!
//! CDXC:Sidebar 2026-12-12 DECISION:
//! User: "Give me a sidebar like T3 Code and the screenshot that I shared. Get the sidebar looking like that." Under the list, above the bottom row, sit T3 Code's two cards (8pt corners, a 1pt border, the sidebar's opaque card fill, 12pt text, 6pt apart):
//! - Activity: "N threads · 20 weeks" and a heatmap of the sessions started each day over the last 20 weeks, a row per weekday (Mon to Sun) and a column per week, with a Less/More legend. The days come from every computer's sessions in the Unified lists (their start times, `UnifiedSidebarHost::session_created_ms`); sessions closed for good are not in them, so they are not counted. T3's GitHub half is left out: Ghostex has no GitHub contribution counts and asks GitHub for none, so the card shows Threads alone.
//! - Tokens: the tokens this computer's agents used over the last 14 days, their total, and a line of them by day. They are Usage's own figures (gxserver's `usageSummary`, the 30-day answer the Usage window also asks for, `refresh` off so it never rereads the records), asked for again every 15 minutes. The card is left out until an answer has come, on the web build, and when nothing was used.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Hsla, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};
use gpui_component::{h_flex, v_flex};

use crate::GhostexGpuiApp;
use crate::app::native_sidebar::appearance::SidebarAppearance;

/// How many weeks the heatmap shows.
const WEEKS: usize = 20;
/// The cards' corners, padding, the room between them and their text sizes, before the zoom.
const CARD_RADIUS: f32 = 8.0;
const CARD_PADDING_X: f32 = 9.0;
const CARD_PADDING_Y: f32 = 8.0;
const CARD_GAP: f32 = 6.0;
const CARD_TEXT: f32 = 12.0;
const LABEL_TEXT: f32 = crate::app::window::native_modal_kit::UI_TEXT_MIN;
/// The heatmap's weekday labels' column and the room between its cells, before the zoom.
const DAY_LABEL_WIDTH: f32 = 28.0;
const CELL_GAP: f32 = 2.0;
const CELL_MIN: f32 = 4.0;
const CELL_MAX: f32 = 10.0;
/// The Tokens line's height and how many days it shows.
const SPARK_HEIGHT: f32 = 30.0;
const TOKEN_DAYS: usize = 14;
/// How often the Tokens card asks again, and how soon while gxserver is still reading the records.
#[cfg_attr(ghostex_web, allow(dead_code))]
const TOKENS_ASK_EVERY_MS: i64 = 15 * 60 * 1000;
#[cfg_attr(ghostex_web, allow(dead_code))]
const TOKENS_RETRY_MS: i64 = 20 * 1000;

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The tokens this computer's agents used each day, oldest first, for the last `TOKEN_DAYS`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TokensSeries {
    days: Vec<f64>,
}

impl TokensSeries {
    /// The days of a `usageSummary` answer: every agent's per-day sums added up.
    #[cfg_attr(ghostex_web, allow(dead_code))]
    fn from_answer(answer: &serde_json::Value) -> Option<Self> {
        let buckets = answer["buckets"].as_array()?.len();
        if buckets == 0 {
            return None;
        }
        let mut days = vec![0.0f64; buckets];
        for agent in answer["totals"]["agents"].as_array()? {
            for (index, sum) in agent["perBucket"].as_array().into_iter().flatten().enumerate() {
                let figure = |key: &str| sum[key].as_f64().unwrap_or(0.0);
                if let Some(day) = days.get_mut(index) {
                    *day += figure("input")
                        + figure("cacheRead")
                        + figure("cacheWrite")
                        + figure("output");
                }
            }
        }
        let start = days.len().saturating_sub(TOKEN_DAYS);
        Some(Self {
            days: days[start..].to_vec(),
        })
    }

    fn total(&self) -> f64 {
        self.days.iter().sum()
    }
}

/// "2.16B", "96.4M", "14K", "512".
fn token_figure(value: f64) -> String {
    if value >= 1e9 {
        format!("{:.2}B", value / 1e9)
    } else if value >= 1e6 {
        format!("{:.1}M", value / 1e6)
    } else if value >= 1e3 {
        format!("{:.0}K", value / 1e3)
    } else {
        format!("{}", value.round() as u64)
    }
}

/// Sessions started per day over the last `WEEKS` weeks: a column per week from Monday, today's
/// column last; days after today are `None`.
struct Heatmap {
    days: Vec<Option<u32>>,
    total: u32,
    busiest: u32,
}

fn heatmap(created_ms: &[i64]) -> Heatmap {
    use chrono::Datelike as _;
    let today = chrono::Local::now().date_naive();
    let monday = today - chrono::Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let first = monday - chrono::Duration::weeks(WEEKS as i64 - 1);
    let span = (today - first).num_days();
    let mut days: Vec<Option<u32>> = (0..WEEKS as i64 * 7)
        .map(|index| (index <= span).then_some(0))
        .collect();
    for ms in created_ms {
        let Some(started) = chrono::DateTime::from_timestamp_millis(*ms) else {
            continue;
        };
        let index = (started.with_timezone(&chrono::Local).date_naive() - first).num_days();
        if let Some(Some(count)) = usize::try_from(index).ok().and_then(|i| days.get_mut(i)) {
            *count += 1;
        }
    }
    let total: u32 = days.iter().flatten().sum();
    let busiest = days.iter().flatten().copied().max().unwrap_or(0);
    Heatmap {
        days,
        total,
        busiest,
    }
}

/// A day's shade, 0 (none) to 4 (as busy as the busiest day).
fn level(count: u32, busiest: u32) -> usize {
    if count == 0 || busiest == 0 {
        return 0;
    }
    ((count as f32 / busiest as f32 * 4.0).ceil() as usize).clamp(1, 4)
}

/// The heatmap's five shades: an empty cell, then four greens.
fn shades(appearance: &SidebarAppearance) -> [Hsla; 5] {
    let green: Hsla = gpui::rgb(if appearance.light { 0x2da44e } else { 0x39d353 }).into();
    [
        appearance.foreground.opacity(0.09),
        green.opacity(0.28),
        green.opacity(0.48),
        green.opacity(0.72),
        green,
    ]
}

/// The Tokens line's colour.
fn spark_color(appearance: &SidebarAppearance) -> Hsla {
    gpui::rgb(if appearance.light { 0xd9622b } else { 0xe8784d }).into()
}

impl GhostexGpuiApp {
    /// Asks gxserver for this computer's token use when the Tokens card has none or it is due again.
    #[cfg(not(ghostex_web))]
    pub(in crate::app::native_sidebar) fn keep_unified_tokens_fresh(
        &mut self,
        cx: &mut gpui::Context<Self>,
    ) {
        let now = super::cards::now_ms();
        if self
            .native_sidebar
            .tokens_asked_ms
            .is_some_and(|asked| now - asked < TOKENS_ASK_EVERY_MS)
        {
            return;
        }
        self.native_sidebar.tokens_asked_ms = Some(now);
        let params = serde_json::json!({
            "operation": "usageSummary",
            "days": 30,
            "utcOffsetMinutes": chrono::Local::now().offset().local_minus_utc() / 60,
            "refresh": false,
            "rows": false,
        });
        cx.spawn(async move |app, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    crate::app::helpers::gpui_gxserver_rpc_result_waiting_out_restart(
                        "/api/agentAccounts",
                        &params,
                        std::time::Duration::from_secs(45),
                    )
                })
                .await;
            let _ = app.update(cx, |app, cx| {
                let Ok(answer) = answer else {
                    return;
                };
                // Still reading the records the first time: ask again soon.
                if answer["status"] == "scanning" {
                    app.native_sidebar.tokens_asked_ms =
                        Some(super::cards::now_ms() - TOKENS_ASK_EVERY_MS + TOKENS_RETRY_MS);
                    return;
                }
                let series = TokensSeries::from_answer(&answer);
                if series != app.native_sidebar.tokens_series {
                    app.native_sidebar.tokens_series = series;
                    app.notify_native_sidebar(cx);
                }
            });
        })
        .detach();
    }

    #[cfg(ghostex_web)]
    pub(in crate::app::native_sidebar) fn keep_unified_tokens_fresh(
        &mut self,
        _cx: &mut gpui::Context<Self>,
    ) {
    }

    /// The Activity and Tokens cards, or nothing outside the Unified sidebar.
    pub(in crate::app::native_sidebar) fn render_native_unified_activity_cards(
        &self,
        appearance: &SidebarAppearance,
    ) -> Option<AnyElement> {
        self.native_sidebar.unified.as_ref()?;
        let scale = appearance.scale;
        let insets = self.native_sidebar_side_insets(scale);
        let created = self.gx_store.unified_sidebar.session_created_ms();
        Some(
            v_flex()
                .w_full()
                .flex_shrink_0()
                .pl(px(insets.left))
                .pr(px(insets.right))
                .pt(px(CARD_GAP * scale))
                .gap(px(CARD_GAP * scale))
                .child(self.render_unified_activity_card(&heatmap(&created), appearance))
                .children(
                    self.native_sidebar
                        .tokens_series
                        .as_ref()
                        .filter(|series| series.total() > 0.0)
                        .map(|series| render_tokens_card(series, appearance)),
                )
                .into_any_element(),
        )
    }

    fn render_unified_activity_card(
        &self,
        map: &Heatmap,
        appearance: &SidebarAppearance,
    ) -> AnyElement {
        let scale = appearance.scale;
        let insets = self.native_sidebar_side_insets(scale);
        let shades = shades(appearance);
        // The cells fill the card's width between the weekday labels and its padding.
        let room = self.sidebar_width
            - insets.left
            - insets.right
            - 2.0 * (CARD_PADDING_X + 1.0) * scale
            - DAY_LABEL_WIDTH * scale;
        let gap = CELL_GAP * scale;
        let cell = ((room - gap * (WEEKS as f32 - 1.0)) / WEEKS as f32)
            .clamp(CELL_MIN * scale, CELL_MAX * scale);
        let rows = (0..7).map(|weekday| {
            h_flex()
                .h(px(cell))
                .gap(px(gap))
                .child(
                    div()
                        .w(px(DAY_LABEL_WIDTH * scale - gap))
                        .flex_shrink_0()
                        .text_size(px(LABEL_TEXT * scale))
                        .line_height(px(cell.max(LABEL_TEXT * scale)))
                        .child(WEEKDAYS[weekday]),
                )
                .children((0..WEEKS).map(|week| {
                    let day = map.days[week * 7 + weekday];
                    div()
                        .size(px(cell))
                        .flex_shrink_0()
                        .rounded(px(2.0 * scale))
                        .when_some(day, |square, count| {
                            square.bg(shades[level(count, map.busiest)])
                        })
                }))
        });
        let legend = h_flex()
            .justify_end()
            .gap(px(3.0 * scale))
            .text_size(px(LABEL_TEXT * scale))
            .child(div().mr(px(2.0 * scale)).child("Less"))
            .children(shades.iter().map(|shade| {
                div()
                    .size(px(cell.max(7.0 * scale)))
                    .rounded(px(2.0 * scale))
                    .bg(*shade)
            }))
            .child(div().ml(px(2.0 * scale)).child("More"));
        let threads = if map.total == 1 {
            "1 thread".to_string()
        } else {
            format!("{} threads", map.total)
        };
        card("native-unified-activity", appearance)
            .aria_label(format!("Activity: {threads} in {WEEKS} weeks"))
            .child(
                h_flex()
                    .justify_between()
                    .child(card_title("Activity", appearance))
                    // T3 Code's GitHub / Threads switch, its Threads half alone (the module's
                    // decision above).
                    .child(
                        div()
                            .p(px(2.0 * scale))
                            .rounded(px(6.0 * scale))
                            .bg(appearance.foreground.opacity(0.05))
                            .child(
                                div()
                                    .px(px(8.0 * scale))
                                    .py(px(1.0 * scale))
                                    .rounded(px(5.0 * scale))
                                    .bg(appearance.foreground.opacity(0.09))
                                    .text_size(px(CARD_TEXT * scale))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(appearance.foreground)
                                    .child("Threads"),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(CARD_TEXT * scale))
                    .child(format!("{threads} · {WEEKS} weeks")),
            )
            .child(v_flex().gap(px(gap)).children(rows))
            .child(legend)
            .into_any_element()
    }
}

/// A card's frame: rounded, a 1pt border, the sidebar's opaque card fill, grey 12pt text.
fn card(id: &'static str, appearance: &SidebarAppearance) -> gpui::Stateful<gpui::Div> {
    let scale = appearance.scale;
    v_flex()
        .id(id)
        .role(gpui::Role::Group)
        .w_full()
        .gap(px(6.0 * scale))
        .px(px(CARD_PADDING_X * scale))
        .py(px(CARD_PADDING_Y * scale))
        .rounded(px(CARD_RADIUS * scale))
        .border_1()
        .border_color(appearance.foreground.opacity(0.08))
        .bg(crate::app::native_sidebar::github_star::card_fill(appearance))
        .text_color(appearance.muted)
        .font_weight(gpui::FontWeight::NORMAL)
        .cursor_default()
}

fn card_title(title: &'static str, appearance: &SidebarAppearance) -> AnyElement {
    div()
        .text_size(px(CARD_TEXT * appearance.scale))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(appearance.foreground)
        .child(title)
        .into_any_element()
}

fn render_tokens_card(series: &TokensSeries, appearance: &SidebarAppearance) -> AnyElement {
    let scale = appearance.scale;
    let values = series.days.clone();
    let color = spark_color(appearance);
    let line = gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint_spark(bounds, &values, color, scale, window),
    )
    .w_full()
    .h(px(SPARK_HEIGHT * scale));
    let summary = format!("{} · {} days", token_figure(series.total()), series.days.len());
    card("native-unified-tokens", appearance)
        .aria_label(format!("Tokens: {summary}"))
        .child(
            h_flex()
                .justify_between()
                .child(card_title("Tokens", appearance))
                .child(div().text_size(px(CARD_TEXT * scale)).child(summary)),
        )
        .child(line)
        .into_any_element()
}

/// The Tokens line: the days' figures as a smooth line over a fading fill, with a dot on today.
fn paint_spark(
    bounds: gpui::Bounds<gpui::Pixels>,
    values: &[f64],
    color: Hsla,
    scale: f32,
    window: &mut gpui::Window,
) {
    if values.len() < 2 {
        return;
    }
    let dot = 3.0 * scale;
    let left = f32::from(bounds.origin.x) + 1.0;
    let top = f32::from(bounds.origin.y) + dot;
    let width = f32::from(bounds.size.width) - dot - 2.0;
    let height = f32::from(bounds.size.height) - 2.0 * dot;
    let highest = values.iter().copied().fold(0.0f64, f64::max).max(1.0);
    let points: Vec<gpui::Point<gpui::Pixels>> = values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let x = left + width * index as f32 / (values.len() - 1) as f32;
            let y = top + height * (1.0 - (*value / highest) as f32);
            gpui::point(px(x), px(y))
        })
        .collect();
    // Through the middle of each step, the points themselves the curves' control points.
    let trace = |builder: &mut gpui::PathBuilder| {
        for pair in points.windows(2) {
            let mid = gpui::point(
                (pair[0].x + pair[1].x) / 2.0,
                (pair[0].y + pair[1].y) / 2.0,
            );
            builder.curve_to(mid, pair[0]);
        }
        if let Some(last) = points.last() {
            builder.line_to(*last);
        }
    };
    let bottom = px(top + height + dot);
    let mut fill = gpui::PathBuilder::fill();
    fill.move_to(gpui::point(points[0].x, bottom));
    fill.line_to(points[0]);
    trace(&mut fill);
    fill.line_to(gpui::point(points[points.len() - 1].x, bottom));
    fill.close();
    if let Ok(path) = fill.build() {
        window.paint_path(
            path,
            gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(color.opacity(0.28), 0.0),
                gpui::linear_color_stop(color.opacity(0.0), 1.0),
            ),
        );
    }
    let mut stroke = gpui::PathBuilder::stroke(px(1.5 * scale));
    stroke.move_to(points[0]);
    trace(&mut stroke);
    if let Ok(path) = stroke.build() {
        window.paint_path(path, color);
    }
    if let Some(last) = points.last() {
        window.paint_quad(
            gpui::fill(
                gpui::Bounds::new(
                    gpui::point(last.x - px(dot), last.y - px(dot)),
                    gpui::size(px(2.0 * dot), px(2.0 * dot)),
                ),
                color,
            )
            .corner_radii(gpui::Corners::all(px(dot))),
        );
    }
}
