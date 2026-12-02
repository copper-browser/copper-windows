//! The stage: where pages show (`Stage.swift`).
//!
//! Each live page has a pane — its slot, and over it the page's status
//! when the page could not be shown (offline, crashed, refused) with the
//! button that retries. One pane is shown at a time — or, for a split, two
//! or three side by side or stacked, each its share of the room, a gutter
//! between that drags (Mac `Fork/Split.swift`); switching tabs only flips
//! which, so a tab switch costs no navigation and no relayout of the page.
//! Over the panes: the progress line along the top and the hovered link's
//! address at the bottom.

use crate::slot::PageHost;
use copper_core::browser::TabId;
use copper_engine::Backstage;
use copper_engine_webview2::{WebView2Backstage, WebView2Page};
use copper_shell_core::PageStatus;
use copper_shell_core::split;
use copper_win_ui::tokens::motion;
use copper_win_ui::win::Ui;
use copper_win_ui::{
    Abs, Align, Cursor, Dir, Insets, Justify, Node, NodeId, Prop, Role, Swatch, TextAlign, Token,
    Trim, Weight,
};
use std::collections::HashMap;

use super::glyph;

/// The status's button when the shell names none.
const TRY_AGAIN: &str = "Try Again";

/// One page's place on the stage.
struct Pane {
    page: WebView2Page,
    /// Lent to the engine's backstage (an agent works in it): the slot
    /// hosts the page only while the pane is shown.
    lent: bool,
    pane: NodeId,
    slot: NodeId,
    status: NodeId,
    symbol: NodeId,
    title: NodeId,
    detail: NodeId,
    button: NodeId,
    button_text: NodeId,
    /// "Details", and the engine's words it folds away.
    more: NodeId,
    more_text: NodeId,
}

/// The stage's nodes.
pub struct Stage {
    pub stage: NodeId,
    progress: NodeId,
    /// Bumped by every change of load: a pending fade checks it.
    progress_ticket: u64,
    hover: NodeId,
    hover_text: NodeId,
    panes: HashMap<TabId, Pane>,
    /// Status to show for a tab, kept until its pane exists.
    statuses: HashMap<TabId, PageStatus>,
    shown: Option<TabId>,
    /// The split on the stage around `shown`, if there is one.
    split: Option<split::Layout>,
    /// The gutters between the split's panes (made as needed, two at most).
    dividers: Vec<NodeId>,
    /// Where a row carried over the page would land (`SplitDrop`).
    preview: NodeId,
    loading: bool,
}

/// What a click on the stage means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The status's button (Reload, Try Again).
    StatusButton(TabId),
    /// The status's Details: show or fold the engine's words.
    StatusMore(TabId),
}

const PROGRESS_HEIGHT: f32 = 2.0;
/// The hovered link's address: in from the foot and the side, and at most
/// this wide.
const HOVER_INSET: f32 = 8.0;
const HOVER_WIDEST: f32 = 560.0;

