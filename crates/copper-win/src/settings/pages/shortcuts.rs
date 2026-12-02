//! Shortcuts (Mac `Fork/ShortcutsSettings.swift`, copper-browser/Copper#224):
//! every command the Mac's menus name, with its key, grouped by menu. Click
//! a key and press new ones; a key another command holds asks before it
//! moves; Reset puts one back, Reset All every one. The table is
//! [`crate::keys`]'s; your keys are kept under `shortcuts`.

use super::redraw;
use crate::chrome::glyph;
use crate::platform::Shell;
use crate::settings::Page;
use crate::settings::form::{Form, Pill, Tone};
use copper_shell_core::shortcuts::{MENUS, Problem, Recorder};
use copper_win_ui::input::{Key, Mods};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Settings › Shortcuts.
pub(super) struct Shortcuts;

const ID: &str = "shortcuts";

thread_local! {
    /// The row waiting for keys, and what the last keys ran into.
    static REC: RefCell<Recorder> = RefCell::default();
}

/// Keep `next` as your keys: in the settings and in the table at once.
fn keep(shell: &Shell, next: BTreeMap<String, String>) {
    shell.update_settings(|s| s.set_shortcuts(&next));
    crate::keys::set_overrides(next);
}

/// Whether a row is listening for keys.
pub fn recording() -> bool {
    REC.with(|r| r.borrow().recording.is_some())
}

/// A key pressed while Settings › Shortcuts records one: `true` if it was
/// the recorder's. Esc stops; Backspace or Delete takes the key away; a
/// modifier alone waits for the rest.
pub fn press(shell: &Shell, key: Key, mods: Mods) -> bool {
    let Some(id) = REC.with(|r| r.borrow().recording) else {
        return false;
    };
    let plain = !mods.ctrl && !mods.alt && !mods.shift;
    // Shift, Ctrl, Alt (left and right) and the Windows keys on their own.
    if let Key::Other(0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) = key {
        return true;
    }
    let combo = match key {
        Key::Escape if plain => {
            REC.with(|r| r.borrow_mut().dismiss());
            redraw(shell, ID);
            return true;
        }
        Key::Backspace | Key::Delete if plain => None,
        _ => match crate::keys::combo_of(crate::keys::Chord::new(key, mods)) {
            Some(c) => Some(c),
            // A key the table has no word for: keep listening.
            None => return true,
        },
    };
    let table = crate::keys::table();
    let next = REC.with(|r| {
        r.borrow_mut()
            .propose(crate::keys::keymap(), &table, combo, id)
    });
    if let Some(next) = next {
        keep(shell, next);
    }
    redraw(shell, ID);
    true
}

impl Page for Shortcuts {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> &'static str {
        "Shortcuts"
    }
    fn blurb(&self) -> &'static str {
        "Every command and its keys. Click one to give it new ones."
    }
    fn glyph(&self) -> char {
        glyph::KEYBOARD
    }

    fn draw(&self, shell: &Shell) -> Form {
        let table = crate::keys::table();
        let (recording, note) = REC.with(|r| {
            let r = r.borrow();
            (r.recording, r.note.clone())
        });
        let registry = shell.view().commands();
        let mut f = Form::default();
        f.section("Your keys")
            .pills(
                "Change a shortcut",
                Some("Click its keys, then press the new ones. Backspace takes the key away, Esc stops."),
                vec![Pill {
                    action: "reset-all".into(),
                    label: "Reset All".into(),
                    filled: false,
                    enabled: !table.overrides().is_empty(),
                }],
            )
            .anchor("shortcuts.reset")
            .keywords(&["reset shortcuts", "default shortcuts", "restore keys"]);
        for menu in MENUS {
            let rows: Vec<_> = crate::keys::keymap()
                .commands
                .iter()
                .filter(|(c, _)| c.menu == menu)
                .filter(|(c, _)| {
                    crate::keys::win_id(c.id).is_some_and(|w| registry.get(w).is_some())
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            let sec = f.section(menu);
            for (c, _) in rows {
                let here = note.as_ref().filter(|n| n.id == c.id);
                let taken = here.is_some_and(|n| matches!(n.problem, Problem::Taken(_)));
                let pills = if taken {
                    vec![
                        Pill {
                            action: "replace".into(),
                            label: "Replace".into(),
                            filled: true,
                            enabled: true,
                        },
                        Pill {
                            action: "cancel".into(),
                            label: "Cancel".into(),
                            filled: false,
                            enabled: true,
                        },
                    ]
                } else {
                    let listening = recording == Some(c.id);
                    let mut v = Vec::new();
                    if table.is_changed(c.id) && !listening {
                        v.push(Pill {
                            action: format!("reset:{}", c.id),
                            label: "Reset".into(),
                            filled: false,
                            enabled: true,
                        });
                    }
                    v.push(Pill {
                        action: format!("record:{}", c.id),
                        label: if listening {
                            "Type the keys…".to_string()
                        } else {
                            table
                                .combo(c.id)
                                .map_or_else(|| "Add Key".to_string(), ToString::to_string)
                        },
                        filled: listening,
                        enabled: true,
                    });
                    v
                };
                let detail = here.map(|n| n.text());
                let mut words = vec!["keyboard shortcut", "shortcut", "hotkey", "keys"];
                words.extend(c.words.iter().copied());
                let line = sec
                    .pills(c.title, detail.as_deref(), pills)
                    .anchor(&format!("shortcuts.{}", c.id))
                    .keywords(&words);
                if here.is_some() {
                    line.tone(Tone::Error);
                }
            }
        }
        f
    }

    fn act(&self, shell: &Shell, action: &str, _value: &str) {
        let map = crate::keys::keymap();
        let table = crate::keys::table();
        let next = REC.with(|r| {
            let mut r = r.borrow_mut();
            match action.split_once(':') {
                Some(("record", id)) => {
                    // A second click on the row listening stops it.
                    if r.recording.is_some_and(|x| x == id) {
                        r.dismiss();
                    } else {
                        r.record(id);
                    }
                    None
                }
                Some(("reset", id)) => r.reset(map, &table, id),
                _ => match action {
                    "reset-all" => Some(r.reset_all()),
                    "replace" => r.replace(&table),
                    "cancel" => {
                        r.dismiss();
                        None
                    }
                    _ => None,
                },
            }
        });
        if let Some(next) = next {
            keep(shell, next);
        }
        redraw(shell, ID);
    }

    /// A recording never outlives the page.
    fn left(&self) {
        REC.with(|r| r.borrow_mut().dismiss());
    }
}
