//! Keyboard shortcuts: which chord runs which command.
//!
//! One table serves both ways a key arrives: from the chrome
//! (`Event::Key`, when a field, a row or nothing has focus) and from a page
//! (WebView2's `AcceleratorKeyPressed`, when the page has focus). A key the
//! table names is Copper's wherever focus is; any other key belongs to
//! whoever has focus.
//!
//! The bindings mirror copper-app's `actions.rs` (Ctrl where the Mac has
//! ⌘), with Windows' own spellings added where Windows has them (F3 to find
//! again, Ctrl+F4 to close, the keyboard's Back and Forward keys).
//!
//! The commands the Mac names ([`MAC_IDS`]) can be given other keys in
//! Settings › Shortcuts (Mac `Fork/Shortcuts.swift`): their first chord is
//! the table's ([`copper_shell_core::shortcuts`]), kept under `shortcuts`
//! in the settings; their other spellings (F5, Ctrl+F4…) stay unless the
//! command was given no key at all. The rest — Ctrl+1…9, Alt+1…9,
//! Ctrl+Tab, Esc, F11 — are fixed, and no command may take them.

use copper_shell_core::shortcuts::{Combo, Keymap, Table};
use copper_win_ui::input::{Key, Mods};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A key with the modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub mods: Mods,
}

impl Chord {
    pub const fn new(key: Key, mods: Mods) -> Chord {
        Chord { key, mods }
    }
}

const fn c(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: true,
            shift: false,
            alt: false,
        },
    )
}
const fn cs(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: true,
            shift: true,
            alt: false,
        },
    )
}
const fn ca(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: true,
            shift: false,
            alt: true,
        },
    )
}
const fn as_(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: false,
            shift: true,
            alt: true,
        },
    )
}
const fn csa(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: true,
            shift: true,
            alt: true,
        },
    )
}
const fn a(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: false,
            shift: false,
            alt: true,
        },
    )
}
const fn s(key: Key) -> Chord {
    Chord::new(
        key,
        Mods {
            ctrl: false,
            shift: true,
            alt: false,
        },
    )
}
const fn k(key: Key) -> Chord {
    Chord::new(key, Mods::NONE)
}
const fn l(ch: char) -> Key {
    Key::Letter(ch)
}

// Virtual-key codes the toolkit has no name for.
const VK_OEM_PLUS: u32 = 0xBB;
const VK_OEM_COMMA: u32 = 0xBC;
const VK_OEM_MINUS: u32 = 0xBD;
const VK_OEM_4: u32 = 0xDB; // [
const VK_OEM_6: u32 = 0xDD; // ]
const VK_ADD: u32 = 0x6B;
const VK_SUBTRACT: u32 = 0x6D;
const VK_NUMPAD0: u32 = 0x60;
const VK_BROWSER_BACK: u32 = 0xA6;
const VK_BROWSER_FORWARD: u32 = 0xA7;
const VK_BROWSER_REFRESH: u32 = 0xA8;
const VK_BROWSER_SEARCH: u32 = 0xAA;

