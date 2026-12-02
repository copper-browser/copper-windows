//! Privacy (`Settings.swift` 486–515, `PrivacySettings.swift`): blocking
//! ads and trackers, site permissions, the daily ping, and clearing what
//! sites keep.
//!
//! The shield's switch says what is really happening: when a block list
//! couldn't be built, the card says why and nothing claims to be blocked.
//! Under it, one switch per kind of list (Ads, Trackers, Cookie banners,
//! Regional lists) and your own filters: a list's address and rules, kept
//! only once Save is pressed (Mac `ShieldListLines`). The rules field is one
//! line: rules are separated by spaces, as a pasted list arrives.
//! History and cookies are cleared only after a yes in the window's
//! question bar; the cache clears at once. Cookies and the cache are
//! cleared in every profile's jar, the default one too; saved passwords
//! are never touched.

use super::{on, redraw};
use crate::chrome::glyph;
use crate::platform::{Shell, Win};
use crate::settings::Page;
use crate::settings::form::{Form, Tone};
use copper_engine::{Engine, Profile, WebsiteDataKinds};
use copper_shell_core::{Question, ShellView, shield};
use copper_shield::lists::{self, Kind};
use std::cell::RefCell;

/// Your own filters while they are edited, before Save: (rules, address);
/// and the note Save left (lines skipped, the list didn't download).
#[derive(Default)]
struct Custom {
    editing: Option<(String, String)>,
    note: Option<String>,
}

thread_local! {
    static CUSTOM: RefCell<Custom> = RefCell::default();
}

/// The fields' text: what is being typed, else what is kept.
fn custom_fields(shell: &Shell) -> (String, String) {
    CUSTOM
        .with(|c| c.borrow().editing.clone())
        .unwrap_or_else(|| {
            let s = shell.settings();
            (
                s.shield_custom_rules()
                    .split('\n')
                    .collect::<Vec<_>>()
                    .join(" "),
                s.shield_custom_url().to_string(),
            )
        })
}

/// Redraw the page once the lists being compiled have arrived.
fn redraw_when_ready(shell: &Shell) {
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        for _ in 0..600 {
            copper_win_rt::sleep(std::time::Duration::from_millis(100)).await;
            if !shield::busy::<Win>() {
                break;
            }
        }
        if let Some(s) = weak.upgrade() {
            redraw(&s, "privacy");
        }
    });
}

/// Save your own filters (Mac `ShieldListLines.save`).
fn save_custom(shell: &Shell) {
    let (rules, url) = custom_fields(shell);
    let rules = lists::rules_from_line(&rules);
    let note = shield::save_custom::<Win>(shell, &rules, &url, |s, trouble| {
        if let Some(t) = trouble {
            CUSTOM.with(|c| c.borrow_mut().note = Some(t));
        }
        redraw_when_ready(s);
    });
    CUSTOM.with(|c| {
        let mut c = c.borrow_mut();
        c.editing = None;
        c.note = note;
    });
    redraw_when_ready(shell);
}

/// Privacy: the shield, permissions, and clearing what sites keep.
pub(super) struct Privacy;

/// The site in front, as the shield keys it (no `www.`).
fn site_here(shell: &Shell) -> Option<String> {
    let url = shell.browser().active().map(|t| t.url.clone())?;
    copper_shell_core::util::site_key(&url)
}

/// History syncs to Copper Cloud now: clearing it here clears it there.
fn history_syncs() -> bool {
    copper_shell_core::cloud::get().is_some_and(|c| c.sync.active(copper_cloud::Domain::History))
}

/// Ask in the window's question bar; `then` runs on yes only.
fn confirm(
    shell: &Shell,
    title: &str,
    detail: String,
    yes: &str,
    then: impl FnOnce(&Shell) + 'static,
) {
    let weak = shell.downgrade();
    shell.view().ask(
        shell,
        Question {
            title: title.into(),
            detail: Some(detail),
            deny: "Cancel".into(),
            allow: yes.into(),
        },
        Box::new(move |allowed| {
            if allowed && let Some(s) = weak.upgrade() {
                then(&s);
            }
        }),
    );
}

