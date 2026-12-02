//! Peek (Mac `Fork/Peek.swift`): Shift-click a link and it opens in a card
//! over the page you are on, rather than taking you away from it. Esc, the
//! cross or a click outside the card puts it away; Ctrl+Enter (or "Open as
//! Tab") keeps it as a tab beside the one it came from — the same page,
//! nothing loads again (`Shell::bring_in`). Settings › General can send a
//! pinned tab's links to other sites here too.
//!
//! Which clicks peek is copper-shell-core's `peek` (a page script that
//! posts to [`peek::HANDLER`]); the card is a [`Panel`] on a plate, with the
//! peeked page in a slot. Its page is in no row until it is kept, and goes
//! with the card otherwise.
//!
//! No split view on Windows yet, so the Mac's ⌥⌘↩ "Open in Split" is not
//! here.

use super::plate::{self, Plate};
use super::{Panel, Place};
use crate::chrome::glyph;
use crate::platform::Shell;
use crate::slot::PageHost;
use copper_core::browser::TabId;
use copper_engine::{PageEvent, PageView};
use copper_engine_webview2::WebView2Page;
use copper_engine_webview2::hosting::{FocusReason, KeyEventKind};
use copper_shell_core::peek;
use copper_win_ui::input::{Key, Mods};
use copper_win_ui::win::Ui;
use copper_win_ui::{Align, Insets, Node, NodeId, Size, Token, Trim};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const ID: &str = "peek";

/// The card on show.
struct Open {
    page: WebView2Page,
    /// The tab it was peeked from: "Open as Tab" lands beside it.
    from: Option<TabId>,
    slot: Option<NodeId>,
    host: Option<NodeId>,
    keep: Option<NodeId>,
    title: Option<NodeId>,
    kept: bool,
}

/// The panel.
#[derive(Default)]
pub struct Peek {
    open: RefCell<Option<Open>>,
    /// The window's size when the card opened (it fills most of it).
    window: Cell<Size>,
}

thread_local! {
    static PANEL: RefCell<Option<Rc<Peek>>> = const { RefCell::new(None) };
}

/// Register the panel.
pub fn register(shell: &Shell) {
    let p = Rc::new(Peek::default());
    PANEL.with(|s| *s.borrow_mut() = Some(p.clone()));
    shell.view().panels().add(shell, p);
}

fn panel() -> Option<Rc<Peek>> {
    PANEL.with(|p| p.borrow().clone())
}

/// A new tab page: its Shift-click (and, for a pin with the setting on,
/// other sites') links peek.
pub fn dress(shell: &Shell, tab: &TabId, page: &WebView2Page) {
    let pins = shell.settings().bool_or(peek::PINS, false)
        && shell.browser().tab(tab).is_some_and(|t| t.is_pinned());
    // shortcut: a tab pinned (or the setting switched) after its page was made peeks its pin links from its next page; re-dress on pin once it matters.
    page.add_user_script(&peek::script(pins));
    page.add_message_handler(peek::HANDLER, &copper_engine::World::Page);
}

/// A message from a page's script: peek at the address it sent.
pub fn message(shell: &Shell, tab: &TabId, body: &serde_json::Value) {
    if let Some(url) = body.as_str().filter(|u| peek::takes(u)) {
        open(shell, url, Some(tab.clone()));
    }
}

/// Peek at `url` over the tab in front (from `from`).
pub fn open(shell: &Shell, url: &str, from: Option<TabId>) {
    let Some(p) = panel() else { return };
    if shell.view().panels().showing() == Some(ID) {
        shell.view().panels().hide(shell);
    }
    let space = from
        .as_ref()
        .and_then(|t| shell.browser().tab(t).map(|t| t.space.clone()));
    let Some(page) = shell.loose_page(space.as_deref()) else {
        return;
    };
    let size = shell
        .view()
        .chrome()
        .read(|ui, _| ui.size())
        .unwrap_or(Size::new(1200.0, 800.0));
    p.window.set(size);
    *p.open.borrow_mut() = Some(Open {
        page: page.clone(),
        from,
        slot: None,
        host: None,
        keep: None,
        title: None,
        kept: false,
    });
    listen(shell, &page);
    page.load(url);
    super::show(shell, ID);
    page.move_focus(FocusReason::Programmatic);
}

/// The peeked page's keys (Esc, Ctrl+W away; Ctrl+Enter keeps it) and what
/// it does (its title on the card, its address under it).
fn listen(shell: &Shell, page: &WebView2Page) {
    let weak = shell.downgrade();
    page.on_accelerator_key(move |k| {
        if !matches!(k.kind, KeyEventKind::KeyDown | KeyEventKind::SystemKeyDown) {
            return false;
        }
        let mods = Mods {
            ctrl: k.ctrl,
            shift: k.shift,
            alt: k.alt,
        };
        let key = crate::keys::key_of(k.virtual_key);
        if action(key, mods).is_none() {
            return false;
        }
        let weak = weak.clone();
        copper_win_rt::spawn_local(async move {
            if let Some(s) = weak.upgrade() {
                run(&s, key, mods);
            }
        });
        true
    });
    let mut events = page.events();
    let weak = shell.downgrade();
    let id = page.page_id();
    copper_win_rt::spawn_local(async move {
        while let Some(ev) = events.next().await {
            let (Some(shell), Some(p)) = (weak.upgrade(), panel()) else {
                break;
            };
            let nodes = {
                let o = p.open.borrow();
                match o.as_ref() {
                    Some(o) if o.page.page_id() == id && !o.kept => (o.title, o.host),
                    _ => break,
                }
            };
            match ev {
                PageEvent::Title(t) => {
                    let t = t.filter(|t| !t.is_empty()).unwrap_or_else(|| "Peek".into());
                    if let Some(n) = nodes.0 {
                        shell
                            .view()
                            .chrome()
                            .edit(move |ui, _| ui.tree.set_text(n, &t));
                    }
                }
                PageEvent::Url(Some(url)) => {
                    let host = copper_core::address::pretty_str(&url);
                    if let Some(n) = nodes.1 {
                        shell
                            .view()
                            .chrome()
                            .edit(move |ui, _| ui.tree.set_text(n, &host));
                    }
                }
                PageEvent::NewWindow(req) => {
                    if let Some(url) = req.url.filter(|u| !u.is_empty() && u != "about:blank") {
                        shell.open(
                            &url,
                            copper_shell_core::shell::OpenTab {
                                foreground: true,
                                ..Default::default()
                            },
                        );
                    }
                }
                PageEvent::CloseRequested => {
                    shell.view().panels().hide(&shell);
                }
                _ => {}
            }
        }
    });
}

