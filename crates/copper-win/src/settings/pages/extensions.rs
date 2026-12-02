//! Extensions: Chrome extensions (`ExtensionsManager.swift`,
//! `Extensions.swift`), and under them Copper's own addons
//! ([`super::addons`], a page of its own until Copper#115).
//!
//! The list and installs are shared (`copper_shell_core::extensions`); the
//! WebView2 engine runs them in every profile but InPrivate ones
//! (`WebView2Engine::set_browser_extensions`). WebView2 has no toolbar for
//! extensions, so a popup or an options page opens in a tab of its own.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use copper_engine_webview2::BrowserExtension;
use copper_shell_core::extensions::{self as ext, Installed, Staged, crx};
use copper_shell_core::{OpenTab, Question, ShellView};

use super::redraw;
use crate::chrome::glyph;
use crate::platform::Shell;
use crate::settings::Page;
use crate::settings::dialog::{self, Ask};
use crate::settings::form::{Form, Pill};

const ID: &str = "extensions";
const STORE: &str = "https://chromewebstore.google.com/";

thread_local! {
    /// What is typed in the link field.
    static LINK: RefCell<String> = const { RefCell::new(String::new()) };
    /// The store id being fetched, if one is.
    static BUSY: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Extensions: Chrome extensions.
pub(super) struct Extensions;

fn data(shell: &Shell) -> PathBuf {
    shell.store().paths().data.clone()
}

/// The Chrome id `item` runs under (its folder's manifest `key`).
fn chrome_id(data: &Path, item: &Installed) -> String {
    ext::chrome_id(&ext::folder_for(data, &item.id)).unwrap_or_else(|| item.id.clone())
}

/// Tell the engine what should run.
fn push(shell: &Shell, list: &[Installed]) {
    let data = data(shell);
    let wanted = list
        .iter()
        .map(|i| BrowserExtension {
            id: chrome_id(&data, i),
            dir: ext::folder_for(&data, &i.id),
            enabled: i.enabled,
        })
        .collect();
    shell.engine().set_browser_extensions(wanted);
}

/// At start: the engine runs what was installed last time.
pub(super) fn start(shell: &Shell) {
    push(shell, &ext::load(&data(shell)));
}

fn add_from_link(shell: &Shell, text: &str) {
    let Some(id) = crx::id_in(text) else {
        return shell.toast(&crx::Refused::NotAnId.to_string());
    };
    if ext::load(&data(shell)).iter().any(|i| i.id == id) {
        return shell.toast("Already installed");
    }
    if BUSY.with(|b| b.borrow().is_some()) {
        return;
    }
    BUSY.with(|b| *b.borrow_mut() = Some(id.clone()));
    redraw(shell, ID);
    let weak = shell.downgrade();
    let dir = data(shell);
    copper_win_rt::spawn_local(async move {
        let got =
            copper_shell_core::main_loop::spawn_blocking(move || ext::stage_from_store(&dir, &id))
                .await;
        BUSY.with(|b| b.borrow_mut().take());
        let Some(shell) = weak.upgrade() else { return };
        redraw(&shell, ID);
        match got {
            Some(Ok(staged)) => {
                LINK.with(|l| l.borrow_mut().clear());
                confirm(&shell, staged);
            }
            Some(Err(e)) => shell.toast(&e),
            None => shell.toast(&crx::Refused::Unpack.to_string()),
        }
    });
}

fn load_unpacked(shell: &Shell) {
    let Some(owner) = dialog::owner(shell) else {
        return;
    };
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        let picked = dialog::ask(
            owner,
            Ask::Folder {
                title: "Choose the folder that holds the extension's manifest.json".into(),
                start: None,
            },
        )
        .await;
        let (Some(src), Some(shell)) = (picked, weak.upgrade()) else {
            return;
        };
        match ext::stage_folder(&data(&shell), &src) {
            Ok(staged) => confirm(&shell, staged),
            Err(e) => shell.toast(&e),
        }
    });
}

