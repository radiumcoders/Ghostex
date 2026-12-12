//! What each rail icon shows and does in the desktop app. The web build has its own
//! (apps/gpui-web/src/app/web_host/sidebar_rail.rs) for the items a page can open.

use gpui::Window;
use serde_json::json;

use super::model::{RailExtensionView, RailItemState, RailLinkPin};
use crate::GhostexGpuiApp;
use crate::app::claude_web::{TakeoverPage, WebPlace};
use crate::app::native_sidebar::actions::NativeSidebarAction;

fn rail_web_place(key: &str) -> Option<WebPlace> {
    match key {
        "claude" => Some(WebPlace::Claude),
        "grok" => Some(WebPlace::Grok),
        "codexWeb" => Some(WebPlace::Codex),
        _ => None,
    }
}

impl GhostexGpuiApp {
    /// What item `key` shows now: whether it applies here and whether its page or view is on screen.
    pub(crate) fn sidebar_rail_item_state(&self, key: &str, _cx: &gpui::App) -> RailItemState {
        let mut state = RailItemState::default();
        let snapshot = self.native_sidebar.snapshot.as_ref();
        if let Some(place) = rail_web_place(key) {
            state.available = place.enabled() && self.titlebar_mode_available(place.mode());
            state.showing = self.web_place_on() == Some(place);
            return state;
        }
        match key {
            // Settings and the compact Theme editor are windows over the app, never a view on the
            // rail, so neither shows as on (CDXC:Sidebar 2026-11-25 on gx-core `RAIL_FOOT_ITEM`).
            "search" | "commands" | "settings" | "theme" => state.available = true,
            // The Usage takeover (app/window/usage_window/): on while it is on screen.
            "usage" => {
                state.available = true;
                state.showing = self.takeover_page_on() == Some(TakeoverPage::Usage);
            }
            // CDXC:Chief 2026-11-27 DECISION:
            // User: "icon in the rail for a Ask Ghostex AI shows red dot when it needs something lets not show dot on thhat rail icon pls". The rail's Ask Ghostex AI button draws no dot or badge in any state of its session (needs you or working); its sidebar row, notifications, Needs you and Inbox still show it.
            "mainHub" => {
                let chief = snapshot
                    .and_then(|snapshot| snapshot.chiefs.iter().find(|chief| chief.is_local));
                state.available = true;
                state.showing = chief.is_some_and(|chief| chief.is_focused) && !self.claude_on();
            }
            "agentsHub" => {
                state.available = true;
                state.showing = self.takeover_page_on() == Some(TakeoverPage::AgentsHub);
            }
            "allAutomations" => {
                state.available = true;
                state.showing = self.takeover_page_on() == Some(TakeoverPage::AllAutomations);
            }
            "hermes" => {
                state.available = snapshot.is_some_and(|snapshot| snapshot.bots_enabled);
                state.showing = snapshot.is_some_and(|snapshot| snapshot.bots_mode);
            }
            // The GBots space (CDXC:GBots 2026-12-10 in gx-core sidebar_view/gbots.rs).
            "gbots" => {
                state.available = snapshot.is_some_and(|snapshot| snapshot.gbots_available);
                state.showing = snapshot.is_some_and(|snapshot| snapshot.gbots_mode);
            }
            // CDXC:Autopilot 2026-12-05 DECISION in gx-core sidebar_view/chief.rs
            // `split_autopilot_rows`: shown while some computer has an Autopilot row; on while the
            // sidebar shows only those rows; a dot while one of them needs the user.
            "autopilot" => {
                state.available = snapshot.is_some_and(|snapshot| snapshot.autopilot_available);
                state.showing = snapshot.is_some_and(|snapshot| snapshot.autopilot_mode);
                state.dot = snapshot.is_some_and(|snapshot| snapshot.autopilot_needs_you);
            }
            "voiceCall" => {
                state.available = crate::app::voice_agent::voice_agent_on();
                state.showing = self.voice_agent.active();
            }
            _ => {}
        }
        state
    }