pub fn build(ui: &mut Ui, parent: NodeId) -> Stage {
    let stage = ui.tree.add(
        parent,
        Node::stack()
            .grow(1.0)
            .fill(Token::Ground)
            .clip()
            .role(Role::Pane)
            .name("Page"),
    );
    let progress = ui.tree.add(
        stage,
        Node::new()
            .absolute(Abs {
                left: Some(0.0),
                top: Some(0.0),
                right: Some(0.0),
                bottom: None,
            })
            .height(PROGRESS_HEIGHT)
            .fill(Token::Accent)
            .layer()
            .opacity(0.0)
            .role(Role::None),
    );
    // The hovered link's address (a Linux / Windows addition: the Mac has
    // none): 8 in from the foot and the side, 12 muted on the ground,
    // 9 × 3 in, corners 7, a hairline and a small shadow; cut in the
    // middle so the host and the end of the path both show; never in the
    // pointer's way.
    let hover = ui.tree.add(
        stage,
        Node::row()
            .absolute(Abs {
                left: Some(HOVER_INSET),
                top: None,
                right: None,
                bottom: Some(HOVER_INSET),
            })
            .max_width(HOVER_WIDEST)
            .padding(Insets::hv(9.0, 3.0))
            .align(Align::Center)
            .radius(7.0)
            .fill(Token::Ground)
            .stroke(Token::Hairline, 1.0)
            .shadow(copper_win_ui::tokens::Shadow::new(0.10, 3.0, 2.0))
            .layer()
            .inert()
            .hidden(true)
            .role(Role::ToolTip),
    );
    let hover_text = ui.tree.add(
        hover,
        Node::text("", 12.0)
            .ink(Token::Muted)
            .trim(Trim::Middle)
            .shrink(1.0)
            .role(Role::None),
    );
    // A row carried over the page: the place its pane would take, lit.
    let preview = ui.tree.add(
        stage,
        Node::new()
            .absolute(Abs::FILL)
            .radius(9.0)
            .fill(Swatch::Fade(Token::Accent, 0.18))
            .stroke(Token::Accent, 2.0)
            .layer()
            .inert()
            .hidden(true)
            .role(Role::None),
    );
    Stage {
        stage,
        preview,
        progress,
        progress_ticket: 0,
        hover,
        hover_text,
        panes: HashMap::new(),
        statuses: HashMap::new(),
        shown: None,
        split: None,
        dividers: Vec::new(),
        loading: false,
    }
}

impl Stage {
    /// What clicking `id` means, if it is the stage's.
    pub fn hit(&self, id: NodeId) -> Option<Hit> {
        self.panes.iter().find_map(|(t, p)| {
            if p.button == id {
                Some(Hit::StatusButton(t.clone()))
            } else if p.more == id {
                Some(Hit::StatusMore(t.clone()))
            } else {
                None
            }
        })
    }

    /// Show or fold `tab`'s status Details.
    pub fn toggle_more(&mut self, ui: &mut Ui, tab: &TabId) {
        if let Some(p) = self.panes.get(tab) {
            let folded = ui.tree.get(p.more_text).is_none_or(|n| n.style.hidden);
            ui.tree.set_hidden(p.more_text, !folded);
        }
    }

    /// The slot node showing `tab`'s page.
    pub fn slot_of(&self, tab: &TabId) -> Option<NodeId> {
        self.panes.get(tab).map(|p| p.slot)
    }

    /// The tab on stage.
    pub fn shown(&self) -> Option<&TabId> {
        self.shown.as_ref()
    }

    /// Every tab with a pane on screen: the split's, or the one shown.
    fn on_stage(&self) -> Vec<TabId> {
        match &self.split {
            Some(l) => l.tabs.clone(),
            None => self.shown.iter().cloned().collect(),
        }
    }

    /// The split on the stage.
    pub fn split(&self) -> Option<&split::Layout> {
        self.split.as_ref()
    }

    /// The gutters, for the drag that pulls them.
    pub fn dividers(&self) -> &[NodeId] {
        &self.dividers
    }

    /// The tab whose pane is under window point `x`, `y` (DIPs), while a
    /// split is on the stage.
    pub fn pane_at(&self, ui: &Ui, x: f32, y: f32) -> Option<TabId> {
        let l = self.split.as_ref()?;
        l.tabs.iter().find_map(|t| {
            let r = ui.tree.window_rect(self.panes.get(t)?.pane);
            (x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).then(|| t.clone())
        })
    }

    /// The pointer at window point `p` (DIPs) with a row in the hand:
    /// `None` off the page; over it, the edge its pane would take there
    /// (`None` in the middle, or with the split full).
    pub fn drop_zone(&self, ui: &Ui, p: copper_win_ui::Point) -> Option<Option<split::Edge>> {
        let r = ui.tree.window_rect(self.stage);
        let frame = split::Rect {
            x: f64::from(r.x),
            y: f64::from(r.y),
            w: f64::from(r.w),
            h: f64::from(r.h),
        };
        if !frame.contains(f64::from(p.x), f64::from(p.y)) || self.shown.is_none() {
            return None;
        }
        let (count, stacked) = self
            .split
            .as_ref()
            .map_or((1, false), |l| (l.tabs.len(), l.stacked));
        Some(split::zone(
            f64::from(p.x),
            f64::from(p.y),
            frame,
            count,
            stacked,
        ))
    }