/// Every binding: command id → its chords, the first one the one shown.
pub const BINDINGS: &[(&str, &[Chord])] = &[
    // Tabs.
    ("new-tab", &[c(l('T'))]),
    ("new-private-tab", &[cs(l('N'))]),
    ("new-canvas", &[cs(l('E'))]),
    // Little Copper (Mac ⌥⌘N).
    ("little", &[ca(l('N'))]),
    // Before Bookmarks: the first binding of a chord wins (Mac ⌘⇧O).
    ("personal-canvas", &[cs(l('O'))]),
    ("close-tab", &[c(l('W')), c(Key::F(4))]),
    ("reopen-tab", &[cs(l('T'))]),
    // Ctrl+Tab follows Settings › Tabs (the row, or most recent);
    // Ctrl+PgUp/PgDn always walk the row.
    ("switch-tab", &[c(Key::Tab)]),
    ("switch-tab-back", &[cs(Key::Tab)]),
    ("next-tab", &[c(Key::PageDown)]),
    ("previous-tab", &[c(Key::PageUp)]),
    ("select-tab-1", &[c(Key::Digit(1))]),
    ("select-tab-2", &[c(Key::Digit(2))]),
    ("select-tab-3", &[c(Key::Digit(3))]),
    ("select-tab-4", &[c(Key::Digit(4))]),
    ("select-tab-5", &[c(Key::Digit(5))]),
    ("select-tab-6", &[c(Key::Digit(6))]),
    ("select-tab-7", &[c(Key::Digit(7))]),
    ("select-tab-8", &[c(Key::Digit(8))]),
    ("select-tab-9", &[c(Key::Digit(9))]),
    // The Mac's ⇧⌘D: Pin or Unpin has no key since split view took it.
    ("split", &[cs(l('D'))]),
    // The Mac's ⇧⌘C and ⌥⇧⌘C (the page's own Ctrl+Shift+C inspect is
    // Ctrl+Shift+I's inspector here).
    ("copy-address", &[cs(l('C'))]),
    ("copy-markdown", &[csa(l('C'))]),
    ("clear-tabs", &[cs(l('K'))]),
    // Mac ⌥⌘K (Ardia's Clean Up).
    ("clean-up", &[ca(l('K'))]),
    // Mac ⌃⇧G: Alt here, as the spaces' ⌃ keys (Ctrl+Shift+G finds back).
    ("new-group", &[as_(l('G'))]),
    // The field and the palette.
    ("focus-field", &[c(l('L')), a(l('D')), k(Key::F(6))]),
    ("palette", &[c(l('K'))]),
    ("escape", &[k(Key::Escape)]),
    // The page.
    (
        "reload",
        &[c(l('R')), k(Key::F(5)), k(Key::Other(VK_BROWSER_REFRESH))],
    ),
    ("hard-reload", &[cs(l('R')), s(Key::F(5)), c(Key::F(5))]),
    ("pause-media", &[cs(l('M'))]),
    ("float-video", &[cs(l('P'))]),
    (
        "back",
        &[
            a(Key::Left),
            c(Key::Other(VK_OEM_4)),
            k(Key::Other(VK_BROWSER_BACK)),
        ],
    ),
    (
        "forward",
        &[
            a(Key::Right),
            c(Key::Other(VK_OEM_6)),
            k(Key::Other(VK_BROWSER_FORWARD)),
        ],
    ),
    ("find", &[c(l('F'))]),
    ("find-next", &[c(l('G')), k(Key::F(3))]),
    ("find-previous", &[cs(l('G')), s(Key::F(3))]),
    (
        "zoom-in",
        &[
            c(Key::Other(VK_OEM_PLUS)),
            cs(Key::Other(VK_OEM_PLUS)),
            c(Key::Other(VK_ADD)),
        ],
    ),
    (
        "zoom-out",
        &[c(Key::Other(VK_OEM_MINUS)), c(Key::Other(VK_SUBTRACT))],
    ),
    ("zoom-reset", &[c(Key::Digit(0)), c(Key::Other(VK_NUMPAD0))]),
    ("inspector", &[cs(l('I')), k(Key::F(12))]),
    ("bookmark-page", &[cs(l('B'))]),
    ("hide-anything", &[cs(l('H'))]),
    ("reader", &[ca(l('R'))]),
    // Panels.
    ("show-history", &[c(l('H'))]),
    ("show-downloads", &[cs(l('J'))]),
    ("show-hidden", &[cs(l('U'))]),
    // Spaces.
    ("next-space", &[ca(Key::Right)]),
    ("previous-space", &[ca(Key::Left)]),
    // The Mac's ⌃1…⌃9 and ⌃N: Alt here (never Ctrl+Alt, which is AltGr).
    ("space-1", &[a(Key::Digit(1))]),
    ("space-2", &[a(Key::Digit(2))]),
    ("space-3", &[a(Key::Digit(3))]),
    ("space-4", &[a(Key::Digit(4))]),
    ("space-5", &[a(Key::Digit(5))]),
    ("space-6", &[a(Key::Digit(6))]),
    ("space-7", &[a(Key::Digit(7))]),
    ("space-8", &[a(Key::Digit(8))]),
    ("space-9", &[a(Key::Digit(9))]),
    ("new-space", &[a(l('N'))]),
    // Agents.
    ("agent", &[c(l('E'))]),
    // Window.
    ("toggle-sidebar", &[c(l('S'))]),
    ("toggle-layout", &[cs(l('S'))]),
    ("fullscreen", &[k(Key::F(11))]),
    ("settings", &[c(Key::Other(VK_OEM_COMMA))]),
    ("search", &[k(Key::Other(VK_BROWSER_SEARCH))]),
    ("quit", &[c(l('Q'))]),
];

