//! Air Traffic Control on Windows (Mac `Fork/AirTraffic.swift`,
//! `Fork/AirTrafficSettings.swift`): links from other apps go where the
//! first rule that fits says — a space, and a tab or Little Copper. The
//! rules and their matching are copper-core's `air_traffic`, kept in
//! `air-traffic.json` beside the session in the Mac's format.
//!
//! Who sent a link is the program that started the `copper.exe` that
//! carried it (`slack.exe`, `outlook.exe`): Windows starts the default
//! browser from the app that opened the link. A console in between (`start
//! https://…` in a terminal) counts as the app it runs in, as on the Mac.
//!
//! Windows has one browser window: a rule's "New Window" lands as a tab.

use crate::platform::Shell;
use crate::settings::form::{Form, Pill};
use copper_core::air_traffic::{self, Book, Opening, Rule};
use copper_shell_core::peek;
use std::cell::RefCell;

/// How a hand-over says who sent its links (a line of its own).
pub const FROM: &str = "\u{1}from:";

thread_local! {
    /// The rules, read on first use.
    static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) };
    /// Apps that sent links this run, newest first: the "From" picker's.
    static SENDERS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The Try a link line: the link and the app.
    static TRIAL: RefCell<(String, Option<String>)> = const { RefCell::new((String::new(), None)) };
}

fn path(shell: &Shell) -> std::path::PathBuf {
    shell.store().paths().data.join(air_traffic::FILE)
}

/// `f` with the rules; written back when it changed them.
fn with<R>(shell: &Shell, f: impl FnOnce(&mut Book) -> R) -> R {
    BOOK.with(|b| {
        let mut b = b.borrow_mut();
        let book = b.get_or_insert_with(|| Book::load(&path(shell)));
        let before = book.clone();
        let r = f(book);
        if *book != before
            && let Err(e) = book.save(&path(shell))
        {
            tracing::warn!(error = %e, "air-traffic.json");
        }
        r
    })
}

/// The links in a hand-over, and who sent them.
pub fn split(open: &[String]) -> (Vec<String>, Option<String>) {
    let mut from = None;
    let links = open
        .iter()
        .filter(|l| match l.strip_prefix(FROM) {
            Some(app) => {
                from = Some(app.to_string()).filter(|a| !a.is_empty());
                false
            }
            None => true,
        })
        .cloned()
        .collect();
    (links, from)
}

/// A link from another app, before the default routing: `true` when it
/// went to Little Copper and the caller has nothing left to do; for a tab,
/// the rule's space is put in front first and the caller opens it there.
pub fn route(shell: &Shell, url: &str, from: Option<&str>) -> bool {
    if let Some(app) = from {
        SENDERS.with(|s| {
            let mut s = s.borrow_mut();
            s.retain(|a| !a.eq_ignore_ascii_case(app));
            s.insert(0, app.to_lowercase());
            s.truncate(12);
        });
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    let (rule, to) = with(shell, |b| {
        b.decide(&parsed, from, |s| shell.browser().space(s).is_some())
    });
    if rule.is_some() || !to.is_default() {
        tracing::info!(
            "air traffic: {url} from {} → {}: {}",
            from.unwrap_or("an unknown app"),
            rule.map_or("everything else".into(), |i| format!("rule {}", i + 1)),
            to.open.as_str()
        );
    }
    if to.open == Opening::Little {
        crate::little::open(shell, Some(url), to.space.as_deref());
        return true;
    }
    // shortcut: one browser window on Windows, so a rule's New Window opens a tab; open a second window once Windows has them.
    if let Some(space) = to.space
        && shell.browser().current_space_id() != space
    {
        shell.switch_space(&space);
    }
    false
}

/// The program that started this one, as a rule names it (`slack.exe`),
/// stepping past a console to the app it runs in.
pub fn launcher() -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    // pid → (parent, exe)
    let mut all = std::collections::HashMap::new();
    // SAFETY: a process snapshot walked with a sized entry, then closed.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            all.insert(
                e.th32ProcessID,
                (e.th32ParentProcessID, crate::sys::from_wide(&e.szExeFile)),
            );
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    sender(&all, std::process::id())
}

/// [`launcher`]'s walk over a process table: `pid`'s parent, past consoles
/// and shells (at most 8 steps).
fn sender(all: &std::collections::HashMap<u32, (u32, String)>, pid: u32) -> Option<String> {
    const CONSOLES: [&str; 6] = [
        "cmd.exe",
        "powershell.exe",
        "pwsh.exe",
        "conhost.exe",
        "openconsole.exe",
        "wsl.exe",
    ];
    let mut at = all.get(&pid)?.0;
    for _ in 0..8 {
        let (parent, exe) = all.get(&at)?;
        let exe = exe.to_lowercase();
        if !CONSOLES.contains(&exe.as_str()) {
            return Some(exe);
        }
        at = *parent;
    }
    None
}

