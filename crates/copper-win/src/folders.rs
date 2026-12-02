//! Folders and Recently Cleaned on Windows (Mac `Fork/GroupsUI.swift`,
//! `Fork/CleanedUI.swift`, `Fork/Cleaned.swift`, copper-browser/Copper#210).
//!
//! The shell keeps both ([`copper_shell_core::agents::groups`],
//! [`copper_shell_core::cleaned`]); this is their menus and commands:
//!
//! * a folder's menu (right-click its line): Rename…, Colour…, Collapse /
//!   Expand, Ungroup, Close Tabs in Group (not New Folder Inside…: an empty
//!   folder isn't drawn here yet, `folders::plan`, so it would vanish);
//! * the tab menu's New Group from Tab and Move to Folder…;
//! * Recently Cleaned's list, from its row at the foot of Today: Restore
//!   All, then each entry, newest first;
//! * Clean Up Tabs (Ctrl+Alt+K), New Group from This Tab (Alt+Shift+G, the
//!   Mac's ⌃⇧G), and in the palette Restore All Recently Cleaned and one
//!   row per entry.
//!
//! Live folders (Mac `Fork/LiveFoldersUI.swift`, copper-browser/Copper#226)
//! and shared folders (`Fork/SharedFoldersUI.swift`) are drawn by the
//! column; their menus, the token and invite questions and their palette
//! rows are here too:
//!
//! * a live folder's menu: Refresh, Mark All as Read, the three Show
//!   choices, Rename…, Collapse / Expand, GitHub Token…, Use GitHub CLI
//!   Token, Make a Token…, Remove Live Folder; a pull request's: Open, Open
//!   in Background, Copy Link, Mark as Read;
//! * on a top-level Saved folder, Share Folder… (in iCloud Drive for
//!   Windows when it is there, else a folder you pick that some service
//!   syncs: OneDrive, Dropbox); on a shared one Copy Invite Link, Copy
//!   Invite Words, Open Shared Folder, Sync Now, Stop Syncing Folder…, and
//!   while the brake holds links, Delete for Everyone and Put Back;
//! * New Tab's right-click menu and the palette: New Live Folder: GitHub
//!   Pull Requests, Add Shared Folder…, GitHub Token for Live Folders….
//!
//! The toolkit's menus have no submenus, so Colour… and Move to Folder…
//! open a second menu where the first was. The Mac's sheets are the
//! stage's one-line pill here (a token, an invite) and the window's
//! question bar (Stop Syncing).

use crate::chrome::Chrome;
use crate::chrome::column::Hit;
use crate::chrome::glyph;
use crate::chrome::letter::{self, Asking};
use crate::commands::Command;
use crate::platform::Shell;
use copper_core::browser::TabId;
use copper_shell_core::ShellView;
use copper_shell_core::agents::groups;
use copper_shell_core::cleaned::CleanedEntry;
use copper_shell_core::live_folders::{GitHubPulls, Show};
use copper_win_ui::{Menu, NodeId, Point};
use std::cell::RefCell;
use std::rc::Rc;

/// These menus' own block of ids.
pub const FOLDER_MENU: u32 = 0x666c_0001;
pub const COLOUR_MENU: u32 = 0x666c_0002;
pub const CLEANED_MENU: u32 = 0x666c_0003;
pub const MOVE_MENU: u32 = 0x666c_0004;
pub const LIVE_MENU: u32 = 0x666c_0005;
pub const ITEM_MENU: u32 = 0x666c_0006;
pub const NEW_TAB_MENU: u32 = 0x666c_0007;