    /// Light the place a pane dropped at `edge` would take (`None`: none).
    pub fn show_drop(&mut self, ui: &mut Ui, edge: Option<split::Edge>) {
        let Some(edge) = edge else {
            ui.tree.set_hidden(self.preview, true);
            return;
        };
        let r = ui.tree.window_rect(self.stage);
        let count = self.split.as_ref().map_or(1, |l| l.tabs.len());
        let place = split::place(edge, f64::from(r.w), f64::from(r.h), count);
        const IN: f32 = 6.0;
        ui.tree.edit(self.preview, |n| {
            n.style.absolute = Some(Abs {
                left: Some(place.x as f32 + IN),
                top: Some(place.y as f32 + IN),
                right: None,
                bottom: None,
            });
            n.style.width = copper_win_ui::Dim::Px((place.w as f32 - 2.0 * IN).max(0.0));
            n.style.height = copper_win_ui::Dim::Px((place.h as f32 - 2.0 * IN).max(0.0));
        });
        ui.tree.reorder(self.preview, usize::MAX);
        ui.tree.set_hidden(self.preview, false);
    }

    /// A divider being pulled: the panes take these shares now (kept on
    /// the tabs when it is let go).
    pub fn set_shares(&mut self, ui: &mut Ui, shares: Vec<f64>) {
        if let Some(l) = self.split.as_mut()
            && l.shares.len() == shares.len()
        {
            l.shares = shares;
            self.lay_out(ui);
        }
    }

    /// The split's span along its axis, gutters taken out, and where it
    /// starts (window DIPs).
    pub fn split_span(&self, ui: &Ui) -> Option<(f64, f64)> {
        let l = self.split.as_ref()?;
        let first = self.panes.get(l.tabs.first()?)?;
        let start = ui.tree.window_rect(first.pane);
        let mut span = 0.0;
        for t in &l.tabs {
            let r = ui.tree.window_rect(self.panes.get(t)?.pane);
            span += f64::from(if l.stacked { r.h } else { r.w });
        }
        let at = f64::from(if l.stacked { start.y } else { start.x });
        Some((at, span))
    }

    /// Lay the panes out: the split's in its order, each its share, a
    /// gutter between; or each pane over the whole stage.
    fn lay_out(&mut self, ui: &mut Ui) {
        let Some(l) = self.split.clone() else {
            ui.tree.edit(self.stage, |n| {
                n.style.dir = Dir::Stack;
                n.look.fill = Token::Ground.into();
            });
            for p in self.panes.values() {
                ui.tree.edit(p.pane, |n| {
                    n.style.absolute = Some(Abs::FILL);
                    n.style.grow = 0.0;
                    n.style.min_w = 0.0;
                    n.style.min_h = 0.0;
                });
            }
            for d in &self.dividers {
                ui.tree.set_hidden(*d, true);
            }
            return;
        };
        let stacked = l.stacked;
        // The gutters show what is round the page, not the page's ground.
        ui.tree.edit(self.stage, |n| {
            n.style.dir = if stacked { Dir::Column } else { Dir::Row };
            n.look.fill = Swatch::Clear;
        });
        while self.dividers.len() + 1 < l.tabs.len() {
            let d = ui.tree.add(
                self.stage,
                Node::new()
                    .hover_fill(Swatch::Fade(Token::Accent, 0.35))
                    .hit()
                    .layer()
                    .tooltip("Drag to resize · double-click to even out")
                    .role(Role::None),
            );
            self.dividers.push(d);
        }
        let mut at = 0;
        for (i, t) in l.tabs.iter().enumerate() {
            if i > 0 {
                let d = self.dividers[i - 1];
                ui.tree.reorder(d, at);
                ui.tree.set_hidden(d, false);
                let g = split::GUTTER as f32;
                ui.tree.edit(d, |n| {
                    n.cursor = if stacked {
                        Cursor::ResizeNs
                    } else {
                        Cursor::ResizeEw
                    };
                    n.style.width = if stacked {
                        copper_win_ui::Dim::Auto
                    } else {
                        copper_win_ui::Dim::Px(g)
                    };
                    n.style.height = if stacked {
                        copper_win_ui::Dim::Px(g)
                    } else {
                        copper_win_ui::Dim::Auto
                    };
                });
                at += 1;
            }
            if let Some(p) = self.panes.get(t) {
                ui.tree.reorder(p.pane, at);
                let share = l.shares[i] as f32;
                ui.tree.edit(p.pane, |n| {
                    n.style.absolute = None;
                    n.style.grow = share;
                    n.style.min_w = if stacked { 0.0 } else { split::LEAST as f32 };
                    n.style.min_h = if stacked {
                        split::LEAST_TALL as f32
                    } else {
                        0.0
                    };
                });
                at += 1;
            }
        }
        for d in self.dividers.iter().skip(l.tabs.len().saturating_sub(1)) {
            ui.tree.set_hidden(*d, true);
        }
    }