/// Every address, here and — while history syncs — on Copper Cloud.
fn clear_history(shell: &Shell) {
    shell.history_mut().clear();
    shell.history_changed();
    copper_shell_core::cloud::history_cleared();
    shell.toast("History cleared");
}

/// Clear `kinds` from every profile's jar (the default one first), then
/// say `done`.
fn clear_jars(shell: &Shell, kinds: WebsiteDataKinds, done: &'static str) {
    // Pages' kept pictures go with whatever is cleared (Mac `Covers.clear`).
    shell.cover_store().remove_all();
    let mut names: Vec<Option<String>> = vec![None];
    names.extend(shell.browser().profiles().into_iter().map(Some));
    let engine = shell.engine().clone();
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        let mut failed = false;
        for name in names {
            let id = copper_shell_core::shell::pages::profile_id(name.as_deref());
            match engine.profile(&id, false) {
                Ok(p) => {
                    if let Err(e) = p.clear_website_data(None, kinds).await {
                        tracing::warn!("clearing {}: {e}", id.as_str());
                        failed = true;
                    }
                }
                Err(e) => {
                    tracing::warn!("profile {}: {e}", id.as_str());
                    failed = true;
                }
            }
        }
        if let Some(s) = weak.upgrade() {
            s.toast(if failed {
                "Some of it couldn't be cleared — try again"
            } else {
                done
            });
        }
    });
}