/// The folder menu's items.
mod item {
    pub const RENAME: u32 = 1;
    pub const COLOUR: u32 = 2;
    pub const FOLD: u32 = 3;
    pub const UNGROUP: u32 = 4;
    pub const CLOSE_ALL: u32 = 5;
    /// Shared folders, on the folder menu.
    pub const SHARE: u32 = 20;
    pub const COPY_INVITE: u32 = 21;
    pub const COPY_WORDS: u32 = 22;
    pub const OPEN_DIR: u32 = 23;
    pub const SYNC_NOW: u32 = 24;
    pub const STOP: u32 = 25;
    pub const DELETE_ALL: u32 = 26;
    pub const PUT_BACK: u32 = 27;
    /// A live folder's menu; the Show choices are `SHOW + i`.
    pub const REFRESH: u32 = 1;
    pub const READ_ALL: u32 = 2;
    pub const SHOW: u32 = 10;
    pub const LIVE_RENAME: u32 = 3;
    pub const LIVE_FOLD: u32 = 4;
    pub const TOKEN: u32 = 5;
    pub const CLI: u32 = 6;
    pub const MAKE_TOKEN: u32 = 7;
    pub const FORGET: u32 = 8;
    pub const REMOVE: u32 = 9;
    /// A pull request's menu.
    pub const OPEN: u32 = 1;
    pub const OPEN_BEHIND: u32 = 2;
    pub const COPY_LINK: u32 = 3;
    pub const READ: u32 = 4;
    /// New Tab's menu.
    pub const NEW_LIVE: u32 = 1;
    pub const ADD_SHARED: u32 = 2;
    /// Recently Cleaned: Restore All; the entries are `ENTRY + i`.
    pub const RESTORE_ALL: u32 = 1;
    pub const ENTRY: u32 = 100;
    /// The colour menu: Grey; the eight hues are `HUE + i`.
    pub const GREY: u32 = 1;
    pub const HUE: u32 = 10;
}

/// What an open menu is about.
#[derive(Clone)]
enum About {
    Folder(String, Point),
    Cleaned(Vec<CleanedEntry>),
    Move(TabId, Vec<String>),
    Live(String),
    Item(String, String),
    NewTab,
}

thread_local! {
    static ABOUT: RefCell<Option<About>> = const { RefCell::new(None) };
}

/// The answers [`letter::ask`] hands back here (`Asking::Other`).
pub const TOKEN: &str = "github-token";
pub const INVITE: &str = "shared-invite";
/// A live folder's new name (the folder waits in `RENAMING`).
const LIVE_NAME: &str = "live-name";