/// Ask before it goes in (`ask(install:wants:)`); on no, nothing stays.
fn confirm(shell: &Shell, staged: Staged) {
    let name = if staged.facts.name.is_empty() {
        staged.id.clone()
    } else {
        staged.facts.name.clone()
    };
    let weak = shell.downgrade();
    shell.view().ask(
        shell,
        Question {
            title: format!("Add “{name}” to Copper?"),
            detail: Some(ext::wants_detail(&ext::describe(&staged.facts))),
            deny: "Cancel".into(),
            allow: "Add Extension".into(),
        },
        Box::new(move |yes| {
            let Some(shell) = weak.upgrade() else {
                return ext::discard(&staged);
            };
            if !yes {
                return ext::discard(&staged);
            }
            let data = data(&shell);
            let mut list = ext::load(&data);
            match ext::admit(&data, &staged, &mut list) {
                Ok(()) => {
                    push(&shell, &list);
                    shell.toast(&format!("{name} is installed"));
                }
                Err(e) => {
                    tracing::warn!("extension {}: {e}", staged.id);
                    ext::discard(&staged);
                    shell.toast(&crx::Refused::Unpack.to_string());
                }
            }
            redraw(&shell, ID);
        }),
    );
}

fn ask_remove(shell: &Shell, id: &str) {
    let list = ext::load(&data(shell));
    let Some(item) = list.iter().find(|i| i.id == id) else {
        return;
    };
    let id = id.to_string();
    let weak = shell.downgrade();
    shell.view().ask(
        shell,
        Question {
            title: format!("Remove “{}”?", item.name),
            detail: Some("Its settings and data go with it.".into()),
            deny: "Cancel".into(),
            allow: "Remove".into(),
        },
        Box::new(move |yes| {
            let (true, Some(shell)) = (yes, weak.upgrade()) else {
                return;
            };
            let data = data(&shell);
            let mut list = ext::load(&data);
            if let Err(e) = ext::remove(&data, &id, &mut list) {
                tracing::warn!("extension {id}: {e}");
            }
            push(&shell, &list);
            redraw(&shell, ID);
        }),
    );
}

/// Open one of `id`'s own pages (`popup` or `options`) in a new tab.
fn open_page(shell: &Shell, id: &str, popup: bool) {
    let data = data(shell);
    let Some(item) = ext::load(&data).into_iter().find(|i| i.id == id) else {
        return;
    };
    let Ok(f) = ext::facts(&ext::folder_for(&data, id)) else {
        return;
    };
    let Some(path) = (if popup { f.popup } else { f.options }) else {
        return;
    };
    let url = ext::page_url(&chrome_id(&data, &item), &path);
    shell.open(
        &url,
        OpenTab {
            title: item.name,
            foreground: true,
            ..OpenTab::default()
        },
    );
    shell.view().panels().hide(shell);
}

/// "3 installed · 2 on".
fn summary(list: &[Installed]) -> String {
    if list.is_empty() {
        return "None installed yet".into();
    }
    let on = list.iter().filter(|i| i.enabled).count();
    format!("{} installed · {on} on", list.len())
}

