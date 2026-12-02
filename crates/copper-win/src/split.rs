//! Split view on Windows (Mac `Fork/Split.swift`): the commands, the
//! gutters that drag, and a click into another pane making its tab the
//! active one. The splits themselves are the shell's
//! ([`copper_shell_core::split`]); the stage lays the panes out
//! ([`crate::chrome::stage`]); a row carried from the column onto the
//! page's edge makes one ([`crate::chrome::drag`]).

use crate::chrome::glyph;
use crate::commands::Command;
use crate::platform::Shell;
use copper_core::browser::TabId;
use copper_shell_core::split;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

fn in_split(s: &Shell) -> bool {
    s.split_shown().is_some()
}

/// Run a split change on the active tab's split; say why not, if not.
fn edit(s: &Shell, f: impl FnOnce(&mut copper_core::Browser, &TabId)) {
    let Some(id) = s.active_id() else { return };
    let _ = s.split_edit(|b| {
        f(b, &id);
        Ok(())
    });
}

/// Ctrl+Shift+D: a split with the next tab, or the split closed.
pub fn toggle(s: &Shell) {
    if let Err(why) = s.split_edit(split::toggle) {
        s.toast(why);
    }
}

/// `tab` beside the active tab, at `edge` (a row dropped on the page).
pub fn open_beside(s: &Shell, tab: &TabId, edge: split::Edge) {
    let Some(active) = s.active_id() else { return };
    if let Err(why) = s.split_edit(|b| split::open(b, &active, tab, edge)) {
        s.toast(why);
    }
}

/// The split commands, for the palette and the keys.
pub fn commands() -> Vec<Command> {
    vec![
        Command::new("split", "Split View", glyph::SPLIT, toggle).when(|s| s.active_id().is_some()),
        Command::new("flip-panes", "Flip Panes", glyph::SPLIT, |s| {
            edit(s, split::flip)
        })
        .when(in_split),
        Command::new("rotate-panes", "Stack Panes", glyph::SPLIT, |s| {
            edit(s, split::rotate)
        })
        .when(in_split),
        Command::new("even-panes", "Make Panes Even", glyph::SPLIT, |s| {
            edit(s, split::even_out)
        })
        .when(in_split),
        Command::new("separate-panes", "Separate All Panes", glyph::SPLIT, |s| {
            edit(s, split::close)
        })
        .when(in_split),
    ]
}

thread_local! {
    /// A gutter in the hand: which, and the shares it began with.
    static PULL: RefCell<Option<(usize, Vec<f64>)>> = const { RefCell::new(None) };
    /// When a gutter was last pressed: a second press soon after evens.
    static LAST_PRESS: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
}

/// The gutters' drag, from the window's raw mouse messages (the toolkit
/// has no drag events, as the agent pane's grip): a press on a gutter
/// captures the mouse, moves resize the two panes it parts, the release
/// keeps the shares on the tabs; two presses in a row even them out.
pub fn hook_dividers(shell: &Shell) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetDoubleClickTime, ReleaseCapture, SetCapture,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    };
    let chrome = shell.view().chrome().clone();
    let hwnd = chrome.window().hwnd();
    let weak = shell.downgrade();
    copper_win_rt::add_message_hook(move |m| {
        if m.hwnd != hwnd.0 as isize {
            return false;
        }
        let lx = f32::from(m.lparam as u32 as u16 as i16);
        let ly = f32::from((m.lparam as u32 >> 16) as u16 as i16);
        match m.message {
            WM_LBUTTONDOWN => {
                // A press in another pane makes its tab the active one (focus
                // follows the pointer, no second notion of selection); the
                // press itself goes on into the page.
                // (Not through the card, a panel or a sheet over the page.)
                let pressed = (!chrome.has_overlay())
                    .then(|| {
                        chrome.read(move |ui, st| {
                            let s = ui.scale().max(0.5);
                            st.stage
                                .pane_at(ui, lx / s, ly / s)
                                .filter(|t| st.stage.shown() != Some(t))
                        })
                    })
                    .flatten()
                    .flatten();
                if let Some(tab) = pressed {
                    let weak = weak.clone();
                    copper_win_rt::spawn_local(async move {
                        if let Some(s) = weak.upgrade() {
                            s.select(&tab);
                        }
                    });
                    return false;
                }
                let Some(Some((i, shares))) = chrome.read(move |ui, st| {
                    let l = st.stage.split()?;
                    let s = ui.scale().max(0.5);
                    let (x, y) = (lx / s, ly / s);
                    let i = st.stage.dividers().iter().position(|d| {
                        let r = ui.tree.window_rect(*d);
                        ui.tree.is_shown(*d)
                            && x >= r.x
                            && x < r.x + r.w
                            && y >= r.y
                            && y < r.y + r.h
                    })?;
                    Some((i, l.shares.clone()))
                }) else {
                    return false;
                };
                // SAFETY: a plain query.
                let double = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
                let again = LAST_PRESS
                    .get()
                    .is_some_and(|(j, at)| j == i && at.elapsed() < double);
                LAST_PRESS.set(Some((i, Instant::now())));
                if again {
                    LAST_PRESS.set(None);
                    if let Some(s) = weak.upgrade() {
                        let weak = s.downgrade();
                        copper_win_rt::spawn_local(async move {
                            if let Some(s) = weak.upgrade() {
                                edit(&s, split::even_out);
                            }
                        });
                    }
                    return true;
                }
                PULL.with(|p| *p.borrow_mut() = Some((i, shares)));
                // SAFETY: capturing our own window's mouse on its thread.
                unsafe {
                    SetCapture(hwnd);
                }
                true
            }
            WM_MOUSEMOVE => {
                let Some((i, shares)) = PULL.with(|p| p.borrow().clone()) else {
                    return false;
                };
                if m.wparam & 0x0001 == 0 {
                    keep(&weak);
                    return false;
                }
                chrome.edit(move |ui, st| {
                    let Some(stacked) = st.stage.split().map(|l| l.stacked) else {
                        return;
                    };
                    let Some((start, span)) = st.stage.split_span(ui) else {
                        return;
                    };
                    let s = ui.scale().max(0.5);
                    let along = f64::from(if stacked { ly } else { lx } / s);
                    // The gutters before this one take no share.
                    let at = along - start - split::GUTTER * (i as f64 + 0.5);
                    let least = if stacked {
                        split::LEAST_TALL
                    } else {
                        split::LEAST
                    };
                    let span = span.max(1.0);
                    let next = split::pulled(&shares, i, at / span, least / span);
                    st.stage.set_shares(ui, next);
                });
                true
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if PULL.with(|p| p.borrow().is_none()) {
                    return false;
                }
                if m.message == WM_LBUTTONUP {
                    // SAFETY: releasing the capture this hook took.
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                keep(&weak);
                m.message == WM_LBUTTONUP
            }
            _ => false,
        }
    });
}

/// The pull is over: the shares the stage shows go onto the tabs.
fn keep(weak: &crate::platform::WeakShell) {
    PULL.with(|p| p.borrow_mut().take());
    let Some(s) = weak.upgrade() else { return };
    let Some(Some(shares)) = s
        .view()
        .chrome()
        .read(|_, st| st.stage.split().map(|l| l.shares.clone()))
    else {
        return;
    };
    let weak = s.downgrade();
    copper_win_rt::spawn_local(async move {
        let Some(s) = weak.upgrade() else { return };
        let Some(mut l) = s.split_shown() else { return };
        if l.shares.len() == shares.len() {
            l.shares = shares;
            let _ = s.split_edit(|b| {
                split::write(b, &l);
                Ok(())
            });
        }
    });
}
