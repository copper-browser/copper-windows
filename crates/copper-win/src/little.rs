//! Little Copper (Ctrl+Alt+N; Mac `Fork/Little.swift`): one page in a small
//! window. No column and no row of tabs — a slim bar with back, the address
//! and "Open in Copper", which moves the page into the browser window as a
//! tab: the same page, nothing loads again (`Shell::bring_in`). Air
//! Traffic Control can send links from other apps here (`air_traffic`).
//!
//! The page is in no row: not in the session, never asleep, closed with its
//! window. It uses the cookie jar of the space it was opened for, and that
//! is the space "Open in Copper" takes it to. A link that asks for a new
//! window opens a tab in the browser window.

use crate::chrome::glyph;
use crate::commands::Command;
use crate::keys::{self, Chord};
use crate::platform::Shell;
use crate::slot::PageHost;
use copper_core::address;
use copper_core::settings::Look;
use copper_engine::{PageEvent, PageView};
use copper_engine_webview2::WebView2Page;
use copper_engine_webview2::hosting::{FocusReason, KeyEventKind};
use copper_win_ui::input::{Key, Mods};
use copper_win_ui::tokens::metrics;
use copper_win_ui::win::{Backdrop, Options, Ui, Window};
use copper_win_ui::{
    Align, Appearance, Edge, Event, Insets, Node, NodeId, Role, Size, Swatch, Token, Weight,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

/// The window's first size and its smallest (the Mac's 960×680, 420×300).
const SIZE: Size = Size::new(960.0, 680.0);
const MIN: Size = Size::new(420.0, 300.0);
const TITLE: &str = "Little Copper";

#[derive(Clone, Copy)]
struct Nodes {
    back: NodeId,
    field: NodeId,
    open: NodeId,
    slot: NodeId,
}

/// One Little Copper window.
pub struct Little {
    window: Window,
    page: WebView2Page,
    /// The space it was opened for: where "Open in Copper" takes the page.
    space: String,
    nodes: Nodes,
    /// "Open in Copper" took the page: closing leaves it be.
    moved: Cell<bool>,
    events: RefCell<VecDeque<Event>>,
    scheduled: Cell<bool>,
    shell: crate::platform::WeakShell,
}

thread_local! {
    static ALL: RefCell<Vec<Rc<Little>>> = const { RefCell::new(Vec::new()) };
}

/// The Little Copper command (Ctrl+Alt+N).
pub fn register(shell: &Shell) {
    shell.view().commands().add(Command::new(
        "little",
        "New Little Copper Window",
        glyph::WINDOW,
        |s| open(s, None, None),
    ));
}

/// How many are open (tests, the log).
pub fn count() -> usize {
    ALL.with(|a| a.borrow().len())
}

/// Open `url` (or an empty page, the address field waiting) in a new
/// Little Copper, in `space`'s jar (`None` or gone: the space in front).
pub fn open(shell: &Shell, url: Option<&str>, space: Option<&str>) {
    let space = {
        let b = shell.browser();
        space
            .filter(|s| b.space(s).is_some())
            .unwrap_or_else(|| b.current_space_id())
            .to_string()
    };
    let Some(page) = shell.loose_page(Some(&space)) else {
        return;
    };
    let appearance = match shell.settings().look() {
        Look::Light => Appearance::Light,
        Look::Dark => Appearance::Dark,
        Look::System => Appearance::System,
    };
    let me: Rc<OnceCell<Weak<Little>>> = Rc::new(OnceCell::new());
    let heard = me.clone();
    let window = match Window::new(
        Options {
            title: TITLE.into(),
            size: SIZE,
            min_size: MIN,
            appearance,
            backdrop: Backdrop::Mica,
        },
        move |_: &mut Ui, e: Event| {
            if let Some(l) = heard.get().and_then(Weak::upgrade) {
                l.heard(e);
            }
        },
    ) {
        Ok(w) => w,
        Err(e) => {
            tracing::warn!("Little Copper: no window ({e})");
            return;
        }
    };
    let host = page.clone();
    let Some(nodes) = window.with(move |ui| build(ui, host)) else {
        return;
    };
    let little = Rc::new(Little {
        window,
        page: page.clone(),
        space,
        nodes,
        moved: Cell::new(false),
        events: RefCell::default(),
        scheduled: Cell::new(false),
        shell: shell.downgrade(),
    });
    let _ = me.set(Rc::downgrade(&little));
    little.listen();
    ALL.with(|a| a.borrow_mut().push(little.clone()));
    match url {
        Some(url) => {
            page.load(url);
            little.show_address(url);
        }
        None => {
            let _ = little.window.with(|ui| ui.focus(Some(nodes.field)));
        }
    }
    little.window.show();
    if url.is_some() {
        page.move_focus(FocusReason::Programmatic);
    }
    tracing::info!(open = count(), "Little Copper");
}

/// The bar (back, the address, Open in Copper) over the page's slot.
fn build(ui: &mut Ui, page: WebView2Page) -> Nodes {
    let root = ui.content();
    let column = ui
        .tree
        .add(root, Node::column().grow(1.0).fill(Token::Ground));
    // The caption's own height, so the bar lines up with its buttons; the
    // empty part of it drags the window.
    let bar = ui.tree.add(
        column,
        Node::row()
            .height(metrics::BARE)
            .padding(Insets::new(
                8.0,
                0.0,
                copper_win_ui::chrome::Caption::width() + 8.0,
                0.0,
            ))
            .gap(8.0)
            .align(Align::Center)
            .edge(Edge::Bottom, Token::Hairline)
            .drag(),
    );
    let back = ui.tree.add(
        bar,
        Node::new()
            .size(26.0, 26.0)
            .radius(6.0)
            .hover_fill(Token::Hover)
            .align(Align::Center)
            .button("Back")
            .tooltip("Back (Alt+Left)"),
    );
    ui.tree.add(
        back,
        Node::glyph(glyph::BACK, 12.0, 26.0)
            .ink(Token::Ink)
            .role(Role::None),
    );
    let field = ui.tree.add(
        bar,
        Node::field("Search or enter address", 12.0)
            .placeholder_ink(Swatch::Fade(Token::Ink, 0.35))
            .height(26.0)
            .padding(Insets::hv(10.0, 0.0))
            .radius(6.0)
            .fill(Token::Wash)
            .grow(1.0)
            .name("Address"),
    );
    let open = ui.tree.add(
        bar,
        Node::row()
            .height(26.0)
            .padding(Insets::hv(12.0, 0.0))
            .radius(13.0)
            .fill(Token::Ink)
            .press_fill(Swatch::Fade(Token::Ink, 0.85))
            .align(Align::Center)
            .shrink(0.0)
            .button("Open in Copper")
            .tooltip("Move this page into the browser window as a tab (Ctrl+O)"),
    );
    ui.tree.add(
        open,
        Node::text("Open in Copper", 12.0)
            .weight(Weight::Medium)
            .ink(Token::Ground)
            .role(Role::None),
    );
    let slot = ui.tree.add(column, Node::slot().grow(1.0).name("Page"));
    ui.set_slot(slot, Box::new(PageHost::new(page)));
    Nodes {
        back,
        field,
        open,
        slot,
    }
}

impl Little {
    /// The toolkit's handler: queue, and drain on the loop's next turn
    /// (nothing borrowed then).
    fn heard(self: &Rc<Self>, e: Event) {
        if matches!(e, Event::Frame { .. } | Event::FirstFrame { .. }) {
            return;
        }
        self.events.borrow_mut().push_back(e);
        if self.scheduled.replace(true) {
            return;
        }
        let me = Rc::downgrade(self);
        copper_win_rt::spawn_local(async move {
            let Some(l) = me.upgrade() else { return };
            l.scheduled.set(false);
            loop {
                let Some(e) = l.events.borrow_mut().pop_front() else {
                    break;
                };
                l.handle(e);
            }
        });
    }

    fn handle(self: &Rc<Self>, e: Event) {
        let n = self.nodes;
        match e {
            Event::Click(id) if id == n.back => self.page.back(),
            Event::Click(id) if id == n.open => self.to_copper(),
            Event::FieldSubmit(id) if id == n.field => self.go(),
            Event::FieldCancel(id) if id == n.field => {
                let url = self.page.url().unwrap_or_default();
                self.show_address(&url);
                self.page.move_focus(FocusReason::Programmatic);
            }
            Event::Focus(Some(id)) if id == n.field => {
                // Typing: the whole address, selected.
                let url = self.page.url().unwrap_or_default();
                let _ = self
                    .window
                    .with(move |ui| ui.set_field_text(id, &url, true));
            }
            Event::Key { key, mods, .. } => {
                self.key(Chord::new(key, mods));
            }
            Event::CloseRequested => self.close(),
            Event::Closed => self.gone(),
            _ => {}
        }
    }

    /// Little Copper's own keys (the Mac's `Little.key`): Ctrl+Enter or
    /// Ctrl+O moves the page into Copper, Ctrl+W closes, Ctrl+R / F5
    /// reloads, Alt+Left / Alt+Right go back and forward, Ctrl+L types an
    /// address, Ctrl+Shift+C copies it. Everything else is the page's.
    fn key(self: &Rc<Self>, chord: Chord) -> bool {
        let ctrl = Mods {
            ctrl: true,
            shift: false,
            alt: false,
        };
        let is = |key: Key, mods: Mods| chord.key == key && chord.mods == mods;
        if is(Key::Enter, ctrl) || is(Key::Letter('O'), ctrl) {
            self.to_copper();
        } else if is(Key::Letter('W'), ctrl) || is(Key::F(4), ctrl) {
            self.close();
        } else if matches!(keys::command(chord), Some("reload")) {
            self.page.reload(false);
        } else if matches!(keys::command(chord), Some("back")) {
            self.page.back();
        } else if matches!(keys::command(chord), Some("forward")) {
            self.page.forward();
        } else if is(Key::Letter('L'), ctrl) {
            let field = self.nodes.field;
            let _ = self.window.with(move |ui| ui.focus(Some(field)));
        } else if is(
            Key::Letter('C'),
            Mods {
                ctrl: true,
                shift: true,
                alt: false,
            },
        ) {
            let url = self.page.url().unwrap_or_default();
            let _ = self.window.with(move |ui| ui.copy_text(&url));
        } else {
            return false;
        }
        true
    }

    /// The page's keys and what it does: its title on the window, its
    /// address in the bar, its new windows as tabs in the browser window.
    fn listen(self: &Rc<Self>) {
        let me = Rc::downgrade(self);
        self.page.on_accelerator_key(move |k| {
            let Some(l) = me.upgrade() else { return false };
            if !matches!(k.kind, KeyEventKind::KeyDown | KeyEventKind::SystemKeyDown) {
                return false;
            }
            let chord = Chord::new(
                keys::key_of(k.virtual_key),
                Mods {
                    ctrl: k.ctrl,
                    shift: k.shift,
                    alt: k.alt,
                },
            );
            if !l.takes(chord) {
                return false;
            }
            // Never inside WebView2's callback.
            let me = Rc::downgrade(&l);
            copper_win_rt::spawn_local(async move {
                if let Some(l) = me.upgrade() {
                    l.key(chord);
                }
            });
            true
        });
        let mut events = self.page.events();
        let me = Rc::downgrade(self);
        copper_win_rt::spawn_local(async move {
            while let Some(ev) = events.next().await {
                let Some(l) = me.upgrade() else { break };
                if l.moved.get() {
                    break;
                }
                match ev {
                    PageEvent::Title(t) => {
                        let t = t.filter(|t| !t.is_empty());
                        l.window.set_title(t.as_deref().unwrap_or(TITLE));
                    }
                    PageEvent::Url(Some(url)) => l.show_address(&url),
                    PageEvent::NewWindow(req) => {
                        if let (Some(shell), Some(url)) = (
                            l.shell.upgrade(),
                            req.url.filter(|u| !u.is_empty() && u != "about:blank"),
                        ) {
                            shell.open(
                                &url,
                                copper_shell_core::shell::OpenTab {
                                    foreground: true,
                                    space: Some(l.space.clone()),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                    PageEvent::CloseRequested => l.close(),
                    _ => {}
                }
            }
        });
    }

    /// Whether a key pressed in the page is Little Copper's (the same
    /// keys as [`Little::key`]), without running it.
    fn takes(&self, chord: Chord) -> bool {
        let ctrl = |k: Key| {
            chord.key == k
                && chord.mods
                    == Mods {
                        ctrl: true,
                        shift: false,
                        alt: false,
                    }
        };
        ctrl(Key::Enter)
            || ctrl(Key::Letter('O'))
            || ctrl(Key::Letter('W'))
            || ctrl(Key::F(4))
            || ctrl(Key::Letter('L'))
            || (chord.key == Key::Letter('C')
                && chord.mods
                    == Mods {
                        ctrl: true,
                        shift: true,
                        alt: false,
                    })
            || matches!(keys::command(chord), Some("reload" | "back" | "forward"))
    }

    /// The address as the bar shows it while nobody types there.
    fn show_address(&self, url: &str) {
        let field = self.nodes.field;
        let shown = address::pretty_str(url);
        let _ = self.window.with(move |ui| {
            if ui.tree.focused() != Some(field) {
                ui.set_field_text(field, &shown, false);
            }
        });
    }

    /// Enter in the bar: go there (an address, or a search).
    fn go(&self) {
        let field = self.nodes.field;
        let typed = self
            .window
            .with(move |ui| ui.field_text(field).unwrap_or_default().trim().to_string())
            .unwrap_or_default();
        let Some(shell) = self.shell.upgrade() else {
            return;
        };
        if let Some(url) = shell.destination(&typed) {
            self.page.load(&url);
            self.show_address(&url);
            self.page.move_focus(FocusReason::Programmatic);
        }
    }

    /// "Open in Copper": the page, as it is, into the browser window as its
    /// tab in front — in the space it was opened for.
    fn to_copper(self: &Rc<Self>) {
        let Some(shell) = self.shell.upgrade() else {
            return;
        };
        if self
            .page
            .url()
            .is_none_or(|u| u.is_empty() || u == "about:blank")
        {
            return;
        }
        self.moved.set(true);
        self.page.on_accelerator_key(|_| false);
        // Out of this window first; the stage attaches it to the browser's.
        let slot = self.nodes.slot;
        let _ = self.window.with(move |ui| ui.remove_slot(slot));
        let space = self.space.clone();
        if shell.browser().space(&space).is_some() && shell.browser().current_space_id() != space {
            shell.switch_space(&space);
        }
        shell.bring_in(self.page.clone(), Some(space), true);
        crate::sys::window::bring_forward(shell.view().chrome().window().hwnd());
        self.close();
    }

    /// Close the window; the page goes with it unless it moved to Copper.
    fn close(&self) {
        let _ = self.window.with(|ui| ui.close());
    }

    /// The window is gone (its slot let the page go): so is the page,
    /// unless it moved.
    fn gone(self: &Rc<Self>) {
        ALL.with(|a| a.borrow_mut().retain(|l| !Rc::ptr_eq(l, self)));
    }
}
