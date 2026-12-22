//! Favicons as the window's pictures.
//!
//! The shell hands the view decoded icons ([`Icon`], shared); the toolkit
//! draws pictures by number. Each distinct icon gets a number once, its
//! pixels are given to the window once for each ground it is on, and the
//! number is retired when the shell lets go of the icon.

use crate::platform::Icon;
use copper_win_ui::ink::Ground;
use copper_win_ui::win::Ui;
use std::rc::{Rc, Weak};

/// The numbers handed out, by icon.
#[derive(Default)]
pub struct Images {
    live: Vec<(Weak<crate::picture::Picture>, Ground, u32)>,
    next: u32,
}

impl Images {
    /// `icon`'s number on the window's own ground (a panel, the palette).
    pub fn id(&mut self, ui: &mut Ui, icon: &Icon) -> u32 {
        self.on(ui, icon, Ground::Window)
    }

    /// `icon`'s number on `ground`, giving its pixels to the window the
    /// first time.
    pub fn on(&mut self, ui: &mut Ui, icon: &Icon, ground: Ground) -> u32 {
        if let Some((_, _, id)) = self
            .live
            .iter()
            .find(|(w, g, _)| *g == ground && std::ptr::eq(w.as_ptr(), Rc::as_ptr(icon)))
        {
            return *id;
        }
        self.sweep(ui);
        self.next = self.next.wrapping_add(1).max(1);
        let id = self.next;
        ui.set_mark(id, icon.bgra.clone(), icon.w, icon.h, ground);
        self.live.push((Rc::downgrade(icon), ground, id));
        id
    }

    /// Retire the numbers of icons nobody holds any more.
    pub fn sweep(&mut self, ui: &mut Ui) {
        self.live.retain(|(w, _, id)| {
            let alive = w.strong_count() > 0;
            if !alive {
                ui.remove_image(*id);
            }
            alive
        });
    }
}