impl Page for Privacy {
    fn id(&self) -> &'static str {
        "privacy"
    }
    fn title(&self) -> &'static str {
        "Privacy"
    }
    fn blurb(&self) -> &'static str {
        "Blocking ads and trackers, site permissions, the daily ping, and clearing what sites keep."
    }
    fn glyph(&self) -> char {
        glyph::SHIELD
    }

    fn draw(&self, shell: &Shell) -> Form {
        let enabled = shield::enabled::<Win>(shell);
        let trouble = shield::trouble::<Win>();
        let here = site_here(shell);
        let mut f = Form::default();
        let sec = f.section("Blocking");
        sec.switch(
            "Block ads and trackers",
            Some("Third parties whose only job is to watch"),
            "shield",
            enabled,
        )
        .anchor("privacy.shield")
        .keywords(&["ad blocker", "tracking", "shield"]);
        match (&trouble, enabled) {
            (Some(why), true) => {
                sec.button(
                    why,
                    Some(
                        "Nothing is being blocked until this clears — try again, or restart Copper",
                    ),
                    "retry",
                    "Try again",
                    false,
                )
                .tone(Tone::Error);
            }
            (None, true) => {
                if let Some(site) = &here {
                    let paused = shield::paused_on::<Win>(shell, site);
                    sec.switch(
                        &format!("Block on {site}"),
                        Some("Turn off here if the site breaks — the page reloads"),
                        "here",
                        !paused,
                    )
                    .anchor("privacy.here");
                }
            }
            _ => {}
        }

        if enabled {
            // Mac `ShieldListLines`: the lists under the main switch.
            for kind in [Kind::Ads, Kind::Trackers, Kind::Cookies, Kind::Regional] {
                sec.switch(
                    kind.title(),
                    Some(&shield::kind_detail::<Win>(kind)),
                    &format!("kind-{}", kind.key()),
                    shield::kind_on::<Win>(shell, kind),
                )
                .anchor(&format!("privacy.shield.{}", kind.key()));
            }
            let (rules, url) = custom_fields(shell);
            let note = CUSTOM.with(|c| c.borrow().note.clone());
            sec.button(
                Kind::Custom.title(),
                Some(
                    &note
                        .clone()
                        .unwrap_or_else(|| shield::custom_detail::<Win>(shell)),
                ),
                "custom-save",
                "Save",
                false,
            )
            .anchor("privacy.shield.custom")
            .keywords(&[
                "custom filters",
                "filter list",
                "my filters",
                "ublock filters",
                "block rules",
                "subscribe",
            ]);
            if note.is_some() {
                sec.tone(Tone::Error);
            }
            sec.field(
                "Filter list address",
                None,
                "custom-url",
                &url,
                "A filter list's address (https://…)",
            )
            .on_submit("custom-save", None);
            sec.field(
                "Rules",
                Some("||host^, a host, ##selector, site.com##selector — spaces between"),
                "custom-rules",
                &rules,
                "||ads.example.com^   ##.banner   example.com##.popup",
            )
            .on_submit("custom-save", None)
            .mono();
        }

        let sec = f.section("Permissions");
        sec.button(
            "Camera and microphone",
            Some("What each site was allowed or refused"),
            "forget-capture",
            "Forget choices",
            false,
        )
        .anchor("privacy.capture")
        .keywords(&[
            "permissions",
            "webcam",
            "mic",
            "site permissions",
            "forget choices",
        ]);

        // Mac `Fork/Ping.swift`.
        let sec = f.section("Usage");
        sec.switch(
            "Send an anonymous daily ping",
            Some("Once a day: Copper version, Windows version, processor. No ID, no addresses"),
            "ping",
            shell.settings().pings(),
        )
        .anchor("privacy.ping")
        .keywords(&[
            "telemetry",
            "analytics",
            "usage",
            "ping",
            "statistics",
            "stats",
            "phone home",
            "active users",
        ]);

        let sec = f.section("Clear browsing data");
        sec.button(
            "History",
            Some("Every address you have been to"),
            "history",
            "Clear…",
            false,
        )
        .anchor("privacy.history")
        .button(
            "Cookies and sign-ins",
            Some("Signs you out of every site, in every space"),
            "cookies",
            "Sign out of everything…",
            false,
        )
        .anchor("privacy.cookies")
        .button(
            "Cache",
            Some("Only what was fetched to draw pages"),
            "cache",
            "Clear",
            false,
        )
        .anchor("privacy.cache");
        f
    }

    fn act(&self, shell: &Shell, action: &str, value: &str) {
        match action {
            "shield" => shield::set_enabled::<Win>(shell, on(value)),
            "ping" => shell.update_settings(|s| s.set_pings(on(value))),
            "forget-capture" => crate::chrome::permit::forget_capture(shell),
            "custom-url" | "custom-rules" => CUSTOM.with(|c| {
                let fields = custom_fields(shell);
                let mut c = c.borrow_mut();
                let (rules, url) = c.editing.get_or_insert(fields);
                *(if action == "custom-url" { url } else { rules }) = value.to_string();
            }),
            "custom-save" => save_custom(shell),
            kind if kind.starts_with("kind-") => {
                if let Some(k) = Kind::from_key(&kind["kind-".len()..]) {
                    shield::set_kind::<Win>(shell, k, on(value));
                    redraw_when_ready(shell);
                }
            }
            "retry" => {
                shield::retry::<Win>(shell);
                let weak = shell.downgrade();
                copper_win_rt::spawn_local(async move {
                    copper_win_rt::sleep(std::time::Duration::from_millis(600)).await;
                    if let Some(s) = weak.upgrade() {
                        redraw(&s, "privacy");
                    }
                });
            }
            "here" => {
                if let Some(site) = site_here(shell) {
                    shield::set_paused::<Win>(shell, &site, !on(value));
                }
            }
            "history" => {
                let detail = if history_syncs() {
                    "Every address you have been to goes from this PC and from Copper Cloud, for every computer signed in as you. This can't be undone."
                } else {
                    "Every address you have been to goes from this PC. Tabs, bookmarks and passwords stay. This can't be undone."
                };
                confirm(
                    shell,
                    "Clear all history?",
                    detail.into(),
                    "Clear History",
                    clear_history,
                );
            }
            "cookies" => {
                let detail = if shell.browser().profiles().is_empty() {
                    "Cookies and site data are deleted, so every site asks you to sign in again. Saved passwords stay."
                } else {
                    "Cookies and site data are deleted — in every space and profile, so every site asks you to sign in again. Saved passwords stay."
                };
                confirm(
                    shell,
                    "Sign out of every site?",
                    detail.into(),
                    "Sign Out of Everything",
                    |s| clear_jars(s, WebsiteDataKinds::ALL, "Signed out of every site"),
                );
            }
            "cache" => clear_jars(shell, WebsiteDataKinds::CACHES, "Cache cleared"),
            _ => {}
        }
    }
}