    /// The pinned link `key` (`link:<id>`) as its rail button shows it, while the link is saved.
    pub(crate) fn sidebar_rail_link_pin(&self, key: &str) -> Option<RailLinkPin> {
        let id = ghostex_gx_core::sidebar_rail::rail_link_pin_id(key)?;
        let link = crate::app::custom_links::saved_custom_link(id)?;
        let icon = link.icon.as_deref().map(|icon_id| {
            crate::app::helpers::gpui_sidebar_command_icon_asset_path(Some(icon_id))
        });
        let image = if icon.is_some() {
            None
        } else {
            crate::browser_favicon_cache_lookup(&link.url, None).map(|favicon| favicon.image)
        };
        let showing = self.web_place_on() == Some(WebPlace::Link)
            && crate::app::custom_links::custom_link_page_link()
                .is_some_and(|showing| showing.id == link.id);
        Some(RailLinkPin {
            label: link.label(),
            id: link.id,
            icon,
            image,
            showing,
        })
    }

    /// Every enabled app-wide extension with a side panel view this project can show, by title:
    /// the rail's Extensions rows in ⋯ (CDXC:Sidebar 2026-12-10 on gx-core
    /// `RAIL_EXTENSION_PIN_PREFIX`).
    pub(crate) fn sidebar_rail_extension_views(&self) -> Vec<RailExtensionView> {
        let mut views: Vec<RailExtensionView> = self
            .extensions_snapshot
            .installed
            .keys()
            .filter_map(|id| self.sidebar_rail_extension_view(id))
            .collect();
        views.sort_by(|left, right| {
            left.title
                .to_lowercase()
                .cmp(&right.title.to_lowercase())
                .then_with(|| left.id.cmp(&right.id))
        });
        views
    }

    /// The pinned extension view `key` (`ext:<id>`) while its extension is on and its view can
    /// open here; a pin of one that is off, hidden here or uninstalled is not drawn.
    pub(crate) fn sidebar_rail_extension_pin(&self, key: &str) -> Option<RailExtensionView> {
        let id = ghostex_gx_core::sidebar_rail::rail_extension_pin_id(key)?;
        self.sidebar_rail_extension_view(id)
    }

    fn sidebar_rail_extension_view(&self, id: &str) -> Option<RailExtensionView> {
        let extension_id = crate::ExtensionId::new(id)?;
        let mode = crate::TitlebarMode::Extension(extension_id);
        if !self.extension_view_installed(extension_id) || !self.titlebar_mode_available(mode) {
            return None;
        }
        // A project extension launches from the work area header only; its saved rail pin is
        // kept but not drawn (CDXC:Sidebar 2026-12-10 on gx-core `RAIL_EXTENSION_PIN_PREFIX`).
        // A side panel the snapshot has not listed yet is a sidebar extension's: app-wide.
        let extension = self.extensions_snapshot.installed.get(id);
        if extension.is_some_and(|extension| {
            extension.scope != crate::app::extensions::GpuiExtensionScope::App
        }) {
            return None;
        }
        Some(RailExtensionView {
            id: id.to_string(),
            title: self.extension_view_title(extension_id),
            image: extension.map(|extension| extension.icon_image.clone()),
            showing: self.active_mode == mode,
        })
    }

    /// A click on a pinned extension view, or its ⋯ row: opens or focuses its view in the side
    /// panel, through the same path as `ghostex extensions open` (app/extensions/open_view.rs).
    pub(crate) fn run_sidebar_rail_extension(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) {
        let Some(extension_id) = crate::ExtensionId::new(id) else {
            return;
        };
        let mode = crate::TitlebarMode::Extension(extension_id);
        if self.active_mode == mode {
            self.focus_project_editor_surface(mode, window, cx);
            return;
        }
        if let Err(error) = self.open_extension_view_in_side_panel(
            id,
            None,
            ghostex_gx_core::ExtensionViewOpenMode::Show,
            false,
            cx,
        ) {
            log::warn!("Rail: could not open the extension view {id}: {error}");
        }
    }

