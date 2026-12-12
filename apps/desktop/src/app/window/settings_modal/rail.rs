//! `SettingsSidebarNavigation`: the two-column Settings sidebar (CDXC:Settings 2026-12-02 and
//! 2026-12-05 at `RailTier` in model.rs): a narrow icon rail on the left for the seven groups and
//! the three pages that stand on it alone (Updates and Experience on top, About at the bottom),
//! beside a sub-page list of the selected group's pages with full labels (none for a page that
//! stands alone), plus expandable Hotkeys sections (titles
//! navigate, only the chevrons expand: CDXC:Settings 2026-09-12 DECISION). The Installed fold is
//! gone: Extensions lists the Extensions page first followed flatly by each enabled extension's
//! page. The Show Advanced switch that stood in the footer is gone (CDXC:Settings 2026-10-29 in
//! search.rs): advanced rows fold at the bottom of their page.
use super::super::native_modal_kit::*;
use super::catalog::{module, settings_catalog};
use super::fields::settings_icon;
use super::model::{RailTier, SettingsTabId};
use super::palette::SettingsPalette;
use super::search::{SectionSearch, should_show_section, title_matches};
use super::shell::{GpuiSettingsModalWindow, HEADING_HEIGHT};
use super::store::SettingsStore;
use crate::fold_motion::{FoldMotion, fold_duration, render_fold};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{h_flex, v_flex};
use std::cell::RefCell;
use std::collections::HashMap;

/// The navigation's whole width (the icon rail, its page list and the hairline on its right), fixed
/// so the content column and the Extensions cards agree.
pub(crate) const RAIL_WIDTH: f32 = 246.0;
/// Leaves 67 logical pixels for "Extensions" and "Experience" after the hairline and both insets.
const ICON_RAIL_WIDTH: f32 = 76.0;
/// The navigation's width while a page that stands on the rail alone is open (no page list).
const SINGLE_NAV_WIDTH: f32 = 80.0;

/// A rail section (a Hotkeys section) with its third-level rows.
pub(crate) struct RailSection {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) active: bool,
    pub(crate) subsections: Vec<(String, String, bool)>,
}

pub(crate) struct RailPage {
    pub(crate) tab: SettingsTabId,
    pub(crate) sections: Vec<RailSection>,
}

/// `HOTKEY_SETTINGS_SECTIONS` searched the way `useHotkeySettings` does, as `(id, title, result)`.
/// `hotkey_shown` drops the hotkeys of a built-in extension that is off (`built_in_extensions`),
/// and a section left with none of its hotkeys goes with them.
pub(crate) fn hotkey_section_searches(
    query: &str,
    hotkey_shown: &dyn Fn(&str) -> bool,
) -> Vec<(String, String, SectionSearch)> {
    let catalog = settings_catalog();
    let sections = catalog
        .module_value(module::SETTINGS_TYPES, "HOTKEY_SETTINGS_SECTIONS")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let page_matches = title_matches(query, "Hotkeys");
    sections
        .iter()
        .filter_map(|section| {
            let id = section.get("id")?.as_str()?.to_string();
            let title = section.get("title")?.as_str()?.to_string();
            let mut rows: Vec<super::catalog::SettingRowDef> = Vec::new();
            let row = |key: &str, title: &str, subtitle: &str| super::catalog::SettingRowDef {
                key: key.to_string(),
                title: title.to_string(),
                subtitle: subtitle.to_string(),
                options: Vec::new(),
                keywords: Vec::new(),
            };
            // CDXC:Settings 2026-11-27: these two are the Hotkeys page's Power User Flags, which a
            // search finds only while they are shown (`hotkey_shown` is false for a hidden one).
            if id == "projects" && hotkey_shown("expandCollapsedProjectsOnJump") {
                rows.push(row(
                    "expandCollapsedProjectsOnJump",
                    "Expand collapsed projects on jump",
                    "Reveal a collapsed Projects row before focusing it from Jump to Project hotkeys.",
                ));
            }
            if id == "navigation" && hotkey_shown("sidebarSessionCycleSkipsSleeping") {
                rows.push(row(
                    "sidebarSessionCycleSkipsSleeping",
                    "Skip sleeping sessions",
                    "Next Session and Previous Session jump over sleeping sessions in the sidebar.",
                ));
            }
            let section_ids = section.get("ids")?.as_array()?;
            for hotkey_id in section_ids {
                let hotkey_id = hotkey_id.as_str()?;
                if !hotkey_shown(hotkey_id) {
                    continue;
                }
                if let Some(definition) = catalog.hotkeys.iter().find(|definition| definition.id == hotkey_id) {
                    rows.push(super::catalog::SettingRowDef {
                        key: definition.id.clone(),
                        title: definition.title.clone(),
                        subtitle: definition.description.clone(),
                        options: vec![super::catalog::SettingOption {
                            label: definition.default_key.clone(),
                            value: definition.default_key.clone(),
                        }],
                        keywords: ghostex_settings_catalog::search_keywords(&definition.id)
                            .iter()
                            .map(|word| word.to_string())
                            .collect(),
                    });
                }
            }
            if !section_ids.is_empty() && rows.is_empty() {
                return None;
            }
            let mut result = super::search::section_search(query, &title, &rows);
            if page_matches {
                result.section_matches = true;
            }
            Some((id, title, result))
        })
        .collect()
}