    /// Give `tab`'s page a pane (hidden until shown).
    pub fn add_page(&mut self, ui: &mut Ui, tab: &TabId, page: WebView2Page) {
        if self.panes.contains_key(tab) {
            return;
        }
        // The shell may show a tab before its page exists: then the pane
        // comes up shown.
        let shown = self.on_stage().contains(tab);
        let pane = ui.tree.insert(
            self.stage,
            0,
            Node::stack().absolute(Abs::FILL).hidden(!shown),
        );
        let slot = ui
            .tree
            .add(pane, Node::slot().absolute(Abs::FILL).name("Page"));
        // `Stage.swift`'s `Trouble`: the sentence, centred on the page's
        // ground, and a quiet button under it. (Linux adds a title line;
        // the shell's title is the sentence here, its detail a second line.)
        let status = ui.tree.add(
            pane,
            Node::column()
                .absolute(Abs::FILL)
                .fill(Token::Ground)
                .align(Align::Center)
                .justify(Justify::Center)
                .padding(Insets::all(32.0))
                .gap(10.0)
                .layer()
                .hidden(true)
                .role(Role::Group),
        );
        // Mac (copper-browser/Copper#181): a symbol, which site, why in
        // one line, a bordered Try Again with its key, Details on request.
        let symbol = ui.tree.add(
            status,
            Node::glyph(glyph::TRIANGLE, 28.0, 40.0)
                .ink(Token::Muted)
                .role(Role::None),
        );
        let title = ui.tree.add(
            status,
            Node::text("", 17.0)
                .weight(Weight::Semibold)
                .ink(Token::Ink)
                .text_align(TextAlign::Center)
                .max_width(520.0),
        );
        let detail = ui.tree.add(
            status,
            Node::text("", 13.0)
                .trim(Trim::Wrap)
                .ink(Token::Muted)
                .text_align(TextAlign::Center)
                .max_width(520.0),
        );
        let button = ui.tree.add(
            status,
            Node::row()
                .height(28.0)
                .padding(Insets::hv(14.0, 0.0))
                .gap(8.0)
                .radius(14.0)
                .fill(Token::Ground)
                .stroke(Token::Hairline, 1.0)
                .hover_fill(Token::Hover)
                .align(Align::Center)
                .button(TRY_AGAIN),
        );
        let button_text = ui.tree.add(
            button,
            Node::text(TRY_AGAIN, 13.0).ink(Token::Ink).role(Role::None),
        );
        ui.tree.add(
            button,
            Node::text(
                &crate::keys::shortcut("reload").unwrap_or_else(|| "Ctrl+R".into()),
                13.0,
            )
            .ink(Token::Muted)
            .role(Role::None),
        );
        let more = ui.tree.add(
            status,
            Node::row()
                .height(24.0)
                .gap(4.0)
                .align(Align::Center)
                .button("Details"),
        );
        ui.tree.add(
            more,
            Node::glyph(glyph::CHEVRON, 9.0, 10.0)
                .ink(Token::Muted)
                .role(Role::None),
        );
        ui.tree.add(
            more,
            Node::text("Details", 12.0)
                .ink(Token::Muted)
                .role(Role::None),
        );
        let more_text = ui.tree.add(
            status,
            Node::text("", 11.5)
                .trim(Trim::Wrap)
                .ink(Token::Muted)
                .text_align(TextAlign::Center)
                .max_width(420.0)
                .hidden(true),
        );
        ui.set_slot(slot, Box::new(PageHost::new(page.clone())));
        let p = Pane {
            page,
            lent: false,
            pane,
            slot,
            status,
            symbol,
            title,
            detail,
            button,
            button_text,
            more,
            more_text,
        };
        if let Some(s) = self.statuses.get(tab) {
            fill_status(ui, &p, Some(s));
        }
        if shown {
            ui.tree.set_hidden(pane, false);
        }
        self.panes.insert(tab.clone(), p);
        if self.split.is_some() {
            self.lay_out(ui);
        }
    }

