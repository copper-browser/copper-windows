//! Float the video (Mac `Float.swift`, Ctrl+Shift+P, "Float the Video";
//! copper-browser/Copper#223's float on leaving). WebView2 has the web's
//! Picture-in-Picture, so the playing video goes into Chromium's own
//! floating window (copper-shell-core's `float::script`), asked for as a
//! user's gesture over DevTools, which Picture-in-Picture needs.
//!
//! By hand it floats the biggest playing video, or puts one back. On its
//! own, leaving a tab that plays floats a video you can hear, and coming
//! back to that tab puts it back; one floated by hand stays out until you
//! say.

use crate::chrome::glyph;
use crate::commands::Command;
use crate::platform::Shell;
use copper_core::browser::TabId;
use copper_shell_core::float;
use copper_shell_core::{Refresh, ShellView};
use std::cell::RefCell;

thread_local! {
    /// The tab on the stage last, and the one whose video floated on its
    /// own.
    static TABS: RefCell<(Option<TabId>, Option<TabId>)> = const { RefCell::new((None, None)) };
}

/// The tab whose video floated on its own, while it is out.
pub fn floated() -> Option<TabId> {
    TABS.with(|t| t.borrow().1.clone())
}

/// Float the Video (the palette, Ctrl+Shift+P).
pub fn commands() -> [Command; 1] {
    [
        Command::new("float-video", "Float the Video", glyph::VIDEO, toggle)
            .when(|s| s.active_page().is_some()),
    ]
}

/// Ctrl+Shift+P: float the video in front, or put it back.
fn toggle(shell: &Shell) {
    let Some(page) = shell.active_page() else {
        return;
    };
    TABS.with(|t| t.borrow_mut().1 = None);
    let answer = page.eval_as_user(&float::script(false));
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        let answer = answer.await;
        let said = answer.as_ref().ok().and_then(|a| a.as_str());
        if !matches!(said, Some("floating" | "landed"))
            && let Some(shell) = weak.upgrade()
        {
            if let Err(e) = &answer {
                tracing::debug!("float: {e}");
            }
            shell.toast("Nothing is playing here");
        }
    });
}

/// The stage shows `tab` now: a video in the tab left behind floats on its
/// own if it plays, and one that floated on its own comes back with its
/// tab.
pub fn showing(shell: &Shell, tab: Option<&TabId>) {
    let (left, floated) = TABS.with(|t| {
        let mut t = t.borrow_mut();
        let left = std::mem::replace(&mut t.0, tab.cloned());
        (left, t.1.clone())
    });
    if left.as_ref() == tab {
        return;
    }
    if let Some(back) = floated.filter(|f| Some(f) == tab) {
        TABS.with(|t| t.borrow_mut().1 = None);
        if let Some(page) = shell.page(&back) {
            let done = page.eval_as_user(float::LAND);
            copper_win_rt::spawn_local(async move {
                let _ = done.await;
            });
        }
    }
    let Some(left) = left else { return };
    let Some(slot) = shell.slot(&left).filter(|s| s.audio.get()) else {
        return;
    };
    let answer = slot.page.eval_as_user(&float::script(true));
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        if answer.await.ok().as_ref().and_then(|a| a.as_str()) == Some(float::FLOATING) {
            TABS.with(|t| t.borrow_mut().1 = Some(left));
            // The mini player steps aside for it.
            if let Some(shell) = weak.upgrade() {
                shell.view().refresh(&shell, &Refresh::default());
            }
        }
    });
}