/// `createSettingsSidebarPages`: the pages the rail lists (filtered to those with matches while
/// searching) and the expandable sections of Hotkeys.
pub(crate) fn rail_pages(store: &SettingsStore) -> Vec<RailPage> {
    let searching = store.is_searching();
    let active_tab = store.active_tab();
    let general = store.general_search();
    let power_visible = store.keep_awake_on();
    let hotkey_sections = store.cached_hotkey_searches();
    let active_hotkey = store
        .active_section(SettingsTabId::Hotkeys)
        .unwrap_or_else(|| "general".to_string());
    let visible_hotkey_sections: Vec<RailSection> = hotkey_sections
        .iter()
        .filter(|(_, _, result)| should_show_section(result, None))
        .map(|(id, title, _)| RailSection {
            id: id.clone(),
            title: title.clone(),
            active: active_tab == SettingsTabId::Hotkeys && active_hotkey == *id,
            subsections: Vec::new(),
        })
        .collect();
    let has_matches = |tab: SettingsTabId, sections: &[RailSection]| -> bool {
        if !searching {
            return true;
        }
        match tab {
            // The Interface pages: one catalog section each (CDXC:Settings 2026-11-18 in model.rs).
            SettingsTabId::Theme => general.subsection_visible("theming", power_visible),
            SettingsTabId::TextFonts => general.subsection_visible("textFonts", power_visible),
            SettingsTabId::SizeZoom => general.subsection_visible("sizeZoom", power_visible),
            SettingsTabId::WindowLayout => {
                general.subsection_visible("windowLayout", power_visible)
            }
            SettingsTabId::Hotkeys => !sections.is_empty(),
            other => match other.general_group() {
                Some(group) => general.group_visible(group),
                None => store.tab_search(other).has_matches(),
            },
        }
    };
    SettingsTabId::RAIL_ORDER
        .into_iter()
        // OS Integration, Connectors and Debugging keep their own gate under their built-in
        // extension switch (CDXC:Extensions 2026-10-19 in official_extensions.rs).
        //
        // CDXC:Settings 2026-10-29 DECISION:
        // User (Q745, "rows only"): "Never hide pages; only rows inside pages". Show Advanced never takes a page out of this rail, so Workspaces, Cloud Boxes, Open In, OS Integration and Debugging stay listed whether it is on or off; it only shows or hides rows inside pages. This supersedes the 2026-09-26 decision (Debugging) and Q36-Q38 of 2026-10-21 (the other four) that took those pages out of the rail while it was off.
        .filter(|tab| {
            store.built_in_extension_allows_page(*tab)
                && match tab {
                    SettingsTabId::OsIntegration => store.os_integration_visible(),
                    SettingsTabId::Connectors => store.connectors_visible(),
                    SettingsTabId::Collab => store.collab_installed(),
                    // CDXC:Settings 2026-12-12 DECISION:
                    // User (Q1459, after the Layout row went and every row left on Window & Layout was a Power User Flag): "just hide window & layouts when on chill/regular from the sidebar". An exception to the 2026-10-29 rule above: this page is listed only while it shows its Power User Flags (Experience on Advanced, or one of its flags changed from its default).
                    SettingsTabId::WindowLayout => {
                        store.power_user_flags_shown(SettingsTabId::WindowLayout)
                    }
                    // Browser profiles are the built-in browser's (CDXC:CefRuntime 2026-12-08 in
                    // tabs/general/web_runtime.rs).
                    SettingsTabId::BrowserProfiles => {
                        !super::tabs::general::web_runtime::built_in_browser_removed()
                    }
                    _ => true,
                }
        })
        .filter_map(|tab| {
            let sections = match tab {
                SettingsTabId::Hotkeys => {
                    visible_hotkey_sections.iter().map(clone_section).collect()
                }
                _ => Vec::new(),
            };
            has_matches(tab, &sections).then_some(RailPage { tab, sections })
        })
        .collect()
}