    /// A click on a pinned link: its page opens, or closes when it is the one showing.
    pub(crate) fn run_sidebar_rail_link(
        &mut self,
        id: &str,
        _window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) {
        let showing = self.web_place_on() == Some(WebPlace::Link)
            && crate::app::custom_links::custom_link_page_link()
                .is_some_and(|showing| showing.id == id);
        if showing {
            self.turn_claude_off(cx);
        } else {
            self.open_custom_link(id, cx);
        }
    }

    /// A click on item `key`, on the rail or its ⋯ menu.
    pub(crate) fn run_sidebar_rail_item(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) {
        if let Some(place) = rail_web_place(key) {
            self.toggle_web_place(place, window, cx);
            return;
        }
        let sidebar_action = |action: &str| json!({"type": "sidebarAction", "action": action});
        match key {
            "search" => self.dispatch_native_sidebar_ui(sidebar_action("sessions"), cx),
            "commands" => self
                .dispatch_native_sidebar_ui(sidebar_action(ghostex_gx_core::COMMANDS_ACTION), cx),
            "mainHub" => self.handle_native_sidebar_action(
                &NativeSidebarAction {
                    command: json!({ "type": "chief", "op": "open" }),
                },
                window,
                cx,
            ),
            "agentsHub" => self.toggle_takeover_page(TakeoverPage::AgentsHub, window, cx),
            "allAutomations" => self.toggle_takeover_page(TakeoverPage::AllAutomations, window, cx),
            "hermes" => self.toggle_native_sidebar_bots_mode(cx),
            "gbots" => self.toggle_native_sidebar_gbots_mode(cx),
            "autopilot" => self.toggle_native_sidebar_autopilot_mode(cx),
            "voiceCall" => self.toggle_voice_agent_conversation(cx),
            "usage" => self.toggle_usage_takeover(cx),
            // The ☰ menu's Settings row and the Settings hotkey open it the same way.
            "settings" => {
                self.open_app_modal_from_bridge(json!({ "modal": "settings", "type": "open" }), cx)
            }
            // Beside the pinned Theme button that was clicked (render.rs), or beside ⋯ for its
            // menu's Theme row; the editor keeps inside the window (native_app_modal_lifecycle.rs).
            "theme" => {
                if self.sidebar_rail.theme_editor_anchor.get().is_none() {
                    self.sidebar_rail
                        .theme_editor_anchor
                        .set(self.sidebar_rail.more_bounds.get());
                }
                self.open_gpui_theme_editor_modal(&serde_json::Value::Null, cx);
            }
            _ => {}
        }
    }

    /// CDXC:Sidebar 2026-12-08 WHY:
    /// User: "the rail's context menu is being hidden behind the sidebar when it's collapsed by default, then I hover and click for the menu". The hover sidebar floats in a pop-up window of its own (floating_reveal/window.rs), and a rail menu is drawn inside the main window, so no paint order there can put the menu above it. Opening a rail menu therefore slides the floating panel away (none of the rail menus' rows need the sidebar, and the menu hangs from the rail, so nothing moves under the pointer), and the rail's hover reveal waits while the menu is open so it cannot float the panel back over it. When the floating panel is drawn inside the main window instead, the menu's `deferred` priority puts it on top and this can go.
    pub(crate) fn hold_sidebar_rail_reveal_for_menu(&mut self, cx: &mut gpui::Context<Self>) {
        self.sidebar_rail.reveal_generation += 1;
        if std::mem::take(&mut self.sidebar_rail.reveal_armed) {
            self.disarm_floating_reveal_edge();
        }
        self.close_floating_reveal(cx);
    }
}
