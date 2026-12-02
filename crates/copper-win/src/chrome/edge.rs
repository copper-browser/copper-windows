//! The column's page-side edge: drag it to make the column wider or
//! narrower, between the Mac's 176 and 440 (`Metrics.sideMin`, `sideMax`),
//! kept in `sidebar.width`. The toolkit has no drag events, so the window's
//! raw mouse messages are read, as the agent pane's grip does.

use crate::platform::Shell;
use copper_core::settings::{SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN};
use std::cell::Cell;

thread_local! {
    /// The edge in the hand: the width and pointer x (DIPs) it began at.
    static DRAG: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
}

/// The width the column takes with the pointer at `x`, having begun at
/// `x0` with width `from`; on the right, dragging left widens it.
pub fn dragged(from: f32, x0: f32, x: f32, right: bool) -> f32 {
    let moved = if right { x0 - x } else { x - x0 };
    (from + moved).clamp(SIDEBAR_WIDTH_MIN as f32, SIDEBAR_WIDTH_MAX as f32)
}

/// Follow the edge's drag.
pub fn hook(shell: &Shell) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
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
                let Some(Some(start)) = chrome.read(move |ui, st| {
                    let s = ui.scale().max(0.5);
                    let (x, y) = (lx / s, ly / s);
                    let r = ui.tree.window_rect(st.ids.edge);
                    let on = ui.tree.is_shown(st.ids.edge)
                        && x >= r.x
                        && x < r.x + r.w
                        && y >= r.y
                        && y < r.y + r.h;
                    on.then_some((st.width, x))
                }) else {
                    return false;
                };
                DRAG.set(Some(start));
                // SAFETY: capturing our own window's mouse on its thread.
                unsafe {
                    SetCapture(hwnd);
                }
                true
            }
            WM_MOUSEMOVE => {
                let Some((from, x0)) = DRAG.get() else {
                    return false;
                };
                if m.wparam & 0x0001 == 0 {
                    keep(&weak);
                    return false;
                }
                chrome.edit(move |ui, st| {
                    let x = lx / ui.scale().max(0.5);
                    let w = dragged(from, x0, x, st.right && st.side);
                    if (w - st.width).abs() >= 0.5 {
                        st.width = w;
                        super::events::apply_layout(ui, st);
                    }
                });
                true
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if DRAG.get().is_none() {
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

/// Let go: the width is kept.
fn keep(weak: &crate::platform::WeakShell) {
    DRAG.set(None);
    let Some(s) = weak.upgrade() else { return };
    let Some(w) = s.view().chrome().read(|_, st| st.width) else {
        return;
    };
    s.update_settings(|st| st.set_sidebar_width(f64::from(w).round()));
    tracing::debug!(width = w, "column resized");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_column_keeps_between_its_bounds_and_widens_toward_the_page() {
        use super::dragged;
        assert_eq!(dragged(232.0, 232.0, 300.0, false), 300.0);
        assert_eq!(
            dragged(232.0, 1000.0, 932.0, true),
            300.0,
            "on the right, left widens"
        );
        assert_eq!(dragged(232.0, 232.0, 900.0, false), 440.0);
        assert_eq!(dragged(232.0, 232.0, 0.0, false), 176.0);
    }
}