fn clone_section(section: &RailSection) -> RailSection {
    RailSection {
        id: section.id.clone(),
        title: section.title.clone(),
        active: section.active,
        subsections: section.subsections.clone(),
    }
}

/// The rail's expanded pages and sections, and the motion of each fold (`crate::fold_motion`),
/// keyed `page:<tab>` and `section:<tab>:<section>`.
#[derive(Default)]
pub(crate) struct RailState {
    pub(crate) expanded_pages: HashMap<SettingsTabId, bool>,
    pub(crate) expanded_sections: HashMap<String, bool>,
    folds: RefCell<HashMap<String, FoldMotion>>,
}

impl RailState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// How open fold `key` is drawn this frame (0 to 1) and whether its content is drawn, for a
    /// state that is `open`. A state that changed without a press on its header (a search opening
    /// the Extensions group, a deep link landing in it) settles there at once.
    fn fold(&self, key: &str, open: bool) -> (f32, bool) {
        let mut folds = self.folds.borrow_mut();
        let motion = folds
            .entry(key.to_string())
            .or_insert_with(|| FoldMotion::settled(!open));
        if motion.collapsed() == open {
            motion.settle(!open);
        }
        (motion.fraction(), motion.present())
    }

    /// A press is about to turn fold `key` `open`: it animates there.
    fn fold_toward(&self, key: &str, open: bool, duration: std::time::Duration) {
        self.folds
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| FoldMotion::settled(open))
            .fold_to(!open, duration);
    }
}

/// The fold duration: the sidebar's Collapse animation speed, none under Reduce Motion (GPUI's
/// `reduce_motion`, which the app feeds the system setting).
fn rail_fold_duration(shell: &GpuiSettingsModalWindow, cx: &gpui::App) -> std::time::Duration {
    let ms = shell
        .store
        .read(cx)
        .f64("sidebarCollapseAnimationDurationMs")
        .max(0.0) as u64;
    fold_duration(ms, cx.reduce_motion())
}

/// `content` inside fold `key` of the rail.
fn rail_fold(
    shell: &GpuiSettingsModalWindow,
    key: String,
    content: impl IntoElement,
    cx: &mut Context<GpuiSettingsModalWindow>,
) -> AnyElement {
    let folds = shell.rail.folds.borrow();
    render_fold(
        cx.entity().clone(),
        folds.get(&key),
        move |shell: &mut GpuiSettingsModalWindow| shell.rail.folds.get_mut().get_mut(&key),
        content,
    )
}

/// The selected group's heading at the top of the sub-page list (sentence case, matching
/// CDXC:Settings 2026-11-08): T3 Code's quiet 12px group label in faded muted text.
pub(crate) fn rail_heading(p: &SettingsPalette, title: &'static str) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .px(px(SUB_RAIL_ROW_PADDING_X))
        .pt(px(4.0))
        .pb(px(6.0))
        .text_size(px(UI_TEXT_SMALL))
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(hsla(css_fade(p.muted, 0.8)))
        .child(ghostex_i18n::tr(title))
        .into_any_element()
}

/// CDXC:Settings 2026-09-12 DECISION:
/// User: Settings table-of-contents titles only navigate; only the small chevron on the right expands or collapses their entries. This replaces the full-header toggle behavior. 2026-10-19: "make the sidebar collapse/expand in the sidebar of settings animate please", with the "same animation as the project collapse/expand in the sidebar": every rail fold (Hotkeys' sections, their subsections, the Extensions group) grows and shrinks through the main sidebar's own fold (`crate::fold_motion`, its timing and easing), and its chevron turns with it. A search or a deep link that opens a fold shows it open without animating.
fn chevron(fraction: f32, color: gpui::Rgba) -> gpui::Svg {
    settings_icon(super::fields::icon::CHEVRON_RIGHT, 12.0, color).with_transformation(
        gpui::Transformation::rotate(gpui::percentage(0.25 * fraction)),
    )
}

