//! The pages Settings opens with, in the Mac's words (`SettingsIndex.swift`
//! blurbs, `Settings.swift` rows). The rail places them by id
//! (`settings::index::GROUPS`), so the order here doesn't matter.
//!
//! One file per page so each can be owned and changed on its own. A page
//! another worker adds is one `mod` line and one `vec!` line here. Eleven
//! pages, as the Mac's since Copper#224 added Shortcuts: Downloads is a section of General,
//! Addons of Extensions, Updates of About (their files draw the section
//! and hear its actions); Labs is gone, and Voice is a line on
//! Intelligence.
//!
//! What Copper for Windows can't do yet is said, faded, with no control
//! ([`not_yet`]) — never a switch that does nothing.

use super::Page;
use super::form::Section;
use crate::platform::Shell;
use std::rc::Rc;

mod about;
mod addons;
mod agents;
mod cloud;
mod downloads;
mod extensions;
mod general;
mod intelligence;
mod passwords;
mod privacy;
pub mod shortcuts;
mod space_page;
mod spaces;
mod tabs;
mod updates;

/// Every page.
pub fn all() -> Vec<Rc<dyn Page>> {
    vec![
        Rc::new(general::General),
        Rc::new(tabs::Tabs),
        Rc::new(spaces::Spaces),
        Rc::new(extensions::Extensions),
        Rc::new(shortcuts::Shortcuts),
        Rc::new(intelligence::Intelligence),
        Rc::new(passwords::Passwords),
        Rc::new(privacy::Privacy),
        Rc::new(cloud::Cloud),
        Rc::new(agents::Agents),
        Rc::new(about::About),
    ]
}

/// What the pages put in place when Copper starts, before Settings is ever
/// opened (the downloads folder chosen last time).
pub fn start(shell: &Shell) {
    downloads::start(shell);
    extensions::start(shell);
}

/// A switch setting's stored value as a bool.
pub(super) fn on(v: &str) -> bool {
    v == "on"
}

/// A row for something Copper for Windows can't do yet: its title, why,
/// faded and with nothing to press.
pub(super) fn not_yet<'a>(sec: &'a mut Section, title: &str, detail: &str) -> &'a mut Section {
    sec.note(title, Some(detail)).disabled(true)
}

pub(super) use super::count;

/// Draw page `id` again once something it shows has changed (an answer
/// from a vault, a dialog, the network).
pub(super) fn redraw(shell: &Shell, id: &str) {
    super::changed(shell, id);
}