thread_local! {
    static RENAMING: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// A click on one of the column's lines this owns.
pub fn column_hit(chrome: &Rc<Chrome>, shell: &Shell, hit: &Hit) -> bool {
    match hit {
        Hit::Cleaned => {
            let at = chrome
                .read(|ui, st| st.column.cleaned_menu_point(ui))
                .unwrap_or_default();
            show_cleaned(shell, at);
            true
        }
        Hit::Live(id) => {
            shell.toggle_live_folder(id);
            true
        }
        Hit::LiveItem(id, url) => {
            shell.open_live_item(id, url, false);
            true
        }
        Hit::LiveNote(id) => {
            let problem = shell
                .live_folders()
                .into_iter()
                .find(|f| f.id == *id)
                .and_then(|f| f.problem);
            let token_words = copper_shell_core::live_folders::Failure::Token.text();
            if problem.is_some() && (!shell.live_has_token() || problem == Some(token_words)) {
                ask_token(shell);
            } else if problem.is_some() {
                refresh(shell);
            }
            true
        }
        _ => false,
    }
}

/// Fill every live folder now.
fn refresh(shell: &Shell) {
    let s = shell.clone();
    copper_win_rt::spawn_local(async move { s.refresh_live_folders(true).await });
}

/// GitHub Token…: the pill, for a pasted token (`GitHubTokenSheet`).
fn ask_token(shell: &Shell) {
    let title = match shell.github_login() {
        Some(login) => format!("GitHub token (connected as {login})"),
        None => "GitHub token for live folders".to_string(),
    };
    letter::ask(shell, Asking::Other(TOKEN), &title, "", "Paste a token");
}

/// A right-click on a folder's line or Recently Cleaned. `false`: not ours.
pub fn context_menu(chrome: &Rc<Chrome>, shell: &Shell, target: Option<NodeId>, at: Point) -> bool {
    let Some(t) = target else { return false };
    match chrome.read(|ui, st| st.column.hit_up(ui, t)).flatten() {
        Some(Hit::Folder(id)) => {
            show_folder(shell, &id, at);
            true
        }
        Some(Hit::Cleaned) => {
            show_cleaned(shell, at);
            true
        }
        Some(Hit::Live(id) | Hit::LiveNote(id)) => {
            show_live(shell, &id, at);
            true
        }
        Some(Hit::LiveItem(id, url)) => {
            show_item(shell, &id, &url, at);
            true
        }
        Some(Hit::NewTab) => {
            let menu = Menu::new()
                .item(item::NEW_LIVE, "New Live Folder: GitHub Pull Requests")
                .item(item::ADD_SHARED, "Add Shared Folder\u{2026}");
            show(shell, NEW_TAB_MENU, menu, About::NewTab, at);
            true
        }
        _ => false,
    }
}

/// A live folder's menu (`LiveFolderMenu`).
fn show_live(shell: &Shell, id: &str, at: Point) {
    let Some(f) = shell.live_folders().into_iter().find(|f| f.id == id) else {
        return;
    };
    let mut menu = Menu::new().item(item::REFRESH, "Refresh");
    if f.unread_count() > 0 {
        menu = menu.item(item::READ_ALL, "Mark All as Read");
    }
    menu = menu.separator();
    for (i, show) in Show::ALL.iter().enumerate() {
        menu = menu
            .item(item::SHOW + i as u32, show.title())
            .checked(f.show == *show);
    }
    let token = if shell.live_has_token() {
        "GitHub Token\u{2026}"
    } else {
        "Add GitHub Token\u{2026}"
    };
    menu = menu
        .separator()
        .item(item::LIVE_RENAME, "Rename\u{2026}")
        .item(
            item::LIVE_FOLD,
            if f.collapsed { "Expand" } else { "Collapse" },
        )
        .separator()
        .item(item::TOKEN, token)
        .item(item::CLI, "Use GitHub CLI Token")
        .item(item::MAKE_TOKEN, "Make a Token\u{2026}");
    if shell.live_has_token() {
        menu = menu.item(item::FORGET, "Forget GitHub Token");
    }
    menu = menu.separator().item(item::REMOVE, "Remove Live Folder");
    show(shell, LIVE_MENU, menu, About::Live(f.id), at);
}

/// A pull request's menu (`LiveItemRow`).
fn show_item(shell: &Shell, id: &str, url: &str, at: Point) {
    let unread = shell
        .live_folders()
        .into_iter()
        .find(|f| f.id == id)
        .and_then(|f| f.items.iter().find(|i| i.url == url).map(|i| f.unread(i)))
        .unwrap_or(false);
    let mut menu = Menu::new()
        .item(item::OPEN, "Open")
        .item(item::OPEN_BEHIND, "Open in Background")
        .item(item::COPY_LINK, "Copy Link");
    if unread {
        menu = menu.item(item::READ, "Mark as Read");
    }
    show(
        shell,
        ITEM_MENU,
        menu,
        About::Item(id.into(), url.into()),
        at,
    );
}

/// The folder menu (`GroupHead.menu`).
fn show_folder(shell: &Shell, id: &str, at: Point) {
    let Some(g) = groups::all(shell)
        .into_iter()
        .find(|g| g.id.eq_ignore_ascii_case(id))
    else {
        return;
    };
    let mut menu = Menu::new()
        .item(item::RENAME, "Rename\u{2026}")
        .item(item::COLOUR, "Colour\u{2026}")
        .item(item::FOLD, if g.collapsed { "Expand" } else { "Collapse" })
        .separator();
    // `SharedFolderMenu`: a shared one's, or Share Folder… on a top-level
    // Saved folder.
    match shell.shared_folder_of(&g.id) {
        Some(b) => {
            menu = menu
                .item(0, &menu_words(&b.health.text()))
                .disabled()
                .item(item::COPY_INVITE, "Copy Invite Link")
                .item(item::COPY_WORDS, "Copy Invite Words")
                .item(item::OPEN_DIR, "Open Shared Folder")
                .item(item::SYNC_NOW, "Sync Now");
            if b.health.is_held() {
                menu = menu
                    .item(item::DELETE_ALL, "Delete for Everyone")
                    .item(item::PUT_BACK, "Put Back");
            }
            menu = menu.item(item::STOP, "Stop Syncing Folder\u{2026}");
        }
        None if shareable(shell, &g) => {
            menu = menu.item(item::SHARE, "Share Folder\u{2026}");
        }
        None => {}
    }
    menu = menu
        .separator()
        .item(item::UNGROUP, "Ungroup")
        .item(item::CLOSE_ALL, "Close Tabs in Group");
    show(shell, FOLDER_MENU, menu, About::Folder(g.id, at), at);
}

/// Recently Cleaned's list (`CleanedList`): Restore All, then each entry,
/// newest first.
fn show_cleaned(shell: &Shell, at: Point) {
    let list = shell.cleaned_here();
    if list.is_empty() {
        return;
    }
    let mut menu = Menu::new()
        .item(0, "Kept for a week, then gone")
        .disabled()
        .item(item::RESTORE_ALL, "Restore All")
        .separator();
    for (i, e) in list.iter().enumerate() {
        menu = menu.item(item::ENTRY + i as u32, &menu_words(&e.label()));
    }
    show(shell, CLEANED_MENU, menu, About::Cleaned(list), at);
}

/// Move to Folder…: every folder, the tab's own ticked.
pub fn show_move(shell: &Shell, tab: &TabId, at: Point) {
    let mine = shell.browser().tab(tab).and_then(|t| t.group.clone());
    let all = groups::all(shell);
    if all.is_empty() {
        return;
    }
    let mut menu = Menu::new();
    for (i, g) in all.iter().enumerate() {
        let here = mine
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case(&g.id));
        menu = menu.item(i as u32, &menu_words(&g.name)).checked(here);
    }
    let ids = all.into_iter().map(|g| g.id).collect();
    show(shell, MOVE_MENU, menu, About::Move(tab.clone(), ids), at);
}