/// One Settings navigation row. Independent dialogs supply their own destination.
pub(crate) fn rail_page(
    p: &SettingsPalette,
    id: &str,
    title: &str,
    icon: &'static str,
    active: bool,
    expanded: bool,
    press: BoundPress,
) -> gpui::Div {
    let selected = p.nav_selected();
    let wash = ui_hover_wash(p.foreground);
    let resting = p.muted;
    let fill_when_active = active && !expanded;
    h_flex()
        .w_full()
        .min_w_0()
        .gap(px(2.0))
        .rounded(px(MODAL_RADIUS_CONTROL))
        .when(fill_when_active, |this| this.bg(hsla(selected)))
        // CDXC:DesignSystem 2026-12-08: page, section and subsection names all show the UI
        // scale's one hover wash; the picked page keeps its stronger fill.
        .when(!expanded && !fill_when_active, |this| {
            this.hover(move |this| this.bg(hsla(wash)))
        })
        .child(
            h_flex()
                .id(SharedString::from(format!("rail-page-{}", id)))
                .role(gpui::Role::Button)
                .aria_label(title.to_owned())
                .aria_selected(active)
                .accessibility_id(format!("rail-page-{}", id))
                .flex_1()
                .min_w_0()
                .min_h(px(RAIL_ROW_HEIGHT))
                .px(px(SUB_RAIL_ROW_PADDING_X))
                .py(px(6.0))
                .gap(px(8.0))
                .items_center()
                .rounded(px(MODAL_RADIUS_CONTROL))
                .cursor_pointer()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(hsla(if active { p.foreground } else { resting }))
                .when(active, |this| this.font_weight(FontWeight::MEDIUM))
                .hover(|this| this.text_color(hsla(p.foreground)))
                .on_bound_press(press)
                .child(
                    settings_icon(icon, 16.0, if active { p.foreground } else { resting })
                        .flex_shrink_0(),
                )
                .child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .child(ghostex_i18n::tr(title).to_owned()),
                ),
        )
}