/// What a key does while the card is up.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Close,
    Keep,
}

fn action(key: Key, mods: Mods) -> Option<Do> {
    let ctrl = Mods {
        ctrl: true,
        shift: false,
        alt: false,
    };
    match (key, mods) {
        (Key::Escape, m) if m == Mods::NONE => Some(Do::Close),
        (Key::Letter('W'), m) if m == ctrl => Some(Do::Close),
        (Key::Enter, m) if m == ctrl => Some(Do::Keep),
        _ => None,
    }
}

fn run(shell: &Shell, key: Key, mods: Mods) -> bool {
    match action(key, mods) {
        Some(Do::Close) => shell.view().panels().hide(shell),
        Some(Do::Keep) => {
            keep(shell);
            true
        }
        None => false,
    }
}

/// "Open as Tab" (Ctrl+Enter): the page, kept, as a tab beside the one it
/// was peeked from, and gone to.
fn keep(shell: &Shell) {
    let Some(p) = panel() else { return };
    let Some((page, slot, from)) = p.open.borrow_mut().as_mut().map(|o| {
        o.kept = true;
        (o.page.clone(), o.slot.take(), o.from.clone())
    }) else {
        return;
    };
    page.on_accelerator_key(|_| false);
    if let Some(slot) = slot {
        shell
            .view()
            .chrome()
            .edit(move |ui, _| ui.remove_slot(slot));
    }
    shell.view().panels().hide(shell);
    if let Some(from) = from.filter(|f| shell.browser().tab(f).is_some()) {
        shell.select(&from);
    }
    shell.bring_in(page, None, true);
}

impl Panel for Peek {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> String {
        "Peek".into()
    }
    fn glyph(&self) -> char {
        glyph::WINDOW
    }
    fn name(&self) -> String {
        String::new()
    }
    fn width(&self) -> f32 {
        let w = self.window.get().w;
        (w - 2.0 * (w * 0.07).max(48.0)).max(360.0)
    }
    fn place(&self) -> Place {
        Place::Sheet
    }

    fn build(&self, ui: &mut Ui, plate: &Plate) {
        let mut o = self.open.borrow_mut();
        let Some(o) = o.as_mut() else { return };
        let h = self.window.get().h;
        let row = ui.tree.add(
            plate.body,
            Node::row()
                .gap(8.0)
                .align(Align::Center)
                .padding(Insets::new(0.0, 0.0, 0.0, 10.0)),
        );
        let host = ui.tree.add(
            row,
            Node::text("", 11.5)
                .ink(Token::Muted)
                .trim(Trim::Middle)
                .grow(1.0),
        );
        let keep = plate::pill(ui, row, "Open as Tab");
        // The page: most of the window's height (the Mac's insets), under
        // the plate's head and this row.
        let tall = (h - 2.0 * (h * 0.06).max(36.0) - 120.0).max(200.0);
        let slot = ui.tree.add(
            plate.body,
            Node::slot().fill_width().height(tall).name("Peeked page"),
        );
        ui.set_slot(slot, Box::new(PageHost::new(o.page.clone())));
        o.slot = Some(slot);
        o.host = Some(host);
        o.keep = Some(keep);
        o.title = plate.title;
    }

    fn refresh(&self, _shell: &Shell) {}

    fn click(&self, shell: &Shell, id: NodeId) -> bool {
        let keep_node = self.open.borrow().as_ref().and_then(|o| o.keep);
        if keep_node == Some(id) {
            keep(shell);
            return true;
        }
        false
    }

    fn key(&self, shell: &Shell, key: Key, mods: Mods, _focused: Option<NodeId>) -> bool {
        run(shell, key, mods)
    }

    fn closing(&self, shell: &Shell) {
        // Not kept: the page goes with the card.
        let slot = self.open.borrow_mut().as_mut().and_then(|o| o.slot.take());
        if let Some(slot) = slot {
            shell
                .view()
                .chrome()
                .edit(move |ui, _| ui.remove_slot(slot));
        }
    }

    fn closed(&self) {
        self.open.borrow_mut().take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_keys() {
        let ctrl = Mods {
            ctrl: true,
            shift: false,
            alt: false,
        };
        assert_eq!(action(Key::Escape, Mods::NONE), Some(Do::Close));
        assert_eq!(action(Key::Letter('W'), ctrl), Some(Do::Close));
        assert_eq!(action(Key::Enter, ctrl), Some(Do::Keep));
        assert_eq!(action(Key::Enter, Mods::NONE), None);
        assert_eq!(action(Key::Letter('K'), ctrl), None);
    }
}