/// Only top-level Saved folders can be shared (Mac `SharedFolderMenu`).
fn shareable(shell: &Shell, g: &copper_core::groups::TabGroup) -> bool {
    !g.name.contains(copper_shell_core::folders::MARK)
        && shell.browser().all_tabs().any(|t| {
            t.saved
                && t.group
                    .as_deref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(&g.id))
        })
}

fn show(shell: &Shell, tag: u32, menu: Menu, about: About, at: Point) {
    ABOUT.with(|a| *a.borrow_mut() = Some(about));
    shell
        .view()
        .chrome()
        .edit(move |ui, _| ui.show_menu(tag, &menu, at));
}

/// A label as a menu item: one line, and `&` shown rather than taken as
/// the access key.
fn menu_words(text: &str) -> String {
    let line: String = text.lines().next().unwrap_or("").chars().take(60).collect();
    line.replace('&', "&&")
}

/// A menu item chosen. `false`: not one of ours.
pub fn menu_chosen(shell: &Shell, menu: u32, chosen: u32) -> bool {
    if !matches!(
        menu,
        FOLDER_MENU | COLOUR_MENU | CLEANED_MENU | MOVE_MENU | LIVE_MENU | ITEM_MENU | NEW_TAB_MENU
    ) {
        return false;
    }
    let Some(about) = ABOUT.with(|a| a.borrow().clone()) else {
        return true;
    };
    match (menu, about) {
        (FOLDER_MENU, About::Folder(id, at)) => folder_chosen(shell, &id, at, chosen),
        (COLOUR_MENU, About::Folder(id, _)) => {
            let hue = match chosen {
                item::GREY => None,
                n => Some(f64::from(n - item::HUE) / 8.0),
            };
            groups::tint(shell, &id, hue);
        }
        (CLEANED_MENU, About::Cleaned(list)) => {
            if chosen == item::RESTORE_ALL {
                shell.restore_cleaned(&list, false);
            } else if let Some(e) = chosen
                .checked_sub(item::ENTRY)
                .and_then(|i| list.get(i as usize))
            {
                shell.restore_cleaned(std::slice::from_ref(e), true);
            }
        }
        (MOVE_MENU, About::Move(tab, ids)) => {
            if let Some(g) = ids.get(chosen as usize) {
                groups::assign_to(shell, &tab, g);
            }
        }
        (LIVE_MENU, About::Live(id)) => live_chosen(shell, &id, chosen),
        (ITEM_MENU, About::Item(id, url)) => match chosen {
            item::OPEN => shell.open_live_item(&id, &url, false),
            item::OPEN_BEHIND => shell.open_live_item(&id, &url, true),
            item::COPY_LINK => {
                shell.view().copy_text(&url);
                shell.toast("Link copied");
            }
            item::READ => shell.mark_live_read(&id, &url),
            _ => {}
        },
        (NEW_TAB_MENU, About::NewTab) => match chosen {
            item::NEW_LIVE => new_live(shell),
            item::ADD_SHARED => ask_invite(shell),
            _ => {}
        },
        _ => {}
    }
    true
}