/// One rail page: its row and, when it has them and is expanded, its sections.
fn render_page(
    shell: &GpuiSettingsModalWindow,
    p: &SettingsPalette,
    page: RailPage,
    active_tab: SettingsTabId,
    cx: &mut Context<GpuiSettingsModalWindow>,
) -> AnyElement {
    let wash = ui_hover_wash(p.foreground);
    let dim = p.rail_dim();
    let tab = page.tab;
    let expanded = shell
        .rail
        .expanded_pages
        .get(&tab)
        .copied()
        .unwrap_or(false);
    let has_sections = !page.sections.is_empty();
    let page_fold_key = format!("page:{}", tab.id());
    let (page_fraction, page_present) = shell.rail.fold(&page_fold_key, has_sections && expanded);
    let active = active_tab == tab;
    let row = rail_page(
        p,
        tab.id(),
        tab.title(),
        tab.icon(),
        active,
        has_sections && expanded,
        bind_press(cx, move |shell, window, cx| {
            shell.select_page(tab, window, cx)
        }),
    )
    .when(has_sections, |this| {
        this.child(
            div()
                .id(SharedString::from(format!(
                    "rail-page-disclosure-{}",
                    tab.id()
                )))
                .role(gpui::Role::Button)
                .aria_label(format!("{} sections", tab.title()))
                .aria_expanded(expanded)
                .flex_shrink_0()
                .size(px(RAIL_ROW_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(MODAL_RADIUS_CONTROL))
                .cursor_pointer()
                .on_press(cx, move |shell, _window, cx| {
                    let open = !shell
                        .rail
                        .expanded_pages
                        .get(&tab)
                        .copied()
                        .unwrap_or(false);
                    let duration = rail_fold_duration(shell, cx);
                    shell
                        .rail
                        .fold_toward(&format!("page:{}", tab.id()), open, duration);
                    shell.rail.expanded_pages.insert(tab, open);
                    cx.notify();
                })
                .child(chevron(
                    page_fraction,
                    if active { p.foreground } else { p.muted },
                )),
        )
    });
    let mut group = v_flex().w_full().min_w_0().child(row);
    if has_sections && page_present {
        let mut list = v_flex().min_w_0().gap(px(2.0));
        for section in page.sections {
            let section_key = format!("{}:{}", tab.id(), section.id);
            let has_sub = !section.subsections.is_empty();
            let sub_expanded = has_sub
                && shell
                    .rail
                    .expanded_sections
                    .get(&section_key)
                    .copied()
                    .unwrap_or(false);
            let sub_fold_key = format!("section:{section_key}");
            let (sub_fraction, sub_present) = shell.rail.fold(&sub_fold_key, sub_expanded);
            let any_sub_active = section.subsections.iter().any(|(_, _, active)| *active);
            let section_id = section.id.clone();
            let button = div()
                .id(SharedString::from(format!("rail-section-{section_key}")))
                .role(gpui::Role::Button)
                .aria_label(section.title.clone())
                .aria_selected(section.active)
                .accessibility_id(format!("rail-section-{section_key}"))
                .flex_1()
                .min_w_0()
                .min_h(px(RAIL_ROW_HEIGHT))
                .py(px(6.0))
                // The section names start under the page's label, past its icon and gap.
                .pl(px(SUB_RAIL_ROW_PADDING_X + 24.0))
                .pr(px(SUB_RAIL_ROW_PADDING_X))
                .flex()
                .items_center()
                .rounded(px(MODAL_RADIUS_CONTROL))
                .cursor_pointer()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(hsla(if section.active { p.foreground } else { dim }))
                .when(section.active, |this| this.font_weight(FontWeight::MEDIUM))
                .when(!section.active, |this| {
                    this.hover(move |this| this.text_color(hsla(p.muted)).bg(hsla(wash)))
                })
                .on_press(cx, move |shell, window, cx| {
                    shell.select_section(tab, &section_id, window, cx);
                })
                .child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .child(tr_text(section.title.clone())),
                );
            let key_for_toggle = section_key.clone();
            let section_row =
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(button)
                    .when(has_sub, |this| {
                        this.child(
                            div()
                                .id(SharedString::from(format!(
                                    "rail-section-disclosure-{section_key}"
                                )))
                                .role(gpui::Role::Button)
                                .aria_label(format!("{} subsections", section.title))
                                .aria_expanded(sub_expanded)
                                .flex_shrink_0()
                                .size(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(MODAL_RADIUS_CONTROL))
                                .cursor_pointer()
                                .on_press(cx, move |shell, _window, cx| {
                                    let open = !shell
                                        .rail
                                        .expanded_sections
                                        .get(&key_for_toggle)
                                        .copied()
                                        .unwrap_or(false);
                                    let duration = rail_fold_duration(shell, cx);
                                    shell.rail.fold_toward(
                                        &format!("section:{key_for_toggle}"),
                                        open,
                                        duration,
                                    );
                                    shell
                                        .rail
                                        .expanded_sections
                                        .insert(key_for_toggle.clone(), open);
                                    cx.notify();
                                })
                                .child(chevron(
                                    sub_fraction,
                                    if any_sub_active || section.active {
                                        p.foreground
                                    } else {
                                        dim
                                    },
                                )),
                        )
                    });
            let mut section_block = v_flex().w_full().min_w_0().child(section_row);
            if has_sub && sub_present {
                // The gap above the first subsection sits inside the fold, so closing ends flush.
                let mut subsections = v_flex().w_full().min_w_0().pt(px(2.0)).gap(px(2.0));
                for (sub_id, sub_title, sub_active) in section.subsections {
                    let sub_target = sub_id.clone();
                    subsections = subsections.child(
                        div()
                            .id(SharedString::from(format!(
                                "rail-subsection-{}:{sub_id}",
                                tab.id()
                            )))
                            .role(gpui::Role::Button)
                            .aria_label(sub_title.clone())
                            .aria_selected(sub_active)
                            .w_full()
                            .min_w_0()
                            .min_h(px(RAIL_ROW_HEIGHT))
                            .py(px(6.0))
                            .pl(px(SUB_RAIL_ROW_PADDING_X + 34.0))
                            .pr(px(SUB_RAIL_ROW_PADDING_X))
                            .flex()
                            .items_center()
                            .rounded(px(MODAL_RADIUS_CONTROL))
                            .cursor_pointer()
                            .text_size(px(13.0))
                            .line_height(px(18.0))
                            .text_color(hsla(if sub_active { p.foreground } else { dim }))
                            .when(sub_active, |this| this.font_weight(FontWeight::MEDIUM))
                            .when(!sub_active, |this| {
                                this.hover(move |this| {
                                    this.text_color(hsla(p.muted)).bg(hsla(wash))
                                })
                            })
                            .on_press(cx, move |shell, window, cx| {
                                shell.select_section(tab, &sub_target, window, cx);
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .child(tr_text(sub_title)),
                            ),
                    );
                }
                section_block =
                    section_block.child(rail_fold(shell, sub_fold_key, subsections, cx));
            }
            list = list.child(section_block);
        }
        // The gap between the page row and its first section sits inside the fold too.
        group = group.child(rail_fold(
            shell,
            page_fold_key,
            v_flex().w_full().min_w_0().pt(px(2.0)).child(list),
            cx,
        ));
    }
    group.into_any_element()
}

/// One button in the narrow left icon rail: neutral icon + short label for a `RailTier`, with
/// `count` (the Updates count) muted in its top-right corner.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rail_group(
    p: &SettingsPalette,
    id: &str,
    title: &'static str,
    short: &'static str,
    icon: &'static str,
    selected: bool,
    count: Option<u64>,
    press: BoundPress,
) -> AnyElement {
    let fill = p.nav_selected();
    let wash = ui_hover_wash(p.foreground);
    let foreground = p.foreground;
    let icon_color = if selected { p.foreground } else { p.muted };
    v_flex()
        .id(SharedString::from(format!("rail-group-{}", id)))
        .role(gpui::Role::Button)
        .aria_label(title)
        .aria_selected(selected)
        .accessibility_id(format!("rail-group-{}", id))
        .relative()
        .w_full()
        .flex_shrink_0()
        .min_h(px(50.0))
        .px(px(1.0))
        .py(px(6.0))
        .gap(px(4.0))
        .items_center()
        .justify_center()
        .rounded(px(MODAL_RADIUS_CONTROL))
        .cursor_pointer()
        .text_color(hsla(icon_color))
        .when(selected, |this| this.bg(hsla(fill)))
        .when(!selected, |this| {
            this.hover(move |this| this.bg(hsla(wash)).text_color(hsla(foreground)))
        })
        .on_bound_press(press)
        .child(settings_icon(icon, 16.0, icon_color).flex_shrink_0())
        .child(
            div()
                .w_full()
                .text_center()
                .whitespace_normal()
                .text_size(px(UI_TEXT_MIN))
                .line_height(px(14.0))
                .when(selected, |this| this.font_weight(FontWeight::MEDIUM))
                .child(ghostex_i18n::tr(short)),
        )
        // CDXC:Updates 2026-11-05 DECISION: User (Q1360): the Updates row shows how many updates count (the top bar's number), muted. Since Updates stands on the icon rail by itself (CDXC:Settings 2026-12-05 in model.rs) the number sits muted in its button's top-right corner.
        .when_some(count, |this, count| {
            this.child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .right(px(4.0))
                    .text_size(px(UI_TEXT_COUNT))
                    .line_height(px(12.0))
                    .text_color(hsla(p.muted))
                    .child(count.to_string()),
            )
        })
        .into_any_element()
}