/// The Windows commands the Mac's menus name, with the Mac's ids: the ones
/// Settings › Shortcuts can rebind.
pub const MAC_IDS: &[(&str, &str)] = &[
    ("new-tab", "newTab"),
    ("new-private-tab", "newPrivateTab"),
    ("new-canvas", "newCanvas"),
    ("reopen-tab", "reopenTab"),
    ("focus-field", "openAddress"),
    ("close-tab", "closeTab"),
    ("find", "find"),
    ("find-next", "findNext"),
    ("find-previous", "findPrevious"),
    ("toggle-layout", "tabsInSidebar"),
    ("toggle-sidebar", "foldSidebar"),
    ("sidebar-right", "sidebarRight"),
    ("reload", "reload"),
    ("hard-reload", "hardReload"),
    ("reader", "readingMode"),
    ("inspector", "inspect"),
    ("hide-anything", "hideElements"),
    ("show-hidden", "hiddenOnSite"),
    ("zoom-in", "zoomIn"),
    ("zoom-out", "zoomOut"),
    ("zoom-reset", "actualSize"),
    ("split", "split"),
    ("flip-panes", "flipPanes"),
    ("rotate-panes", "rotatePanes"),
    ("even-panes", "evenPanes"),
    ("separate-panes", "separatePanes"),
    ("agent", "agent"),
    ("personal-canvas", "canvas"),
    ("back", "back"),
    ("forward", "forward"),
    ("next-tab", "nextTab"),
    ("previous-tab", "previousTab"),
    ("palette", "searchTabs"),
    ("pin-tab", "pinTab"),
    ("duplicate-tab", "duplicateTab"),
    ("copy-address", "copyAddress"),
    ("copy-markdown", "copyMarkdown"),
    ("clear-tabs", "clearTabs"),
    ("pause-media", "stopSound"),
    ("bookmark-page", "addBookmark"),
    ("show-history", "history"),
    ("show-downloads", "downloads"),
    ("open-downloads-folder", "downloadsFolder"),
    ("new-space", "newSpace"),
    ("previous-space", "previousSpace"),
    ("next-space", "nextSpace"),
    ("settings", "settings"),
];

/// The Mac's id for Windows command `id`.
pub fn mac_id(id: &str) -> Option<&'static str> {
    MAC_IDS.iter().find(|(w, _)| *w == id).map(|(_, m)| *m)
}

/// The Windows command for the Mac's id `mac`.
pub fn win_id(mac: &str) -> Option<&'static str> {
    MAC_IDS.iter().find(|(_, m)| *m == mac).map(|(w, _)| *w)
}

/// Keys of Windows' own that no command may take, and what they are.
const SYSTEM: &[(&str, &str)] = &[
    ("Ctrl+A", "Select All"),
    ("Ctrl+C", "Copy"),
    ("Ctrl+V", "Paste"),
    ("Ctrl+X", "Cut"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Y", "Redo"),
    ("Ctrl+Shift+Z", "Redo"),
    ("Alt+F4", "Close Window"),
    ("Alt+Space", "the window menu"),
    ("Alt+Tab", "Windows' app switcher"),
    ("F1", "Help"),
    ("F10", "the menu key"),
];

/// What a fixed command's key is, in words, for "… is X — try another".
fn fixed_words(id: &str) -> &'static str {
    match id {
        "switch-tab" | "switch-tab-back" => "for switching tabs",
        "escape" => "Escape",
        "fullscreen" => "Full Screen",
        "quit" => "Quit Copper",
        "search" => "Search",
        id if id.starts_with("select-tab-") => "for picking a tab by its place",
        id if id.starts_with("space-") => "for picking a space by its place",
        _ => "one of Copper's keys",
    }
}