impl Page for Extensions {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> &'static str {
        "Extensions"
    }
    fn blurb(&self) -> &'static str {
        "Chrome extensions, and the addons your Copper Cloud assigns."
    }
    fn glyph(&self) -> char {
        glyph::ADDONS
    }

    fn draw(&self, shell: &Shell) -> Form {
        let mut f = Form::default();
        let data = data(shell);
        let list = ext::load(&data);
        let sec = f.section("Chrome extensions");
        sec.note(&summary(&list), None)
            .anchor("extensions.list")
            .keywords(&["chrome", "web store", "add-on", "plugin"]);
        if list.is_empty() {
            sec.note(
                "Add your first extension",
                Some("Find one in the Chrome Web Store and paste its link below, or load a folder with a manifest.json."),
            );
        }
        for item in &list {
            let facts = ext::facts(&ext::folder_for(&data, &item.id)).unwrap_or_default();
            let mut tags = Vec::new();
            if !item.from_store {
                tags.push("Unpacked".to_string());
            }
            if item.enabled
                && let Some(e) = shell
                    .engine()
                    .browser_extension_error(&chrome_id(&data, item))
            {
                tags.push(format!("It is on, but WebView2 couldn't start it: {e}"));
            }
            let about = if !facts.description.is_empty() {
                facts.description.clone()
            } else if item.from_store {
                "From the Chrome Web Store".into()
            } else {
                "Loaded from a folder".into()
            };
            let sec = f.section(&item.name);
            sec.switch(
                &format!("Version {}", item.version),
                (!tags.is_empty()).then(|| tags.join(" · ")).as_deref(),
                &format!("ext.on:{}", item.id),
                item.enabled,
            );
            let mut pills = Vec::new();
            if item.enabled && facts.popup.is_some() {
                pills.push(pill(&format!("ext.popup:{}", item.id), "Open Popup", false));
            }
            if item.enabled && facts.options.is_some() {
                pills.push(pill(&format!("ext.options:{}", item.id), "Options", false));
            }
            pills.push(pill(&format!("ext.remove:{}", item.id), "Remove…", false));
            sec.pills(&about, None, pills);
        }

        let busy = BUSY.with(|b| b.borrow().clone());
        let link = LINK.with(|l| l.borrow().clone());
        let sec = f.section("Add an extension");
        sec.field(
            "Chrome Web Store link or id",
            Some(if busy.is_some() {
                "Adding…"
            } else {
                "Paste a Chrome Web Store link or an id"
            }),
            "ext.link",
            &link,
            "https://chromewebstore.google.com/detail/…",
        )
        .on_submit("ext.add", Some(300.0));
        sec.pills(
            "Or",
            None,
            vec![
                pill("ext.store", "Chrome Web Store", false),
                pill("ext.folder", "Load Unpacked…", false),
                Pill {
                    enabled: busy.is_none() && crx::id_in(&link).is_some(),
                    ..pill("ext.add", "Add", true)
                },
            ],
        )
        .footnote("WebView2 runs Chrome extensions without a toolbar: a popup or options page opens in a tab. Native messaging (apps on this computer) isn't available.");
        if let Some(s) = f.sections.last_mut() {
            s.card_anchor("extensions.adder");
        }

        super::addons::section(&mut f);
        f
    }

    fn act(&self, shell: &Shell, action: &str, value: &str) {
        match action {
            "ext.link" => LINK.with(|l| *l.borrow_mut() = value.to_string()),
            "ext.add" => {
                let text = if value.is_empty() {
                    LINK.with(|l| l.borrow().clone())
                } else {
                    LINK.with(|l| *l.borrow_mut() = value.to_string());
                    value.to_string()
                };
                add_from_link(shell, &text);
            }
            "ext.store" => {
                shell.open(
                    STORE,
                    OpenTab {
                        title: "Chrome Web Store".into(),
                        foreground: true,
                        ..OpenTab::default()
                    },
                );
                shell.view().panels().hide(shell);
            }
            "ext.folder" => load_unpacked(shell),
            a => {
                if let Some(id) = a.strip_prefix("ext.on:") {
                    let data = data(shell);
                    let mut list = ext::load(&data);
                    if let Err(e) = ext::set_enabled(&data, id, super::on(value), &mut list) {
                        tracing::warn!("extension {id}: {e}");
                    }
                    push(shell, &list);
                    redraw(shell, ID);
                } else if let Some(id) = a.strip_prefix("ext.remove:") {
                    ask_remove(shell, id);
                } else if let Some(id) = a.strip_prefix("ext.popup:") {
                    open_page(shell, id, true);
                } else if let Some(id) = a.strip_prefix("ext.options:") {
                    open_page(shell, id, false);
                } else {
                    super::addons::act(shell, action, value);
                }
            }
        }
    }
}

fn pill(action: &str, label: &str, filled: bool) -> Pill {
    Pill {
        action: action.into(),
        label: label.into(),
        filled,
        enabled: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, enabled: bool) -> Installed {
        Installed {
            id: id.into(),
            name: id.into(),
            version: "1".into(),
            enabled,
            from_store: true,
            permissions: vec![],
            pinned: None,
            source: None,
            profiles: None,
        }
    }

    #[test]
    fn the_summary_counts() {
        assert_eq!(summary(&[]), "None installed yet");
        assert_eq!(
            summary(&[item("a", true), item("b", false)]),
            "2 installed · 1 on"
        );
    }
}
