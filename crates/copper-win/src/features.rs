//! The lanes (`docs/APP.md` › Lanes), started in the order the shell
//! expects: shield, curtain, updates, forms, cloud, canvas, agents. Each
//! lives in copper-shell-core; this wires each to the window and to every
//! page as it is made.

use crate::platform::{Shell, Win};
use copper_core::browser::TabId;
use copper_engine::{LoadState, PageEvent, PageView};
use copper_engine_webview2::WebView2Page;
use copper_shell_core::{curtain, shield};
use std::rc::Rc;

/// Start every lane and hook every page.
pub fn register(shell: &Shell) {
    shield::start(shell);
    crate::perf::step("f:shield");
    // The anonymous daily ping (Mac `Ping.start`): never in a test world or
    // a debug build.
    copper_shell_core::ping::start(shell, crate::sys::user::ping_os());
    curtain::start(shell);
    // The hide-anything picker's state shows in the palette's offers; a
    // change redraws the chrome that reads it.
    curtain::on_change::<Win>(Rc::new(|s: &Shell| s.view().sync(s)));
    crate::perf::step("f:curtain");
    crate::updates::register(shell);
    crate::perf::step("f:updates");
    crate::forms::register(shell);
    crate::perf::step("f:forms");
    crate::cloud::register(shell);
    crate::perf::step("f:cloud");
    crate::canvas::register(shell);
    crate::perf::step("f:canvas");
    crate::agents::register(shell);
    crate::perf::step("f:agents");
    crate::addons::register(shell);
    crate::perf::step("f:addons");
    crate::panels::register(shell);
    crate::perf::step("f:panels");
    crate::settings::register(shell);
    crate::perf::step("f:settings");
    crate::find::register(shell);
    crate::perf::step("f:find");
    crate::palette::register(shell);
    crate::perf::step("f:palette");
    crate::little::register(shell);
    crate::air_traffic::register(shell);
    crate::session_restore::register(shell);
    page_commands(shell);
    shell.on_page_created(page_created);
    let pages: Vec<(TabId, WebView2Page)> = shell
        .pages_map()
        .borrow()
        .iter()
        .map(|(id, slot)| (id.clone(), slot.page.clone()))
        .collect();
    for (id, page) in pages {
        page_created(shell, &id, &page);
    }
}

/// The page commands the lanes bring.
fn page_commands(shell: &Shell) {
    use crate::chrome::glyph;
    use crate::commands::Command;
    let r = shell.view().commands();
    r.add(
        Command::new(
            "hide-anything",
            "Hide Something on This Page",
            glyph::HIDDEN,
            curtain::toggle,
        )
        .when(|s| curtain::here(s).is_some()),
    );
    r.add(
        Command::new(
            "shield-here",
            "Pause or Resume Shield Here",
            glyph::SHIELD,
            |s| {
                let Some(site) = s.browser().active().map(|t| t.url.clone()).and_then(|u| {
                    url::Url::parse(&u)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                }) else {
                    return;
                };
                let off = !shield::paused_on(s, &site);
                shield::toggle_here(s, &site, off);
            },
        )
        .when(|s| shield::enabled(s) && s.active_page().is_some()),
    );
    r.add(
        Command::new("reader", "Reading Mode", glyph::DOC, crate::reader::toggle)
            .when(|s| s.active_id().is_some()),
    );
}

/// A tab's page was just made, before its first load: the block list, the
/// hidden-element style sheets and the picker; then its events, for the
/// picker's messages and its moves.
pub fn page_created(shell: &Shell, id: &TabId, page: &WebView2Page) {
    shield::protect(shell, page);
    curtain::dress(shell, id, page);
    // Alt+click on a link: a new pane beside (Mac ⌥-click).
    copper_shell_core::split::dress(page);
    crate::panels::peek::dress(shell, id, page);
    crate::reader::forget(id);
    let mut events = page.events();
    let weak = shell.downgrade();
    let tab = id.clone();
    let page_id = page.page_id();
    copper_win_rt::spawn_local(async move {
        while let Some(ev) = events.next().await {
            let Some(shell) = weak.upgrade() else { break };
            // The tab may have a newer page (after a crash or a sleep);
            // this one's events no longer speak for it.
            if shell.slot(&tab).map(|s| s.page.page_id()) != Some(page_id) {
                break;
            }
            match ev {
                PageEvent::ScriptMessage { name, body } if name == curtain::HANDLER => {
                    curtain::message(&shell, &tab, &body);
                }
                PageEvent::ScriptMessage { name, body }
                    if name == copper_shell_core::split::ALT_CLICK =>
                {
                    if let Some(url) = copper_shell_core::split::alt_clicked(&body) {
                        shell.split_link(&tab, &url);
                    }
                }
                PageEvent::ScriptMessage { name, body }
                    if name == copper_shell_core::peek::HANDLER =>
                {
                    crate::panels::peek::message(&shell, &tab, &body);
                }
                PageEvent::Load(LoadState::Started { .. }) => crate::reader::forget(&tab),
                PageEvent::Load(LoadState::Committed { .. }) => {
                    curtain::navigated(&shell, &tab);
                    crate::find::page_moved(&shell, &tab);
                }
                _ => {}
            }
        }
        curtain::page_gone::<Win>(page_id);
        if let Some(shell) = weak.upgrade()
            && shell.slot(&tab).is_none()
        {
            crate::reader::forget(&tab);
        }
    });
}