fn folder_chosen(shell: &Shell, id: &str, at: Point, chosen: u32) {
    let Some(g) = groups::all(shell)
        .into_iter()
        .find(|g| g.id.eq_ignore_ascii_case(id))
    else {
        return;
    };
    match chosen {
        item::RENAME => {
            let leaf = g
                .name
                .rsplit(copper_shell_core::folders::MARK)
                .next()
                .unwrap_or(&g.name);
            let title = format!("Rename {leaf}");
            letter::ask(shell, Asking::Rename(g.id.clone()), &title, &g.name, "Name");
        }
        item::COLOUR => {
            let mut m = Menu::new()
                .item(item::GREY, "Grey")
                .checked(g.hue.is_none());
            for i in 0..8u32 {
                let hue = f64::from(i) / 8.0;
                let on = g.hue.is_some_and(|h| (h - hue).abs() < 0.01);
                m = m
                    .item(item::HUE + i, &format!("{:.0}\u{b0}", hue * 360.0))
                    .checked(on);
            }
            show(shell, COLOUR_MENU, m, About::Folder(g.id, at), at);
        }
        item::FOLD => groups::toggle(shell, &g.id),
        item::SHARE => share(shell, &g.id),
        item::COPY_INVITE | item::COPY_WORDS => match shell.invite_of(&g.id) {
            Some(invite) => {
                let words = if chosen == item::COPY_INVITE {
                    invite.link()
                } else {
                    invite.words().join(" ")
                };
                shell.view().copy_text(&words);
                shell.toast("Invite copied");
            }
            None => shell.toast("The invite is read at the next sync. Try again in a moment."),
        },
        item::OPEN_DIR => {
            if let Some(b) = shell.shared_folder_of(&g.id) {
                crate::sys::files::open(&b.path.to_string_lossy());
            }
        }
        item::SYNC_NOW => {
            let s = shell.clone();
            copper_win_rt::spawn_local(async move { s.sync_shared_now().await });
        }
        item::DELETE_ALL | item::PUT_BACK => {
            if let Some(b) = shell.shared_folder_of(&g.id) {
                if chosen == item::DELETE_ALL {
                    shell.delete_for_everyone(&b.id);
                } else {
                    shell.put_back(&b.id);
                }
            }
        }
        item::STOP => {
            if let Some(b) = shell.shared_folder_of(&g.id) {
                stop(shell, &g.name, b.id);
            }
        }
        item::UNGROUP => groups::dissolve(shell, &g.id),
        item::CLOSE_ALL => groups::close_all(shell, &g.id),
        _ => {}
    }
}

/// Stop Syncing Folder… (`SharedFolderSheet.confirmStop`), asked first.
fn stop(shell: &Shell, name: &str, id: String) {
    let leaf = name
        .rsplit(copper_shell_core::folders::MARK)
        .next()
        .unwrap_or(name);
    let question = copper_shell_core::Question {
        title: format!("Stop syncing \u{201c}{leaf}\u{201d}?"),
        detail: Some(
            "The folder and its tabs stay here, and the shared folder stays with everyone else. Copper forgets its key on this computer.".into(),
        ),
        deny: "Cancel".into(),
        allow: "Stop Syncing".into(),
    };
    let weak = shell.downgrade();
    shell.view().ask(
        shell,
        question,
        Box::new(move |yes| {
            if let (true, Some(s)) = (yes, weak.upgrade()) {
                s.stop_sharing(&id);
                s.view().sync(&s);
            }
        }),
    );
}