/// The two-column Settings sidebar: narrow icon rail (groups and lone pages) + the selected
/// group's sub-page list, left out while a page that stands on the rail alone is open.
pub(crate) fn render_rail(
    shell: &GpuiSettingsModalWindow,
    p: &SettingsPalette,
    pages: Vec<RailPage>,
    active_tab: SettingsTabId,
    cx: &mut Context<GpuiSettingsModalWindow>,
) -> AnyElement {
    let mut grouped: Vec<(RailTier, Vec<RailPage>)> = RailTier::ALL
        .into_iter()
        .map(|tier| (tier, Vec::new()))
        .collect();
    for page in pages {
        if let Some((_, bucket)) = grouped
            .iter_mut()
            .find(|(tier, _)| *tier == page.tab.tier())
        {
            bucket.push(page);
        }
    }
    // Empty groups (hidden by search, Experience/Power User Flags or disabled extensions) hide
    // their icon from the rail.
    grouped.retain(|(_, bucket)| !bucket.is_empty());
    let updates_count = shell
        .store
        .read(cx)
        .host_payload("updatesState")
        .and_then(|payload| payload["count"].as_u64())
        .filter(|count| *count > 0);

    let active_tier = active_tab.tier();
    let selected_tier = if grouped.iter().any(|(tier, _)| *tier == active_tier) {
        Some(active_tier)
    } else {
        grouped.first().map(|(tier, _)| *tier)
    };

    let remembered_tabs: HashMap<RailTier, SettingsTabId> = {
        let store = shell.store.read(cx);
        grouped
            .iter()
            .filter_map(|(tier, _)| store.group_last_tab(*tier).map(|tab| (*tier, tab)))
            .collect()
    };

    // About stands alone at the rail's bottom, under a spacer (CDXC:Settings 2026-12-05).
    let mut bottom_buttons: Vec<AnyElement> = Vec::new();
    let mut icon_buttons: Vec<AnyElement> = Vec::new();
    for (tier, bucket) in grouped.iter() {
        let button = {
            let selected = selected_tier == Some(*tier);
            let remembered = remembered_tabs.get(tier).copied();
            let target_tab = remembered
                .filter(|tab| bucket.iter().any(|page| page.tab == *tab))
                .unwrap_or(bucket[0].tab);
            let start_at_top = remembered.is_none();
            let active_in_bucket =
                active_tier == *tier && bucket.iter().any(|page| page.tab == active_tab);
            rail_group(
                p,
                tier.id(),
                tier.title(),
                tier.short_label(),
                tier.icon(),
                selected,
                (*tier == RailTier::Updates)
                    .then_some(updates_count)
                    .flatten(),
                bind_press(cx, move |shell, window, cx| {
                    if !active_in_bucket {
                        shell.select_page_from_group(target_tab, start_at_top, window, cx);
                    }
                }),
            )
        };
        if *tier == RailTier::About {
            bottom_buttons.push(button);
        } else {
            icon_buttons.push(button);
        }
    }
    if !bottom_buttons.is_empty() {
        icon_buttons.push(div().flex_1().min_h(px(4.0)).into_any_element());
        icon_buttons.extend(bottom_buttons);
    }

    // A page that stands on the rail alone has no page list beside it.
    let shows_sub_rail = selected_tier.is_some_and(|tier| tier.single_page().is_none());
    let mut sub_items: Vec<AnyElement> = Vec::new();
    if let Some(tier) = selected_tier.filter(|_| shows_sub_rail) {
        sub_items.push(rail_heading(p, tier.title()));
        if let Some((_, bucket)) = grouped.into_iter().find(|(t, _)| *t == tier) {
            for page in bucket {
                sub_items.push(render_page(shell, p, page, active_tab, cx));
            }
        }
    }

    rail_columns(
        p,
        icon_buttons,
        sub_items,
        shows_sub_rail,
        &shell.icon_rail_scroll,
        &shell.rail_scroll,
    )
}