/// Windows' table: every Mac-named command with its first chord, and the
/// keys no command may have — Windows' own and the fixed commands'.
pub fn keymap() -> &'static Keymap {
    static MAP: OnceLock<Keymap> = OnceLock::new();
    MAP.get_or_init(|| {
        let defaults: Vec<(&str, String)> = MAC_IDS
            .iter()
            .map(|(win, mac)| {
                let key = BINDINGS
                    .iter()
                    .find(|(id, _)| id == win)
                    .and_then(|(_, chords)| chords.first())
                    .map(|c| label(*c))
                    .unwrap_or_default();
                (*mac, key)
            })
            .collect();
        let mut reserved: Vec<(String, &'static str)> =
            SYSTEM.iter().map(|(k, w)| (k.to_string(), *w)).collect();
        for (id, chords) in BINDINGS {
            if mac_id(id).is_none() {
                reserved.extend(chords.iter().map(|c| (label(*c), fixed_words(id))));
            }
        }
        let d: Vec<(&str, &str)> = defaults.iter().map(|(m, k)| (*m, k.as_str())).collect();
        let r: Vec<(&str, &'static str)> = reserved.iter().map(|(k, w)| (k.as_str(), *w)).collect();
        Keymap::new(&d, &r)
    })
}

thread_local! {
    /// The table now: the defaults with the `shortcuts` setting over them.
    static TABLE: RefCell<Option<Table>> = const { RefCell::new(None) };
}

/// Your own keys changed (or were read at launch).
pub fn set_overrides(overrides: BTreeMap<String, String>) {
    TABLE.with(|t| *t.borrow_mut() = Some(Table::new(keymap(), overrides)));
}

/// The table now.
pub fn table() -> Table {
    TABLE.with(|t| {
        t.borrow_mut()
            .get_or_insert_with(|| Table::new(keymap(), BTreeMap::new()))
            .clone()
    })
}

/// The table's word for `chord` (`Ctrl+Shift+T`), if it is one.
pub fn combo_of(chord: Chord) -> Option<Combo> {
    Combo::parse(&label(chord))
}

/// The command `chord` runs, if any: a key of the table's first, then the
/// fixed keys and the other spellings of a command's key.
pub fn command(chord: Chord) -> Option<&'static str> {
    TABLE.with(|t| {
        let mut t = t.borrow_mut();
        let t = t.get_or_insert_with(|| Table::new(keymap(), BTreeMap::new()));
        if let Some(combo) = combo_of(chord)
            && let Some(mac) = t.command(&combo)
        {
            return win_id(mac);
        }
        BINDINGS.iter().find_map(|(id, chords)| {
            let at = chords.iter().position(|c| *c == chord)?;
            match mac_id(id) {
                // The first is the table's; the rest go with it when the
                // command has no key at all.
                Some(mac) if at == 0 || t.is_cleared(mac) => None,
                _ => Some(*id),
            }
        })
    })
}

/// How a command's key is written (`Ctrl+Shift+T`), for tooltips and the
/// palette.
pub fn shortcut(id: &str) -> Option<String> {
    if let Some(mac) = mac_id(id) {
        return TABLE.with(|t| {
            t.borrow_mut()
                .get_or_insert_with(|| Table::new(keymap(), BTreeMap::new()))
                .combo(mac)
                .map(ToString::to_string)
        });
    }
    let (_, chords) = BINDINGS.iter().find(|(i, _)| *i == id)?;
    chords.first().map(|c| label(*c))
}

/// `Ctrl+Shift+T`.
pub fn label(chord: Chord) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(4);
    if chord.mods.ctrl {
        parts.push("Ctrl".into());
    }
    if chord.mods.alt {
        parts.push("Alt".into());
    }
    if chord.mods.shift {
        parts.push("Shift".into());
    }
    parts.push(key_name(chord.key));
    parts.join("+")
}