    /// The page went away: its pane with it.
    pub fn remove_page(&mut self, ui: &mut Ui, tab: &TabId) {
        self.statuses.remove(tab);
        if let Some(p) = self.panes.remove(tab) {
            ui.remove_slot(p.slot);
            ui.tree.remove(p.pane);
        }
    }

    /// Show `tab`'s pane (`None`: an empty stage). A page lent to the
    /// backstage comes onto the pane while it is shown and goes back when
    /// it is not (`copper_engine::Backstage::hand_off`).
    ///
    /// With `split`, its other panes show beside `tab`'s.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        tab: Option<&TabId>,
        split: Option<split::Layout>,
        backstage: &WebView2Backstage,
    ) {
        let split = split.filter(|l| tab.is_some_and(|t| l.tabs.contains(t)));
        if self.shown.as_ref() == tab && self.split == split {
            return;
        }
        let before = self.on_stage();
        let after: Vec<TabId> = match &split {
            Some(l) => l.tabs.clone(),
            None => tab.iter().map(|t| (*t).clone()).collect(),
        };
        for old in before.iter().filter(|t| !after.contains(t)) {
            if let Some(p) = self.panes.get(old) {
                ui.tree.set_hidden(p.pane, true);
                if p.lent {
                    // Detached, the page goes back to the backstage.
                    ui.remove_slot(p.slot);
                }
            }
        }
        for t in after.iter().filter(|t| !before.contains(t)) {
            if let Some(p) = self.panes.get(t) {
                if p.lent {
                    backstage.hand_off(&p.page);
                    ui.set_slot(p.slot, Box::new(PageHost::new(p.page.clone())));
                }
                ui.tree.set_hidden(p.pane, false);
            }
        }
        let moved = self.shown.as_ref() != tab;
        self.shown = tab.cloned();
        self.split = split;
        self.lay_out(ui);
        if moved {
            self.set_hover(ui, None);
            crate::cover::shown(ui, tab);
        }
    }

    /// Take `tab`'s page off its (hidden) pane so the backstage can hold
    /// it. `false` if there is no such pane; a shown page stays where it
    /// is.
    pub fn lend(&mut self, ui: &mut Ui, tab: &TabId) -> bool {
        let shown = self.on_stage().contains(tab);
        let Some(p) = self.panes.get_mut(tab) else {
            return false;
        };
        if !p.lent && !shown {
            ui.remove_slot(p.slot);
        }
        p.lent = true;
        true
    }

    /// The backstage let `tab`'s page go: back onto its pane.
    pub fn take_back(&mut self, ui: &mut Ui, tab: &TabId) {
        let shown = self.on_stage().contains(tab);
        let Some(p) = self.panes.get_mut(tab) else {
            return;
        };
        if !p.lent {
            return;
        }
        p.lent = false;
        if !shown {
            ui.set_slot(p.slot, Box::new(PageHost::new(p.page.clone())));
        }
    }

    /// Show (or clear) a tab's status over its page.
    pub fn set_status(&mut self, ui: &mut Ui, tab: &TabId, status: Option<PageStatus>) {
        if let Some(p) = self.panes.get(tab) {
            fill_status(ui, p, status.as_ref());
        }
        match status {
            Some(s) => {
                self.statuses.insert(tab.clone(), s);
            }
            None => {
                self.statuses.remove(tab);
            }
        }
    }

    /// The line along the top: how far the shown page has come (a Linux /
    /// Windows addition). It starts at 0.08, runs to the end when the load
    /// is done and goes 220 ms later — unless another load began.
    /// Returns a ticket to [`Stage::progress_done`] after that wait.
    pub fn set_progress(&mut self, ui: &mut Ui, loading: bool, fraction: f64) -> Option<u64> {
        let w = ui.tree.get(self.stage).map_or(0.0, |n| n.frame.w);
        let f = fraction.clamp(0.0, 1.0) as f32;
        let mut ticket = None;
        if loading {
            // A new load cancels the fade still waiting.
            self.progress_ticket += 1;
            if !self.loading {
                ui.tree.set_prop(self.progress, Prop::X, -w);
                ui.tree.set_prop(self.progress, Prop::Opacity, 1.0);
            }
            // A little shows at once, so a slow start still says "coming".
            let shown = f.clamp(0.08, 1.0);
            ui.tree
                .animate(self.progress, Prop::X, -(1.0 - shown) * w, motion::QUICK);
        } else if self.loading {
            self.progress_ticket += 1;
            ui.tree.animate(self.progress, Prop::X, 0.0, motion::QUICK);
            ticket = Some(self.progress_ticket);
        }
        self.loading = loading;
        ticket
    }

    /// The wait after a finished load is over: the line goes, if no load
    /// began since.
    pub fn progress_done(&mut self, ui: &mut Ui, ticket: u64) {
        if ticket == self.progress_ticket && !self.loading {
            ui.tree
                .animate(self.progress, Prop::Opacity, 0.0, motion::QUICK);
        }
    }

    /// The hovered link's address at the foot of the page.
    pub fn set_hover(&mut self, ui: &mut Ui, url: Option<&str>) {
        match url.filter(|u| !u.is_empty()) {
            Some(u) => {
                ui.tree.set_text(self.hover_text, u);
                ui.tree.set_hidden(self.hover, false);
            }
            None => ui.tree.set_hidden(self.hover, true),
        }
    }
}