fn live_chosen(shell: &Shell, id: &str, chosen: u32) {
    match chosen {
        item::REFRESH => refresh(shell),
        item::READ_ALL => shell.mark_all_live_read(id),
        item::LIVE_RENAME => {
            let name = shell
                .live_folders()
                .into_iter()
                .find(|f| f.id == id)
                .map(|f| f.name)
                .unwrap_or_default();
            RENAMING.with(|r| *r.borrow_mut() = Some(id.to_string()));
            let title = format!("Rename {name}");
            letter::ask(shell, Asking::Other(LIVE_NAME), &title, &name, "Name");
        }
        item::LIVE_FOLD => shell.toggle_live_folder(id),
        item::TOKEN => ask_token(shell),
        item::CLI => {
            let s = shell.clone();
            copper_win_rt::spawn_local(async move {
                match s.github_cli_token().await {
                    Some(token) => connect(&s, token).await,
                    None => s.toast("GitHub CLI isn't signed in here (gh auth login)"),
                }
            });
        }
        item::MAKE_TOKEN => {
            shell.open(
                GitHubPulls::TOKEN_PAGE,
                copper_shell_core::OpenTab {
                    foreground: true,
                    ..Default::default()
                },
            );
        }
        item::FORGET => shell.disconnect_github(),
        item::REMOVE => shell.remove_live_folder(id),
        n => {
            let show = n
                .checked_sub(item::SHOW)
                .and_then(|i| Show::ALL.get(i as usize));
            if let Some(show) = show {
                shell.set_live_show(id, *show);
                refresh(shell);
            }
        }
    }
}

/// Check a token with GitHub and keep it; say how it went.
async fn connect(shell: &Shell, token: String) {
    match shell.connect_github(&token).await {
        Ok(login) => shell.toast(&format!("Connected to GitHub as {login}")),
        Err(e) => shell.toast(&e.text()),
    }
}

/// New Live Folder: GitHub Pull Requests (`LiveFolders.addFromMenu`): a
/// folder in this space, filled at once, the token asked for if none is kept.
fn new_live(shell: &Shell) {
    let space = shell.browser().current_space_id().to_string();
    shell.add_live_folder(&space, Show::Both);
    // The kept token is only read by a refresh: ask after it, not before.
    let s = shell.clone();
    copper_win_rt::spawn_local(async move {
        s.refresh_live_folders(true).await;
        if !s.live_has_token() {
            ask_token(&s);
        }
    });
}

/// Add Shared Folder…: the pill, for the invite link or the 24 words.
fn ask_invite(shell: &Shell) {
    letter::ask(
        shell,
        Asking::Other(INVITE),
        "Add a shared folder",
        "",
        "Paste the invite link or the 24 words",
    );
}

/// Where shares are made and looked for: iCloud Drive for Windows, else a
/// folder that syncs, picked each time.
async fn root(shell: &Shell, title: &str) -> Option<std::path::PathBuf> {
    if let Some(root) = shell.shared_root() {
        return Some(root);
    }
    pick(shell, title).await
}

async fn pick(shell: &Shell, title: &str) -> Option<std::path::PathBuf> {
    let owner = crate::settings::dialog::owner(shell)?;
    crate::settings::dialog::ask(
        owner,
        crate::settings::dialog::Ask::Folder {
            title: title.into(),
            start: None,
        },
    )
    .await
}

/// Share Folder…: the folder's links sealed into a new directory, and its
/// invite link on the clipboard to send.
fn share(shell: &Shell, group: &str) {
    let (s, group) = (shell.clone(), group.to_string());
    copper_win_rt::spawn_local(async move {
        let title = "Share in a folder that syncs (OneDrive, Dropbox, iCloud Drive)";
        let Some(root) = root(&s, title).await else {
            return;
        };
        match s.share_folder(&group, &root).await {
            Ok(invite) => {
                s.view().copy_text(&invite.link());
                s.toast(
                    "Shared. Invite link copied \u{2014} share its folder in Copper Shared too",
                );
            }
            Err(e) => s.toast(&e.to_string()),
        }
        s.view().sync(&s);
    });
}