fn key_name(key: Key) -> String {
    match key {
        Key::Left => "Left".into(),
        Key::Right => "Right".into(),
        Key::Up => "Up".into(),
        Key::Down => "Down".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PgUp".into(),
        Key::PageDown => "PgDn".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Del".into(),
        Key::Insert => "Ins".into(),
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Tab => "Tab".into(),
        Key::Space => "Space".into(),
        Key::Menu => "Menu".into(),
        Key::Letter(ch) => ch.to_string(),
        Key::Digit(d) => d.to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Other(VK_OEM_PLUS) => "=".into(),
        Key::Other(VK_OEM_MINUS) => "-".into(),
        Key::Other(VK_OEM_COMMA) => ",".into(),
        Key::Other(VK_OEM_4) => "[".into(),
        Key::Other(VK_OEM_6) => "]".into(),
        Key::Other(VK_ADD) => "Num+".into(),
        Key::Other(VK_SUBTRACT) => "Num-".into(),
        Key::Other(VK_NUMPAD0) => "Num0".into(),
        Key::Other(VK_BROWSER_BACK) => "Browser Back".into(),
        Key::Other(VK_BROWSER_FORWARD) => "Browser Forward".into(),
        Key::Other(VK_BROWSER_REFRESH) => "Browser Refresh".into(),
        Key::Other(VK_BROWSER_SEARCH) => "Browser Search".into(),
        Key::Other(vk) => format!("0x{vk:02X}"),
    }
}

/// The toolkit's [`Key`] for virtual-key code `vk` (what WebView2's
/// accelerator event carries) — the same mapping the toolkit applies to its
/// own `WM_KEYDOWN`.
pub fn key_of(vk: u32) -> Key {
    match vk {
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x08 => Key::Backspace,
        0x2E => Key::Delete,
        0x2D => Key::Insert,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x09 => Key::Tab,
        0x20 => Key::Space,
        0x5D => Key::Menu,
        0x41..=0x5A => Key::Letter(char::from(vk as u8)),
        0x30..=0x39 => Key::Digit((vk - 0x30) as u8),
        0x70..=0x87 => Key::F((vk - 0x70 + 1) as u8),
        _ => Key::Other(vk),
    }
}