fn fill_status(ui: &mut Ui, p: &Pane, s: Option<&PageStatus>) {
    match s {
        Some(s) => {
            let symbol = if s.offline {
                glyph::WIFI
            } else {
                glyph::TRIANGLE
            };
            ui.tree.set_text(p.symbol, &symbol.to_string());
            ui.tree.set_text(p.title, &s.title);
            ui.tree.set_text(p.detail, &s.description);
            ui.tree.set_hidden(p.detail, s.description.is_empty());
            ui.tree
                .set_text(p.more_text, s.detail.as_deref().unwrap_or_default());
            ui.tree.set_hidden(p.more, s.detail.is_none());
            ui.tree.set_hidden(p.more_text, true);
            let label = if s.button.is_empty() {
                TRY_AGAIN
            } else {
                &s.button
            };
            ui.tree.set_text(p.button_text, label);
            let label = label.to_string();
            ui.tree.edit(p.button, |n| n.a11y.name = label);
            ui.tree.set_hidden(p.button, false);
            if ui.tree.get(p.status).is_some_and(|n| n.style.hidden) {
                // In with `Motion.quick`.
                ui.tree.set_prop(p.status, Prop::Opacity, 0.0);
                ui.tree.animate(p.status, Prop::Opacity, 1.0, motion::QUICK);
            }
            ui.tree.set_hidden(p.status, false);
            ui.tree.set_hidden(p.slot, true);
        }
        None => {
            ui.tree.set_hidden(p.status, true);
            ui.tree.set_hidden(p.slot, false);
        }
    }
}