/// Join from an invite: looked for under the root, else in a folder you
/// pick (the share itself, or a folder holding it).
fn join(shell: &Shell, text: &str) {
    let (s, text) = (shell.clone(), text.to_string());
    copper_win_rt::spawn_local(async move {
        let Some(root) = root(&s, "Choose the shared folder").await else {
            return;
        };
        let mut joined = s.join_shared_folder(&text, &root).await;
        if let Err(copper_shell_core::shared_folders::Failure::NotFound(_)) = &joined
            && let Some(chosen) = pick(&s, "Choose the shared folder").await
        {
            joined = s.join_shared_folder(&text, &chosen).await;
        }
        match joined {
            Ok(_) => s.toast("Shared folder added"),
            Err(e) => s.toast(&e.to_string()),
        }
        s.view().sync(&s);
    });
}

/// The answer to one of this module's questions in the stage's pill.
pub fn answered(shell: &Shell, what: &str, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    match what {
        TOKEN => {
            let (s, token) = (shell.clone(), text.to_string());
            copper_win_rt::spawn_local(async move { connect(&s, token).await });
        }
        INVITE => join(shell, text),
        LIVE_NAME => {
            if let Some(id) = RENAMING.with(|r| r.borrow_mut().take()) {
                shell.rename_live_folder(&id, text);
            }
        }
        _ => {}
    }
}

/// Clean Up Tabs, New Group from This Tab, the live and shared folders'
/// (Mac `CommandBar`, `GroupCommands`, `LiveFolders.commands`).
pub fn commands() -> [Command; 5] {
    [
        Command::new(
            "live-folder",
            "New Live Folder: GitHub Pull Requests",
            glyph::CODE,
            new_live,
        ),
        Command::new(
            "shared-folder-add",
            "Add Shared Folder\u{2026}",
            glyph::PEOPLE,
            ask_invite,
        ),
        Command::new(
            "live-github-token",
            "GitHub Token for Live Folders\u{2026}",
            glyph::KEY,
            ask_token,
        ),
        Command::new("clean-up", "Clean Up Tabs", glyph::ARCHIVE, |s| {
            s.clean_up();
        }),
        Command::new("new-group", "New Group from This Tab", glyph::FOLDER, |s| {
            if let Some(id) = s.active_id() {
                groups::new_from_tab(s, &id);
            }
        })
        .when(|s| {
            s.browser()
                .active()
                .is_some_and(|t| !t.is_pinned() && !copper_shell_core::clear::is_blank(&t.url))
        }),
    ]
}

/// The palette's rows that come and go: Restore All Recently Cleaned (N)
/// and one per entry (`Cleaned.commands`), as (id, name, glyph).
pub fn palette_rows(shell: &Shell) -> Vec<(String, String, char)> {
    let list = shell.cleaned_here();
    if list.is_empty() {
        return Vec::new();
    }
    let mut out = vec![(
        "cleaned-all".to_string(),
        format!("Restore All Recently Cleaned ({})", list.len()),
        glyph::RETURN,
    )];
    out.extend(list.iter().map(|e| {
        (
            format!("cleaned-{}", e.id),
            format!("Recently Cleaned \u{b7} {}", e.label()),
            glyph::ARCHIVE,
        )
    }));
    out
}

/// Run one of [`palette_rows`]; `false` if `id` is none of them.
pub fn run_row(shell: &Shell, id: &str) -> bool {
    if id == "cleaned-all" {
        shell.restore_cleaned(&shell.cleaned_here(), false);
        return true;
    }
    let Some(key) = id.strip_prefix("cleaned-") else {
        return false;
    };
    let list = shell.cleaned_here();
    if let Some(e) = list.iter().find(|e| e.id == key) {
        shell.restore_cleaned(std::slice::from_ref(e), true);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_words_are_one_line_and_keep_ampersands() {
        assert_eq!(menu_words("Github & Linear\nmore"), "Github && Linear");
        assert_eq!(menu_words(&"x".repeat(80)).len(), 60);
    }
}