/// Whether a key pressed in a page is one Copper takes from it: only the
/// table's chords, and Escape only while the chrome has something open to
/// close (a page's own Escape — leaving a dialog, stopping a video — wins
/// otherwise).
pub fn page_takes(chord: Chord, chrome_has_overlay: bool) -> Option<&'static str> {
    let id = command(chord)?;
    match id {
        "escape" if !chrome_has_overlay => None,
        // The page's own find bar is never shown: Copper's is.
        _ => Some(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(key: Key, ctrl: bool, shift: bool, alt: bool) -> Chord {
        Chord::new(key, Mods { ctrl, shift, alt })
    }

    #[test]
    fn the_briefs_keys_are_bound() {
        let t = |k, ctrl, shift, alt| command(chord(k, ctrl, shift, alt));
        assert_eq!(t(Key::Letter('T'), true, false, false), Some("new-tab"));
        assert_eq!(t(Key::Letter('W'), true, false, false), Some("close-tab"));
        assert_eq!(t(Key::Letter('T'), true, true, false), Some("reopen-tab"));
        assert_eq!(t(Key::Letter('L'), true, false, false), Some("focus-field"));
        assert_eq!(t(Key::Letter('K'), true, false, false), Some("palette"));
        assert_eq!(t(Key::Letter('K'), true, false, true), Some("clean-up"));
        assert_eq!(t(Key::Letter('G'), false, true, true), Some("new-group"));
        assert_eq!(
            t(Key::Letter('G'), true, true, false),
            Some("find-previous")
        );
        assert_eq!(t(Key::Letter('C'), true, true, false), Some("copy-address"));
        assert_eq!(t(Key::Letter('C'), true, true, true), Some("copy-markdown"));
        assert_eq!(t(Key::Tab, true, false, false), Some("switch-tab"));
        assert_eq!(t(Key::Tab, true, true, false), Some("switch-tab-back"));
        assert_eq!(t(Key::PageDown, true, false, false), Some("next-tab"));
        assert_eq!(t(Key::PageUp, true, false, false), Some("previous-tab"));
        assert_eq!(t(Key::Digit(1), true, false, false), Some("select-tab-1"));
        assert_eq!(t(Key::Digit(9), true, false, false), Some("select-tab-9"));
        assert_eq!(t(Key::Letter('R'), true, false, false), Some("reload"));
        assert_eq!(t(Key::F(5), false, false, false), Some("reload"));
        assert_eq!(t(Key::Left, false, false, true), Some("back"));
        assert_eq!(t(Key::Right, false, false, true), Some("forward"));
        assert_eq!(t(Key::Letter('F'), true, false, false), Some("find"));
        assert_eq!(
            t(Key::Letter('B'), true, true, false),
            Some("bookmark-page")
        );
        assert_eq!(
            t(Key::Letter('H'), true, false, false),
            Some("show-history")
        );
        assert_eq!(
            t(Key::Letter('J'), true, true, false),
            Some("show-downloads")
        );
        assert_eq!(t(Key::Letter('U'), true, true, false), Some("show-hidden"));
        // Ctrl+Y is Redo in Windows text fields and pages.
        assert_eq!(t(Key::Letter('Y'), true, false, false), None);
        assert_eq!(
            t(Key::Other(VK_OEM_COMMA), true, false, false),
            Some("settings")
        );
        assert_eq!(t(Key::Letter('E'), true, false, false), Some("agent"));
        assert_eq!(t(Key::Letter('E'), true, true, false), Some("new-canvas"));
        assert_eq!(
            t(Key::Letter('N'), true, true, false),
            Some("new-private-tab")
        );
        assert_eq!(t(Key::F(11), false, false, false), Some("fullscreen"));
        assert_eq!(t(Key::Letter('N'), true, false, true), Some("little"));
        assert_eq!(t(Key::Escape, false, false, false), Some("escape"));
    }

    #[test]
    fn spaces_take_alt_and_tabs_take_ctrl() {
        let t = |k, ctrl, shift, alt| command(chord(k, ctrl, shift, alt));
        assert_eq!(t(Key::Digit(1), false, false, true), Some("space-1"));
        assert_eq!(t(Key::Digit(9), false, false, true), Some("space-9"));
        assert_eq!(t(Key::Digit(3), true, false, false), Some("select-tab-3"));
        assert_eq!(t(Key::Letter('N'), false, false, true), Some("new-space"));
        assert_eq!(t(Key::Right, true, false, true), Some("next-space"));
        assert_eq!(t(Key::Left, true, false, true), Some("previous-space"));
        assert_eq!(shortcut("space-2").as_deref(), Some("Alt+2"));
        assert_eq!(shortcut("new-space").as_deref(), Some("Alt+N"));
    }

    #[test]
    fn typing_is_never_a_command() {
        for ch in 'A'..='Z' {
            assert_eq!(command(chord(Key::Letter(ch), false, false, false)), None);
            assert_eq!(command(chord(Key::Letter(ch), false, true, false)), None);
        }
        assert_eq!(command(chord(Key::Enter, false, false, false)), None);
        assert_eq!(command(chord(Key::Tab, false, false, false)), None);
        // Copy, paste, select all, undo are the field's and the page's.
        for ch in ['A', 'C', 'V', 'X', 'Z'] {
            assert_eq!(command(chord(Key::Letter(ch), true, false, false)), None);
        }
    }

    #[test]
    fn no_chord_is_bound_twice() {
        let mut seen: Vec<Chord> = Vec::new();
        for (id, chords) in BINDINGS {
            for ch in *chords {
                assert!(!seen.contains(ch), "{id}: {} bound twice", label(*ch));
                seen.push(*ch);
            }
        }
    }

    #[test]
    fn escape_stays_with_the_page_unless_the_chrome_has_something_open() {
        let esc = chord(Key::Escape, false, false, false);
        assert_eq!(page_takes(esc, false), None);
        assert_eq!(page_takes(esc, true), Some("escape"));
        let t = chord(Key::Letter('T'), true, false, false);
        assert_eq!(page_takes(t, false), Some("new-tab"));
    }

    #[test]
    fn every_mac_named_command_rebinds_and_every_default_is_legal() {
        let map = keymap();
        let table = Table::new(map, BTreeMap::new());
        for (win, mac) in MAC_IDS {
            assert!(
                copper_shell_core::shortcuts::command(mac).is_some(),
                "{mac} is the Mac's"
            );
            if let Some(k) = map.standard(mac) {
                assert_eq!(table.check(map, Some(k), mac), None, "{win}: {k}");
            }
        }
        assert_eq!(
            map.standard("split").map(ToString::to_string).as_deref(),
            Some("Ctrl+Shift+D")
        );
        assert_eq!(map.standard("pinTab"), None, "Ardia's ⇧⌘D is split view");
        assert_eq!(
            map.standard("canvas").map(ToString::to_string).as_deref(),
            Some("Ctrl+Shift+O")
        );
        // The fixed keys are nobody's to take.
        let check = |k: &str| table.check(map, Combo::parse(k).as_ref(), "reload");
        use copper_shell_core::shortcuts::Problem;
        assert_eq!(
            check("Ctrl+3"),
            Some(Problem::Reserved("for picking a tab by its place"))
        );
        assert_eq!(
            check("Alt+2"),
            Some(Problem::Reserved("for picking a space by its place"))
        );
        assert_eq!(
            check("Ctrl+Tab"),
            Some(Problem::Reserved("for switching tabs"))
        );
        assert_eq!(check("F11"), Some(Problem::Reserved("Full Screen")));
        assert_eq!(check("Ctrl+C"), Some(Problem::Reserved("Copy")));
        assert_eq!(check("Ctrl+Alt+U"), None);
    }

    #[test]
    fn your_own_keys_win_and_the_old_ones_go_quiet() {
        let ctrl_r = chord(Key::Letter('R'), true, false, false);
        let ctrl_alt_u = chord(Key::Letter('U'), true, false, true);
        let f5 = chord(Key::F(5), false, false, false);
        set_overrides(BTreeMap::from([(
            "reload".to_string(),
            "Ctrl+Alt+U".to_string(),
        )]));
        assert_eq!(command(ctrl_alt_u), Some("reload"));
        assert_eq!(command(ctrl_r), None, "its old key is free");
        assert_eq!(command(f5), Some("reload"), "F5 still reloads");
        assert_eq!(shortcut("reload").as_deref(), Some("Ctrl+Alt+U"));
        // No key at all: its other spellings go too.
        set_overrides(BTreeMap::from([("reload".to_string(), String::new())]));
        assert_eq!(command(f5), None);
        assert_eq!(shortcut("reload"), None);
        // Another command's key, taken.
        set_overrides(BTreeMap::from([
            ("agent".to_string(), String::new()),
            ("duplicateTab".to_string(), "Ctrl+E".to_string()),
        ]));
        assert_eq!(
            command(chord(Key::Letter('E'), true, false, false)),
            Some("duplicate-tab")
        );
        assert_eq!(shortcut("agent"), None);
        // The fixed ones never move.
        assert_eq!(
            command(chord(Key::Digit(3), true, false, false)),
            Some("select-tab-3")
        );
        set_overrides(BTreeMap::new());
        assert_eq!(command(ctrl_r), Some("reload"));
    }

    #[test]
    fn labels() {
        assert_eq!(shortcut("reopen-tab").as_deref(), Some("Ctrl+Shift+T"));
        assert_eq!(shortcut("settings").as_deref(), Some("Ctrl+,"));
        assert_eq!(shortcut("back").as_deref(), Some("Alt+Left"));
        assert_eq!(shortcut("fullscreen").as_deref(), Some("F11"));
        assert_eq!(shortcut("nope"), None);
    }

    #[test]
    fn virtual_keys_map_like_the_toolkits() {
        assert_eq!(key_of(0x54), Key::Letter('T'));
        assert_eq!(key_of(0x31), Key::Digit(1));
        assert_eq!(key_of(0x74), Key::F(5));
        assert_eq!(key_of(0x7A), Key::F(11));
        assert_eq!(key_of(0x25), Key::Left);
        assert_eq!(key_of(0x09), Key::Tab);
        assert_eq!(key_of(0xBC), Key::Other(VK_OEM_COMMA));
    }
}