/// What a program's name is shown as (`slack.exe` → `Slack`).
fn shown(app: &str) -> String {
    let stem = app.strip_suffix(".exe").unwrap_or(app);
    let mut c = stem.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

// MARK: - Settings › General › Where links open

/// The section (Mac `AirTrafficSection`).
pub fn section(shell: &Shell, f: &mut Form) {
    let book = with(shell, |b| b.clone());
    let spaces: Vec<(String, String)> = shell
        .browser()
        .spaces()
        .map(|s| {
            let title = match &s.profile {
                Some(p) => format!("{} · {p}", s.name),
                None => s.name.clone(),
            };
            (s.id.clone(), title)
        })
        .collect();
    let mut space_options = vec![("".to_string(), "The space in front".to_string())];
    space_options.extend(spaces.iter().cloned());
    let senders = SENDERS.with(|s| s.borrow().clone());

    let sec = f.section("Where links open");
    sec.button(
        "Air Traffic Control",
        Some("Links from other apps go where the first rule that fits says — a space, and a tab or Little Copper (Ctrl+Alt+N)"),
        "atc-add",
        "Add Rule",
        false,
    )
    .anchor("general.atc")
    .keywords(&[
        "air traffic control",
        "atc",
        "link rules",
        "routing",
        "open links in",
        "little copper",
        "per app",
    ]);
    for (i, rule) in book.rules.iter().enumerate() {
        let id = &rule.id;
        let card = f.more();
        let mut pills = Vec::new();
        if i > 0 {
            pills.push(pill(&format!("atc-up:{id}"), "Move Up"));
        }
        pills.push(pill(&format!("atc-remove:{id}"), "Remove"));
        card.pills(&format!("Rule {}", i + 1), None, pills);
        let mut apps = vec![("".to_string(), "Any app".to_string())];
        let mut known: Vec<String> = senders.clone();
        if let Some(app) = &rule.app
            && !known.iter().any(|k| k.eq_ignore_ascii_case(app))
        {
            known.insert(0, app.clone());
        }
        apps.extend(known.into_iter().map(|a| {
            let name = if rule.app.as_deref() == Some(a.as_str()) {
                rule.app_name.clone().unwrap_or_else(|| shown(&a))
            } else {
                shown(&a)
            };
            (a, name)
        }));
        let apps: Vec<(&str, &str)> = apps.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        card.pick(
            "From",
            Some("Apps appear here once they have sent Copper a link"),
            &format!("atc-app:{id}"),
            &apps,
            rule.app.as_deref().unwrap_or(""),
        );
        card.field(
            "For",
            None,
            &format!("atc-site:{id}"),
            &rule.site,
            "any site, github.com, *.google.com/maps*",
        );
        target_lines(card, id, &rule.to, &space_options);
    }
    let sec = f.more();
    sec.note("Everything else", Some("Links no rule names"))
        .anchor("general.atc.else")
        .keywords(&["fallback", "default space", "other links"]);
    target_lines(sec, "else", &book.otherwise, &space_options);
    let (text, app) = TRIAL.with(|t| t.borrow().clone());
    let result = air_traffic::trial(&book, &text, app.as_deref(), |s| {
        spaces
            .iter()
            .find(|(id, _)| id == s)
            .map(|(_, t)| t.clone())
    });
    let sec = f.more();
    sec.field("Try a link", Some(&result), "atc-try", &text, "https://…")
        .on_submit("atc-try-go", Some(220.0))
        .anchor("general.atc.try")
        .keywords(&["test a link", "try a link", "check rule"]);
    let mut apps = vec![("".to_string(), "Any app".to_string())];
    apps.extend(senders.iter().map(|a| (a.clone(), shown(a))));
    let apps: Vec<(&str, &str)> = apps.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    sec.pick(
        "As if from",
        None,
        "atc-try-app",
        &apps,
        app.as_deref().unwrap_or(""),
    );
    let pins = shell.settings().bool_or(peek::PINS, false);
    sec.switch(
        "Peek at links from pins",
        Some("A link in a pinned tab that leads to another site opens in a card over the page (Shift-click does it anywhere)"),
        "peek-pins",
        pins,
    )
    .anchor("general.peek")
    .keywords(&["peek", "preview", "shift click", "glance", "pinned tabs", "pins"]);
}

fn pill(action: &str, label: &str) -> Pill {
    Pill {
        action: action.into(),
        label: label.into(),
        filled: false,
        enabled: true,
    }
}

/// A target's two pickers: the space, and how it opens.
fn target_lines(
    sec: &mut crate::settings::form::Section,
    key: &str,
    to: &air_traffic::Target,
    spaces: &[(String, String)],
) {
    let spaces: Vec<(&str, &str)> = spaces
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    sec.pick(
        "Space",
        None,
        &format!("atc-space:{key}"),
        &spaces,
        to.space.as_deref().unwrap_or(""),
    );
    // Windows has one window: New Window is offered only to show a rule
    // that already says so (from a Mac's file).
    let mut how: Vec<(&str, &str)> = vec![
        (Opening::Tab.as_str(), Opening::Tab.title()),
        (Opening::Little.as_str(), Opening::Little.title()),
    ];
    if to.open == Opening::Window {
        how.insert(1, (Opening::Window.as_str(), Opening::Window.title()));
    }
    sec.pick(
        "Opens as",
        None,
        &format!("atc-open:{key}"),
        &how,
        to.open.as_str(),
    );
}

/// A control of the section was used; `true` if it was one of its.
pub fn act(shell: &Shell, action: &str, value: &str) -> bool {
    let (verb, id) = action.split_once(':').unwrap_or((action, ""));
    let redraw = |shell: &Shell| crate::settings::changed(shell, "general");
    let rule = |b: &mut Book, f: &dyn Fn(&mut Rule)| {
        if let Some(r) = b.rules.iter_mut().find(|r| r.id == id) {
            f(r);
        }
    };
    match verb {
        "atc-add" => {
            with(shell, |b| b.rules.push(Rule::default()));
            redraw(shell);
        }
        "atc-up" => {
            with(shell, |b| {
                if let Some(i) = b.rules.iter().position(|r| r.id == id)
                    && i > 0
                {
                    b.rules.swap(i, i - 1);
                }
            });
            redraw(shell);
        }
        "atc-remove" => {
            with(shell, |b| b.rules.retain(|r| r.id != id));
            redraw(shell);
        }
        "atc-app" => {
            let app = Some(value.to_string()).filter(|v| !v.is_empty());
            with(shell, |b| {
                rule(b, &|r| {
                    r.app_name = app.as_deref().map(shown);
                    r.app = app.clone();
                })
            });
            redraw(shell);
        }
        // Each keystroke: kept, no redraw (the caret stays put).
        "atc-site" => with(shell, |b| rule(b, &|r| r.site = value.trim().to_string())),
        "atc-space" | "atc-open" => {
            let set = |to: &mut air_traffic::Target| {
                if verb == "atc-space" {
                    to.space = Some(value.to_string()).filter(|v| !v.is_empty());
                } else if let Some(o) = Opening::parse(value) {
                    to.open = o;
                }
            };
            with(shell, |b| {
                if id == "else" {
                    set(&mut b.otherwise);
                } else {
                    rule(b, &|r| set(&mut r.to));
                }
            });
            redraw(shell);
        }
        "atc-try" => TRIAL.with(|t| t.borrow_mut().0 = value.to_string()),
        "atc-try-go" => {
            TRIAL.with(|t| t.borrow_mut().0 = value.to_string());
            redraw(shell);
        }
        "atc-try-app" => {
            TRIAL.with(|t| t.borrow_mut().1 = Some(value.to_string()).filter(|v| !v.is_empty()));
            redraw(shell);
        }
        "peek-pins" => {
            let on = value == "on";
            shell.update_settings(|s| s.set(peek::PINS, on));
            redraw(shell);
        }
        _ => return false,
    }
    true
}

/// The palette's way to the rules (Mac `air-traffic`).
pub fn register(shell: &Shell) {
    shell.view().commands().add(crate::commands::Command::new(
        "air-traffic",
        "Air Traffic Control: where links open",
        crate::chrome::glyph::WINDOW,
        |s| crate::settings::open_at(s, "general", "general.atc"),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_over_says_who_sent_it() {
        let open = vec![
            "https://a.example/".to_string(),
            format!("{FROM}slack.exe"),
            "https://b.example/".to_string(),
        ];
        let (links, from) = split(&open);
        assert_eq!(links, ["https://a.example/", "https://b.example/"]);
        assert_eq!(from.as_deref(), Some("slack.exe"));
        let (links, from) = split(&["x".to_string()]);
        assert_eq!(links, ["x"]);
        assert_eq!(from, None);
    }

    #[test]
    fn the_sender_steps_past_consoles() {
        let all: std::collections::HashMap<u32, (u32, String)> = [
            (10, (9, "copper.exe".to_string())),
            (9, (8, "cmd.exe".to_string())),
            (8, (7, "WindowsTerminal.exe".to_string())),
            (20, (19, "copper.exe".to_string())),
            (19, (1, "Slack.exe".to_string())),
        ]
        .into_iter()
        .collect();
        assert_eq!(sender(&all, 10).as_deref(), Some("windowsterminal.exe"));
        assert_eq!(sender(&all, 20).as_deref(), Some("slack.exe"));
        assert_eq!(sender(&all, 99), None);
    }

    #[test]
    fn names_from_programs() {
        assert_eq!(shown("slack.exe"), "Slack");
        assert_eq!(shown("outlook"), "Outlook");
        assert_eq!(shown(""), "");
    }
}