/// The Settings navigation: the icon rail and, beside it, the selected group's page list.
///
/// CDXC:Settings 2026-12-12 DECISION:
/// User: "Redesign the settings page according to the T3 Code design", after "I want a UI like this [T3 Code], a simple, minimal, clean UI for everything." The navigation is T3 Code's quiet settings sidebar: flush with the window's left edge and its full height (its top band moves the window like the content's), one hairline on its right and no bordered or filled panels around the icon rail or the page list. Rows are 32px with a 16px icon and a 13px label in muted text; the picked one takes the theme's Selection fill (`SettingsPalette::nav_selected`) and its label turns to the text colour, the others show only the one hover wash; the group heading is T3's 12px faded label. The icon rail and its page list (the 2026-12-02, 2026-12-05 and 2026-12-12 decisions at `RailTier` in model.rs) stay, split by one faint hairline. Supersedes the two raised, rounded, bordered panels the rail and the list sat in.
pub(crate) fn rail_columns(
    p: &SettingsPalette,
    icon_buttons: Vec<AnyElement>,
    sub_items: Vec<AnyElement>,
    shows_sub_rail: bool,
    icon_scroll: &gpui::ScrollHandle,
    list_scroll: &gpui::ScrollHandle,
) -> AnyElement {
    let icon_rail = v_flex()
        .w(px(ICON_RAIL_WIDTH))
        .flex_shrink_0()
        .h_full()
        .when(shows_sub_rail, |this| {
            this.border_r_1().border_color(hsla(p.row_divider()))
        })
        .child(
            div()
                .id("settings-icon-rail")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(icon_scroll)
                .child(
                    v_flex()
                        .w_full()
                        .min_h_full()
                        .px(px(ICON_RAIL_PADDING_X))
                        .pb(px(ICON_RAIL_PADDING_Y))
                        .gap(px(2.0))
                        .children(icon_buttons),
                ),
        );

    let sub_rail = v_flex().flex_1().min_w_0().h_full().child(
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("settings-rail-list")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(list_scroll)
                    .child(
                        v_flex()
                            .w_full()
                            .min_h_full()
                            .px(px(SUB_RAIL_PADDING_X))
                            .pb(px(SUB_RAIL_PADDING_Y))
                            .gap(px(2.0))
                            .children(sub_items),
                    ),
            )
            .child(app_vertical_scrollbar(list_scroll)),
    );

    v_flex()
        .flex_shrink_0()
        .w(px(if shows_sub_rail {
            RAIL_WIDTH
        } else {
            SINGLE_NAV_WIDTH
        }))
        .h_full()
        .border_r_1()
        .border_color(hsla(p.hairline))
        // The top band moves the window, as the content column's does (CDXC:Settings 2026-12-05
        // on `close` in shell.rs).
        .child(
            crate::app::render::window_drag_region::child_window_move_region(
                div().id("settings-rail-drag-band"),
            )
            .flex_shrink_0()
            .w_full()
            .h(px(HEADING_HEIGHT)),
        )
        .child(
            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_stretch()
                .child(icon_rail)
                .when(shows_sub_rail, |this| this.child(sub_rail)),
        )
        .into_any_element()
}

/// Horizontal padding inside the narrow icon rail.
const ICON_RAIL_PADDING_X: f32 = 4.0;
/// Space under the last icon-rail button.
const ICON_RAIL_PADDING_Y: f32 = 8.0;
/// Horizontal padding inside the page list (T3 Code's `p-2` sidebar group).
const SUB_RAIL_PADDING_X: f32 = 8.0;
/// Space under the last page of the list.
const SUB_RAIL_PADDING_Y: f32 = 10.0;
/// Horizontal padding inside each page row (T3 Code's `px-2` menu button).
const SUB_RAIL_ROW_PADDING_X: f32 = 8.0;
/// A page, section or subsection row's height (T3 Code's `h-8` menu button).
const RAIL_ROW_HEIGHT: f32 = 32.0;

/// `SettingsSearchNoMatchesNotice`: what a page shows when the search leaves nothing on it, with
/// buttons to the pages that do match.
pub(crate) fn render_no_matches(
    p: &SettingsPalette,
    active_tab: SettingsTabId,
    matching: &[SettingsTabId],
    on_select: impl Fn(SettingsTabId, &mut gpui::Window, &mut gpui::App) + Clone + 'static,
) -> AnyElement {
    let others: Vec<SettingsTabId> = matching
        .iter()
        .copied()
        .filter(|tab| *tab != active_tab)
        .collect();
    // A section card of its own (CDXC:Settings 2026-12-12 on `settings_section` in fields/row.rs).
    v_flex()
        .w_full()
        .items_center()
        .px(px(16.0))
        .py(px(24.0))
        .rounded(px(MODAL_RADIUS_SECTION))
        .border_1()
        .border_color(hsla(p.hairline))
        .bg(hsla(p.raised))
        .text_size(px(UI_TEXT_BODY))
        .line_height(px(20.0))
        .text_color(hsla(p.muted))
        .child(if others.is_empty() {
            "No settings match your search."
        } else {
            "No settings on this page match your search."
        })
        .when(!others.is_empty(), |this| {
            this.child(
                h_flex()
                    .mt(px(12.0))
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(ghostex_i18n::tr("Matches on:"))
                    .children(others.into_iter().map(|tab| {
                        let on_select = on_select.clone();
                        let fills = neutral_button_fills(p.light);
                        h_flex()
                            .id(SharedString::from(format!("no-matches-{}", tab.id())))
                            .role(gpui::Role::Button)
                            .aria_label(tab.title())
                            .h(px(32.0))
                            .pl(px(10.0))
                            .pr(px(12.0))
                            .gap(px(6.0))
                            .items_center()
                            .rounded(px(MODAL_RADIUS_CONTROL))
                            .border_1()
                            .border_color(transparent())
                            .bg(hsla(fills.rest))
                            .text_color(hsla(p.foreground))
                            .cursor_pointer()
                            .hover(move |this| this.bg(hsla(fills.hover)))
                            .active(move |this| this.bg(hsla(fills.pressed)))
                            .on_click(move |_: &ClickEvent, window, cx| on_select(tab, window, cx))
                            .child(settings_icon(tab.icon(), 16.0, p.foreground))
                            .child(ghostex_i18n::tr(tab.title()))
                    })),
            )
        })
        .into_any_element()
}
