//! The column down the left (`Side.swift`): the head (the column door,
//! back / forward / reload), the address, the favourites, the space's rows
//! with the live one on a sliding pill, and the foot (doors, the space
//! chips, a new space).
//!
//! Rows are keyed by tab: a refresh updates the rows that changed, adds
//! and removes the rest and puts them in order, so a long column costs
//! what its changes do.

use super::build::{door, fill_mark, mark, pin_light, tip};
use super::doors;
use super::glyph;
use super::images::Images;
use super::model::{Model, Nav, SpaceView};
use crate::palette::symbols;
use crate::platform::Icon;
use copper_core::browser::TabId;
use copper_shell_core::TabView;
use copper_shell_core::folders::{self, FolderRow};
use copper_shell_core::live_folders::{LiveFolder, LiveItem};
use copper_shell_core::sidedrop::{self, Kind, Line, Target};
use copper_win_ui::drawer::Drawer;
use copper_win_ui::spring::Motion;
use copper_win_ui::tokens::{metrics, motion, side};
use copper_win_ui::win::Ui;
use copper_win_ui::{
    Align, Insets, Justify, Node, NodeId, Point, Prop, Role, Swatch, TextAlign, Token, Trim, Weight,
};
use std::collections::HashMap;
use std::rc::Rc;

/// What a click in the column means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    Fold,
    Back,
    Forward,
    Reload,
    Address,
    NewTab,
    Tab(TabId),
    Close(TabId),
    Settings,
    Bookmarks,
    Canvas,
    /// A chip: another space's switches to it, the current one's opens
    /// its page.
    Space(String),
    NewSpace,
    /// The header's name: the space menu.
    SpaceMenu,
    /// The header's mark: Settings › Spaces.
    SpaceMark,
    /// A folder's line: open it or shut it.
    Folder(String),
    /// A live folder's line: open it or shut it.
    Live(String),
    /// A pull request in live folder `.0`: open it.
    LiveItem(String, String),
    /// Why live folder `.0` is empty: the fix (a token, a refresh).
    LiveNote(String),
    /// Restart to Update.
    Update,
}

/// The copper of a live folder's dot (`DriveStyle.accent`).
const COPPER: copper_win_ui::Color = copper_win_ui::Color::rgb(0.78, 0.45, 0.24);
/// A shared folder that isn't syncing (`Palette.danger`).
const DANGER: copper_win_ui::Color = copper_win_ui::Color::rgb(0.86, 0.26, 0.22);

/// One tab's row (`Side.swift` 596–668): the mark, a private tab's
/// `eye.slash`, the title, and at the end one 15-square place shared by the
/// close cross (while hovered), the loading ring, and the speaker.
struct Row {
    node: NodeId,
    mark: NodeId,
    shy: NodeId,
    label: NodeId,
    close: NodeId,
    ring: NodeId,
    audio: NodeId,
    drawn: Drawn,
    /// How many folders in it sits (`Folders.step` each).
    depth: usize,
}

/// A folder's line (`GroupHead`): its node and what it shows.
struct Head {
    node: NodeId,
    drawn: FolderRow,
    /// Shared: whether it is syncing badly, and how it is doing.
    shared: Option<(bool, String)>,
}

/// One step in per folder (`Folders.step`).
const FOLDER_STEP: f32 = 20.0;

/// What a row last drew, to redraw only what changed.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    label: String,
    icon: Option<usize>,
    live: bool,
    loading: bool,
    audio: bool,
    crashed: bool,
    private: bool,
    lit: bool,
}

impl Drawn {
    fn of(t: &TabView<Icon>) -> Drawn {
        Drawn {
            label: t.label.clone(),
            icon: t.favicon.as_ref().map(|i| Rc::as_ptr(i) as usize),
            live: t.live,
            loading: t.loading,
            audio: t.audio,
            crashed: t.crashed,
            private: t.private,
            lit: t.lit,
        }
    }
}

/// The column's nodes and what they show.
pub struct Column {
    pub side: NodeId,
    pub address: NodeId,
    /// The downloads door inside the address (the Downloads panel draws
    /// what it shows).
    pub downloads: doors::DownloadsDoor,
    /// Above the foot: the mini player and What's New
    /// (`crate::miniplayer`, `crate::whatsnew`).
    pub cards: NodeId,
    address_text: NodeId,
    back: NodeId,
    forward: NodeId,
    reload: NodeId,
    reload_glyph: NodeId,
    pins_box: NodeId,
    pins_drawn: Vec<(TabId, Drawn)>,
    scroll: NodeId,
    list: NodeId,
    pill: NodeId,
    pill_placed: bool,
    /// Where the pill was put last (list DIPs).
    pill_y: f32,
    header: NodeId,
    header_name: NodeId,
    header_mark: NodeId,
    header_count: NodeId,
    header_drawn: Option<SpaceView>,
    divider: NodeId,
    new_tab: NodeId,
    /// Restart to Update, above the foot, once a new Copper is ready.
    update: NodeId,
    /// The folders opening or shutting, by their line's key.
    folds: Vec<(String, Drawer)>,
    /// The tab the pill was last put under.
    pill_tab: Option<TabId>,
    /// The ring round a row another is let go onto (a folder of the two).
    onto: NodeId,
    /// The live folders at the foot of Saved: what they last drew, and
    /// their lines in order.
    live_drawn: Option<(Vec<LiveFolder>, bool)>,
    live_lines: Vec<NodeId>,
    /// The chips' window (clipped) and the row that slides in it.
    chips: NodeId,
    chips_row: NodeId,
    chips_drawn: Vec<SpaceView>,
    /// The chips on show, by space, in order.
    chip_nodes: Vec<(String, NodeId)>,
    /// How far the row is slid left (DIPs, at least 0).
    chips_slide: f32,
    /// The soft edges, shown while the chips overflow.
    /// The hovered chip's name above it.
    bubble: NodeId,
    bubble_text: NodeId,
    /// The space whose name the bubble shows.
    named: Option<String>,
    /// The chip being dragged: its space, where it started, how far the
    /// pointer has gone.
    held: Option<Held>,
    /// The space the rows were last drawn for, to slide on a switch.
    band_space: Option<String>,
    rows: HashMap<TabId, Row>,
    /// Folder lines, by block and folder (`saved:<id>`, `today:<id>`).
    heads: HashMap<String, Head>,
    /// The lines on show, in order: in Saved, the node, what it is (its
    /// frame read when a row is dragged).
    lines: Vec<(bool, NodeId, Line)>,
    /// Where a dragged row will land ([`super::drag`]).
    marker: NodeId,
    /// A dragged row's place at the end of the favourites.
    pin_ghost: Option<NodeId>,
    /// Every pointer target in the column and what it means.
    targets: HashMap<NodeId, Hit>,
    nav: Nav,
}

/// The rows' scroll: the space's name, then the rows. The header keeps
/// the rows' rhythm (`GroupedRows.row`).
const HEADER: f32 = side::ROW;
/// The header's mark door: 24 square, 6 round, 6 before the name.
const HEADER_MARK: f32 = 24.0;
const HEADER_MARK_RADIUS: f32 = 6.0;
const HEADER_MARK_GAP: f32 = 6.0;
/// The mark drawn in it.
const HEADER_GLYPH: f32 = 16.0;
/// The count and the ellipsis: 11, the ellipsis in a 16 frame, 10 apart.
const HEADER_SMALL: f32 = 11.0;
const HEADER_MORE: f32 = 16.0;
const HEADER_GAP: f32 = 10.0;
/// A chip's mark (`SpaceGlyph(size: 17, bare: true)`).
const CHIP_GLYPH: f32 = 17.0;
/// One chip's step along the row (`SpaceStrip.step`).
const CHIP_STEP: f32 = side::CHIP + side::CHIP_GAP;
/// How far a press moves before it is a drag (`DragGesture`'s 5).
pub const DRAG_FROM: f32 = 5.0;
/// The soft edges' bands (one DIP each: 8% of the chips' window).
/// The name bubble: 11pt medium, 8 × 4 in a capsule, centred 16 above
/// the chip's top.
const BUBBLE_HEIGHT: f32 = 22.0;
const BUBBLE_ABOVE: f32 = 16.0;
/// The space switch's slide (`SpaceSlide.curve`: 0.22 s on
/// (0.2, 0.9, 0.3, 1)), how far the band starts off to one side.
const SLIDE: copper_win_ui::Motion = copper_win_ui::Motion::Curve {
    curve: copper_win_ui::spring::Bezier::new(0.2, 0.9, 0.3, 1.0),
    seconds: 0.22,
};

/// A chip being dragged (`SpaceStrip.dragging/from/travel`).
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: String,
    pub from: usize,
    pub travel: f32,
}
/// The plus at the foot.
const PLUS_GLYPH: f32 = 15.0;
/// A resting chip's mark, and the second copy that lifts it to
/// [`side::CHIP_HOVER`] under the pointer (the two compose).
const CHIP_LIFT: f32 = 1.0 - (1.0 - side::CHIP_HOVER) / (1.0 - side::CHIP_RESTING);
/// The drop line's thickness.
const MARKER: f32 = 2.0;
/// The divider: a hairline with room above and below.
const DIVIDER: f32 = 1.0 + 2.0 * side::DIVIDER_PAD;

/// Build the column into `parent`.
pub fn build(ui: &mut Ui, parent: NodeId) -> Column {
    let mut targets = HashMap::new();
    let side_n = ui.tree.add(
        parent,
        Node::column()
            .width(metrics::SIDE)
            .shrink(0.0)
            .layer()
            // The band slides in from beside the column on a space switch:
            // never over the page.
            .clip()
            .role(Role::Pane)
            .name("Tabs"),
    );

    // The head: the column door at the left (Windows has no lights there),
    // back / forward / reload at the far end. Empty space drags the window.
    let head = ui.tree.add(
        side_n,
        Node::row()
            .height(side::HEAD)
            .shrink(0.0)
            .padding(Insets::new(8.0, 0.0, 6.0, 0.0))
            .gap(side::HELM_GAP)
            .align(Align::Center)
            .drag(),
    );
    let (fold, _) = door(
        ui,
        head,
        glyph::SIDEBAR,
        side::HEAD_DOOR,
        side::HEAD_GLYPH,
        "Hide sidebar",
        &tip("Hide sidebar", "toggle-sidebar"),
    );
    targets.insert(fold, Hit::Fold);
    ui.tree.add(head, Node::new().grow(1.0));
    let (back, _) = door(
        ui,
        head,
        glyph::BACK,
        side::HELM_DOOR,
        side::HEAD_GLYPH,
        "Back",
        &tip("Back", "back"),
    );
    let (forward, _) = door(
        ui,
        head,
        glyph::FORWARD,
        side::HELM_DOOR,
        side::HEAD_GLYPH,
        "Forward",
        &tip("Forward", "forward"),
    );
    let (reload, reload_glyph) = door(
        ui,
        head,
        glyph::RELOAD,
        side::HELM_DOOR,
        side::HEAD_GLYPH,
        "Reload",
        &tip("Reload", "reload"),
    );
    targets.insert(back, Hit::Back);
    targets.insert(forward, Hit::Forward);
    targets.insert(reload, Hit::Reload);

    // The address: a button showing the host; clicking it opens the card
    // to edit the address (`SideAddress`).
    let bar = ui.tree.add(
        side_n,
        Node::row().shrink(0.0).padding(Insets::new(
            side::INSET,
            0.0,
            side::INSET,
            side::ADDRESS_BELOW,
        )),
    );
    let address = ui.tree.add(
        bar,
        Node::row()
            .height(side::ADDRESS_HEIGHT)
            .grow(1.0)
            .shrink(1.0)
            .radius(side::ADDRESS_RADIUS)
            .fill(Token::Square)
            .hover_fill(Token::ColumnHover)
            .padding(Insets::new(
                side::ADDRESS_LEADING,
                0.0,
                side::ADDRESS_TRAILING,
                0.0,
            ))
            .align(Align::Center)
            .button("Address")
            .tooltip(&address_tip(false)),
    );
    // The words give way to the downloads door (a long address would push
    // it out of sight), ending in an ellipsis.
    let address_text = ui.tree.add(
        address,
        Node::text(PLACEHOLDER, side::ADDRESS_TEXT)
            .ink(Token::ColumnFaint)
            .trim(Trim::Middle)
            .grow(1.0)
            .shrink(1.0)
            .role(Role::None),
    );
    let downloads = doors::column_downloads(ui, address);
    targets.insert(address, Hit::Address);

    // The favourites: a grid, only while there are any.
    let pins_box = ui.tree.add(
        side_n,
        Node::column()
            .shrink(0.0)
            .padding(Insets::new(side::INSET, 0.0, side::INSET, side::PINS_BELOW))
            .gap(side::PIN_GAP)
            .hidden(true)
            .role(Role::List)
            .name("Favourites"),
    );

    // The space's rows, in one scroll. It shrinks to the room the column
    // has: a scroll measures as tall as all its rows, and without
    // shrinking a long list pushed the column (and the whole body under
    // the strip — page, stage, Agent sidebar) taller than the window.
    let scroll = ui.tree.add(
        side_n,
        Node::scroll()
            .grow(1.0)
            .shrink(1.0)
            .name("Open tabs")
            .role(Role::List),
    );
    // The pill is a layer of its own (it glides), beneath the rows' layer:
    // a layer composes over its parent's painted content, so inside the
    // list it would cover the row it marks.
    let pill = ui.tree.add(
        scroll,
        Node::new()
            .absolute(copper_win_ui::Abs {
                left: Some(side::INSET),
                top: Some(side::SCROLL_TOP),
                right: Some(side::INSET),
                bottom: None,
            })
            .height(side::ROW)
            .fill(Token::Pill)
            .radius(side::ROW_RADIUS)
            // A one-point ring and a soft lift (`Side.swift` 711–716).
            .stroke(Token::Rim, 1.0)
            .shadow(copper_win_ui::tokens::Shadow::new(
                1.0,
                side::PILL_SHADOW_RADIUS,
                side::PILL_SHADOW_Y,
            ))
            .shadow_ink(Token::Lift)
            .layer()
            .opacity(0.0),
    );
    let list = ui.tree.add(
        scroll,
        Node::column()
            .padding(Insets::new(
                side::INSET,
                side::SCROLL_TOP,
                side::INSET,
                side::SCROLL_BOTTOM,
            ))
            .gap(side::GAP)
            .layer(),
    );
    // Where a dragged row will land: over the rows, so a layer after them.
    let marker = ui.tree.add(
        scroll,
        Node::new()
            .absolute(copper_win_ui::Abs {
                left: Some(side::INSET),
                top: Some(0.0),
                right: Some(side::INSET),
                bottom: None,
            })
            .height(MARKER)
            .radius(MARKER / 2.0)
            .fill(Swatch::Fade(Token::ColumnInk, 0.85))
            .layer()
            .hidden(true)
            .role(Role::None),
    );
    // Onto a row: the row lit and ringed in the column's ink, as a folder
    // lit for a drop (`SavedDropMark`), a little outside the row.
    let onto = ui.tree.add(
        scroll,
        Node::new()
            .absolute(copper_win_ui::Abs {
                left: Some(side::INSET - 3.0),
                top: Some(0.0),
                right: Some(side::INSET - 3.0),
                bottom: None,
            })
            .height(side::ROW + 6.0)
            .radius(side::ROW_RADIUS + 2.0)
            .fill(Swatch::Fade(Token::ColumnHover, 0.6))
            .stroke(Swatch::Fade(Token::ColumnInk, 0.85), 1.5)
            .layer()
            .hidden(true)
            .role(Role::None),
    );
    // The header (`SpaceHeader`): the space's mark, its own door to
    // Settings › Spaces; the rest of the row is the space menu, with the
    // tab count and an ellipsis under the pointer.
    let header = ui.tree.add(
        list,
        Node::row()
            .height(HEADER)
            .shrink(0.0)
            .padding(Insets::new(
                side::ROW_INSET - 4.0,
                0.0,
                side::ROW_TRAILING,
                0.0,
            ))
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button("Space"),
    );
    let header_mark = ui.tree.add(
        header,
        Node::stack()
            .size(HEADER_MARK, HEADER_MARK)
            .shrink(0.0)
            .radius(HEADER_MARK_RADIUS)
            .hover_fill(Token::ColumnHover)
            .align(Align::Center)
            .justify(Justify::Center)
            .button("Customize space"),
    );
    targets.insert(header_mark, Hit::SpaceMark);
    ui.tree
        .add(header, Node::new().width(HEADER_MARK_GAP).shrink(0.0));
    let header_name = ui.tree.add(
        header,
        Node::text("", side::SPACE_NAME)
            .weight(Weight::Semibold)
            .ink(Token::ColumnMuted)
            .shrink(1.0)
            .role(Role::None),
    );
    ui.tree
        .add(header, Node::new().grow(1.0).min_width(HEADER_GAP + 4.0));
    let header_count = ui.tree.add(
        header,
        Node::text("", HEADER_SMALL)
            .ink(Token::ColumnFaint)
            .shrink(0.0)
            .reveal()
            .role(Role::None),
    );
    ui.tree
        .add(header, Node::new().width(HEADER_GAP).shrink(0.0));
    ui.tree.add(
        header,
        Node::glyph(glyph::MORE, HEADER_SMALL, HEADER_MORE)
            .weight(Weight::Semibold)
            .ink(Token::ColumnMuted)
            .shrink(0.0)
            .reveal()
            .role(Role::None),
    );
    targets.insert(header, Hit::SpaceMenu);
    let divider = ui.tree.add(
        list,
        Node::column()
            .height(DIVIDER)
            .shrink(0.0)
            .padding(Insets::new(
                side::ROW_INSET,
                side::DIVIDER_PAD,
                side::ROW_INSET,
                side::DIVIDER_PAD,
            ))
            .hidden(true),
    );
    crate::clear::seam(ui, divider);
    crate::tidy::seam(ui, divider);
    let new_tab = ui.tree.add(
        list,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(side::ROW_INSET, 0.0, side::ROW_TRAILING, 0.0))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button("New Tab")
            .tooltip(&tip("New Tab", "new-tab"))
            .opacity(side::QUIET_REST),
    );
    ui.tree.add(
        new_tab,
        Node::glyph(glyph::PLUS, side::QUIET_GLYPH, side::MARK)
            .ink(Token::ColumnMuted)
            .role(Role::None),
    );
    ui.tree.add(
        new_tab,
        Node::text("New Tab", side::TITLE_SIZE)
            .ink(Token::ColumnMuted)
            .grow(1.0)
            .role(Role::None),
    );
    targets.insert(new_tab, Hit::NewTab);

    // The cards above the foot: the mini player, What's New.
    let cards = ui.tree.add(
        side_n,
        Node::column()
            .shrink(0.0)
            .gap(6.0)
            .padding(Insets::new(side::INSET, 6.0, side::INSET, 0.0))
            .hidden(true),
    );
    crate::miniplayer::mount(ui, cards);
    // A new Copper, downloaded and waiting (Mac `Fork/UpdatePill.swift`).
    let update = ui.tree.add(
        cards,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(side::ROW_INSET, 0.0, side::ROW_TRAILING, 0.0))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .fill(Token::Pill)
            .hover_fill(Token::ColumnHover)
            .stroke(Token::Rim, 1.0)
            .button("Restart to Update")
            .hidden(true),
    );
    ui.tree.add(
        update,
        Node::glyph(glyph::UPDATE, side::QUIET_GLYPH, side::MARK)
            .ink(Token::Accent)
            .role(Role::None),
    );
    ui.tree.add(
        update,
        Node::text("Restart to Update", side::TITLE_SIZE)
            .weight(Weight::Semibold)
            .ink(Token::ColumnInk)
            .grow(1.0)
            .role(Role::None),
    );
    targets.insert(update, Hit::Update);

    // The foot: the doors, the space chips, a new space.
    let foot = ui.tree.add(
        side_n,
        Node::row()
            .shrink(0.0)
            .padding(Insets::new(
                side::FOOT_PAD_H,
                side::FOOT_PAD_TOP,
                side::FOOT_PAD_H,
                side::FOOT_PAD_BOTTOM,
            ))
            .gap(2.0)
            .align(Align::Center),
    );
    for (g, name, command, hit) in [
        (glyph::SETTINGS, "Settings", "settings", Hit::Settings),
        (
            glyph::BOOKMARKS,
            "Bookmarks",
            "bookmarks-door",
            Hit::Bookmarks,
        ),
    ] {
        let (d, _) = door(
            ui,
            foot,
            g,
            side::FOOT_DOOR,
            side::FOOT_GLYPH,
            name,
            &tip(name, command),
        );
        targets.insert(d, hit);
    }
    targets.insert(crate::canvas::door::mount(ui, foot), Hit::Canvas);
    ui.tree.add(foot, Node::new().grow(1.0).min_width(4.0));
    // The chips scroll sideways rather than shrink: the row is clipped and
    // slid so the current one stays in view.
    let chips = ui.tree.add(
        foot,
        Node::row()
            .shrink(1.0)
            .clip()
            .align(Align::Center)
            .role(Role::List)
            .name("Spaces"),
    );
    let chips_row = ui.tree.add(
        chips,
        Node::row()
            .shrink(0.0)
            .gap(side::CHIP_GAP)
            .padding(Insets::hv(0.0, 1.0))
            .align(Align::Center)
            .layer(),
    );
    ui.tree.add(foot, Node::new().grow(1.0).min_width(4.0));
    let (plus, _) = door(
        ui,
        foot,
        glyph::PLUS,
        side::FOOT_DOOR,
        PLUS_GLYPH,
        "New Space",
        "New Space \u{2014} right-click for New Canvas",
    );
    targets.insert(plus, Hit::NewSpace);

    // The hovered chip's name, at once, above it (`SpaceStrip.label`): a
    // row as wide as the column, so the capsule can be centred on any x.
    let bubble = ui.tree.add(
        side_n,
        Node::row()
            .absolute(copper_win_ui::Abs {
                left: Some(0.0),
                top: Some(0.0),
                right: Some(0.0),
                bottom: None,
            })
            .height(BUBBLE_HEIGHT)
            .justify(Justify::Center)
            .align(Align::Center)
            .layer()
            .opacity(0.0)
            .role(Role::None),
    );
    let bubble_pill = ui.tree.add(
        bubble,
        Node::row()
            .height(BUBBLE_HEIGHT)
            .padding(Insets::hv(8.0, 0.0))
            .align(Align::Center)
            .radius(BUBBLE_HEIGHT / 2.0)
            .fill(Token::Pill)
            .shadow(copper_win_ui::tokens::Shadow::new(0.18, 6.0, 2.0))
            .role(Role::None),
    );
    let bubble_text = ui.tree.add(
        bubble_pill,
        Node::text("", 11.0)
            .weight(Weight::Medium)
            .ink(Token::ColumnInk)
            .role(Role::None),
    );

    Column {
        side: side_n,
        address,
        downloads,
        cards,
        address_text,
        back,
        forward,
        reload,
        reload_glyph,
        pins_box,
        pins_drawn: Vec::new(),
        scroll,
        list,
        pill,
        pill_placed: false,
        pill_y: -1.0,
        header,
        header_name,
        header_mark,
        header_count,
        header_drawn: None,
        divider,
        new_tab,
        update,
        folds: Vec::new(),
        pill_tab: None,
        onto,
        live_drawn: None,
        live_lines: Vec::new(),
        chips,
        chips_row,
        chips_drawn: Vec::new(),
        chip_nodes: Vec::new(),
        chips_slide: 0.0,
        bubble,
        bubble_text,
        named: None,
        held: None,
        band_space: None,
        rows: HashMap::new(),
        heads: HashMap::new(),
        lines: Vec::new(),
        marker,
        pin_ghost: None,
        targets,
        nav: Nav::default(),
    }
}

/// The address field's words when there is no page (`Side.swift` 886).
pub const PLACEHOLDER: &str = "Search or Enter URL\u{2026}";

impl Column {
    /// What clicking `id` means, if it is the column's.
    pub fn hit(&self, id: NodeId) -> Option<Hit> {
        self.targets.get(&id).cloned()
    }

    /// The favourite `id` is, if it is one.
    pub fn pin_at(&self, id: NodeId) -> Option<TabId> {
        match self.targets.get(&id) {
            Some(Hit::Tab(t)) if self.pins_drawn.iter().any(|(p, _)| p == t) => Some(t.clone()),
            _ => None,
        }
    }

    /// Where favourite `tab` is drawn (window DIPs), while it is.
    pub fn pin_rect(&self, ui: &Ui, tab: &TabId) -> Option<copper_win_ui::Rect> {
        let node = self
            .targets
            .iter()
            .find(|(n, h)| matches!(h, Hit::Tab(t) if t == tab) && self.pin_at(**n).is_some())?
            .0;
        Some(ui.tree.window_rect(*node))
    }

    /// The tab a row node (or anything in it) belongs to.
    pub fn tab_at(&self, ui: &Ui, id: NodeId) -> Option<TabId> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if let Some(Hit::Tab(t) | Hit::Close(t)) = self.targets.get(&c) {
                return Some(t.clone());
            }
            cur = ui.tree.parent(c);
        }
        None
    }

    fn sync_update(&self, ui: &mut Ui, version: Option<&str>) {
        ui.tree.set_hidden(self.update, version.is_none());
        if let Some(v) = version {
            let tip = format!("Copper {v} is ready. Your tabs come back after the restart.");
            if ui.tree.get(self.update).and_then(|n| n.tooltip.as_ref()) != Some(&tip) {
                ui.tree.edit(self.update, |n| n.tooltip = Some(tip));
            }
        }
        self.sync_cards(ui);
    }

    /// The cards' room above the foot takes space only with a card in it.
    pub fn sync_cards(&self, ui: &mut Ui) {
        let any = ui
            .tree
            .children(self.cards)
            .iter()
            .any(|c| ui.tree.get(*c).is_some_and(|n| !n.style.hidden));
        ui.tree.set_hidden(self.cards, !any);
    }

    /// Draw `m`.
    pub fn sync(&mut self, ui: &mut Ui, images: &mut Images, m: &Model) {
        self.sync_nav(ui, m.nav);
        self.sync_address(ui, &m.host, m.insecure);
        self.sync_pins(ui, images, &m.visible.pins);
        self.slide_band(ui, m);
        self.sync_header(ui, &m.space);
        crate::clear::sync_seam(ui, self.divider, m.clearable);
        crate::tidy::sync_seam(ui, self.divider, m.tidyable, m.tidy_busy);
        self.sync_live(ui, &m.live, m.live_refreshing);
        self.sync_rows(
            ui,
            images,
            &m.visible.saved,
            &m.visible.today,
            &m.groups,
            &m.shared,
        );
        self.sync_update(ui, m.update.as_deref());
        self.sync_chips(ui, &m.spaces);
        crate::miniplayer::sync(ui, images, m.player.as_ref());
    }

    /// The live folders (`LiveFolderBlock`), at the foot of Saved: each a
    /// line like a folder's (its own glyph, the unread count while shut)
    /// and, open, a note saying why it is empty or its pull requests
    /// stepped in under it, a copper dot on those changed since you opened
    /// them. Drawn again whole when anything in them changes: they are few.
    fn sync_live(&mut self, ui: &mut Ui, live: &[LiveFolder], refreshing: bool) {
        let drawn = (live.to_vec(), refreshing);
        if self.live_drawn.as_ref() == Some(&drawn) {
            return;
        }
        for n in std::mem::take(&mut self.live_lines) {
            self.forget_targets(ui, n);
            ui.tree.remove(n);
        }
        let list = self.list;
        for f in live {
            let head = live_head(ui, list, f, refreshing);
            self.targets.insert(head, Hit::Live(f.id.clone()));
            self.live_lines.push(head);
            if f.collapsed {
                continue;
            }
            if let Some((words, g, danger)) = live_note(f) {
                let ink = if danger {
                    Swatch::Fixed(DANGER)
                } else {
                    Swatch::Token(Token::ColumnMuted)
                };
                let n = live_line(ui, list, g, ink, words, Swatch::Token(Token::ColumnMuted));
                self.targets.insert(n, Hit::LiveNote(f.id.clone()));
                self.live_lines.push(n);
            }
            for item in &f.items {
                let n = live_item(ui, list, item, f.unread(item));
                self.targets
                    .insert(n, Hit::LiveItem(f.id.clone(), item.url.clone()));
                self.live_lines.push(n);
            }
        }
        self.live_drawn = Some(drawn);
    }

    /// Another space: its name and rows come in from the side the space
    /// sits on (`SpaceSlide`: from the right for a space after this one),
    /// over 0.22 s on Arc's curve, inside the column's edges. The ground,
    /// the head and the foot stay where they are.
    fn slide_band(&mut self, ui: &mut Ui, m: &Model) {
        let to = m.space.id.clone();
        let Some(from) = self.band_space.replace(to.clone()) else {
            return;
        };
        if from == to {
            return;
        }
        let at = |id: &str| m.spaces.iter().position(|s| s.id == id);
        let way = match (at(&from), at(&to)) {
            (Some(a), Some(b)) if b < a => -1.0,
            _ => 1.0,
        };
        let width = ui.tree.window_rect(self.side).w.max(metrics::SIDE);
        // Each space's rows start from the top, as the Mac's column does
        // (its scroll is the space's own); the live row is brought into
        // view after, if it is further down.
        ui.tree.scroll(self.scroll, |s| s.scroll_to(0.0, false));
        self.pill_y = -1.0;
        ui.tree.set_prop(self.scroll, Prop::X, way * width);
        ui.tree.animate(self.scroll, Prop::X, 0.0, SLIDE);
    }

    /// Back, forward, reload / stop.
    pub fn sync_nav(&mut self, ui: &mut Ui, nav: Nav) {
        if nav == self.nav {
            return;
        }
        self.nav = nav;
        for (id, on) in [
            (self.back, nav.back),
            (self.forward, nav.forward),
            (self.reload, nav.page),
        ] {
            ui.tree.edit(id, |n| {
                n.flags.disabled = !on;
                n.transform.opacity = if on { 1.0 } else { 0.3 };
            });
        }
        let (g, name) = if nav.loading {
            (glyph::STOP, tip("Stop", "escape"))
        } else {
            (glyph::RELOAD, tip("Reload", "reload"))
        };
        ui.tree.set_text(self.reload_glyph, &g.to_string());
        ui.tree.edit(self.reload, |n| n.tooltip = Some(name));
    }

    fn sync_address(&mut self, ui: &mut Ui, host: &str, insecure: bool) {
        // Mac `SideAddress.Host`: an http page says "Not secure" under the
        // pointer (here, the address's tooltip leads with it).
        let tip = address_tip(insecure);
        if ui
            .tree
            .get(self.address)
            .is_some_and(|n| n.tooltip.as_deref() != Some(&tip))
        {
            ui.tree.edit(self.address, |n| {
                n.a11y.help = tip.clone();
                n.tooltip = Some(tip);
            });
        }
        let (text, ink) = if host.is_empty() {
            (PLACEHOLDER, Swatch::Token(Token::ColumnFaint))
        } else {
            (host, Swatch::Fade(Token::ColumnInk, side::ADDRESS_INK))
        };
        let same = ui
            .tree
            .get(self.address_text)
            .is_some_and(|n| n.a11y.name == text && n.look.ink == ink);
        if !same {
            ui.tree.set_text(self.address_text, text);
            ui.tree.repaint(self.address_text, |n| n.look.ink = ink);
        }
    }

    fn sync_header(&mut self, ui: &mut Ui, space: &SpaceView) {
        if self.header_drawn.as_ref() == Some(space) {
            return;
        }
        let title = symbols::title(space.icon.as_deref(), &space.title);
        ui.tree.set_text(self.header_name, &title);
        ui.tree
            .set_text(self.header_count, &symbols::tabs(space.count));
        ui.tree.edit(self.header, |n| {
            n.a11y.name = title.clone();
            n.tooltip = Some(format!("{title} \u{2014} click for the space menu"));
        });
        ui.tree.edit(self.header_mark, |n| {
            n.a11y.name = format!("Customize {title}\u{2026}");
            n.tooltip = Some(format!("Customize {title}\u{2026}"));
        });
        ui.tree.clear_children(self.header_mark);
        space_mark(
            ui,
            self.header_mark,
            space,
            HEADER_GLYPH,
            Swatch::Token(Token::ColumnMuted),
            1.0,
        );
        self.header_drawn = Some(space.clone());
    }

    /// Where the space menu opens from the header: under its name.
    pub fn header_menu_point(&self, ui: &Ui) -> Point {
        let r = ui.tree.window_rect(self.header_name);
        Point::new(r.x, ui.tree.window_rect(self.header).bottom())
    }

    /// The spaces door `id` is part of (a chip, the header, its mark, the
    /// plus), for a right-click.
    /// What `id`, or the nearest line it is inside, means.
    pub fn hit_up(&self, ui: &Ui, id: NodeId) -> Option<Hit> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if let Some(h) = self.targets.get(&c) {
                return Some(h.clone());
            }
            cur = ui.tree.parent(c);
        }
        None
    }

    pub fn space_hit(&self, ui: &Ui, id: NodeId) -> Option<Hit> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            match self.targets.get(&c) {
                Some(h @ (Hit::Space(_) | Hit::SpaceMenu | Hit::SpaceMark | Hit::NewSpace)) => {
                    return Some(h.clone());
                }
                Some(_) => return None,
                None => cur = ui.tree.parent(c),
            }
        }
        None
    }

    fn sync_pins(&mut self, ui: &mut Ui, images: &mut Images, pins: &[TabView<Icon>]) {
        let drawn: Vec<(TabId, Drawn)> =
            pins.iter().map(|t| (t.id.clone(), Drawn::of(t))).collect();
        if drawn == self.pins_drawn {
            return;
        }
        for c in ui.tree.children(self.pins_box).to_vec() {
            self.forget_targets(ui, c);
        }
        ui.tree.clear_children(self.pins_box);
        ui.tree.set_hidden(self.pins_box, pins.is_empty());
        let cols = side::pin_columns(metrics::SIDE);
        let w = side::pin_width(metrics::SIDE);
        let h = side::pin_height(w);
        for chunk in pins.chunks(cols) {
            let line = ui.tree.add(self.pins_box, Node::row().gap(side::PIN_GAP));
            for t in chunk {
                let new = t.lit && !t.live;
                let name = if new {
                    format!("{}, new", t.label)
                } else {
                    t.label.clone()
                };
                let mut pin = Node::stack()
                    .size(w, h)
                    .shrink(0.0)
                    .radius(side::pin_radius(w, h))
                    .fill(Token::Square)
                    .hover_fill(Token::ColumnHover)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .button(&name)
                    .selected(t.live);
                // A Calendar pin's card says more than its name would.
                if !copper_shell_core::calendar::peeks(&t.url) {
                    pin = pin.tooltip(&t.label);
                }
                if t.live {
                    pin = pin
                        .selected_fill(Token::Pill)
                        .stroke(Token::Rim, 1.0)
                        .shadow(copper_win_ui::tokens::Shadow::new(
                            1.0,
                            side::PIN_SHADOW_RADIUS,
                            side::PIN_SHADOW_Y,
                        ))
                        .shadow_ink(Token::Lift);
                }
                let p = ui.tree.add(line, pin);
                let icon = super::build::icon_id(ui, images, t.favicon.as_ref());
                mark(ui, p, icon, side::pin_mark(h));
                pin_light(ui, p, new, 5.0);
                self.targets.insert(p, Hit::Tab(t.id.clone()));
            }
        }
        self.pins_drawn = drawn;
    }

    fn forget_targets(&mut self, ui: &Ui, root: NodeId) {
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            self.targets.remove(&n);
            stack.extend_from_slice(ui.tree.children(n));
        }
    }

    /// The rows: keep, update, add, remove, then order them and move the
    /// pill to the live one.
    fn sync_rows(
        &mut self,
        ui: &mut Ui,
        images: &mut Images,
        saved: &[TabView<Icon>],
        today: &[TabView<Icon>],
        groups: &[copper_core::groups::TabGroup],
        shared: &HashMap<String, (bool, String)>,
    ) {
        // Folders on the move (`Drawer`): the list is put back whole, brought
        // up to date, and those still moving, or clicked just now, carry on
        // from how far out they are.
        let mut folding: Vec<(String, f32)> = Vec::new();
        for (key, d) in std::mem::take(&mut self.folds) {
            if d.moving(&ui.tree) {
                folding.push((key, d.out(&ui.tree)));
            }
            d.dissolve(&mut ui.tree);
        }
        let shut = |id: &str| {
            groups
                .iter()
                .find(|g| g.id.eq_ignore_ascii_case(id))
                .map(|g| g.collapsed)
        };
        for (key, h) in &self.heads {
            if let FolderRow::Head { id, collapsed, .. } = &h.drawn
                && shut(id).is_some_and(|now| now != *collapsed)
                && !folding.iter().any(|(k, _)| k == key)
            {
                folding.push((key.clone(), if *collapsed { 0.0 } else { f32::MAX }));
            }
        }
        // Of two, one inside the other, the outer moves: the inner is done.
        let name = |key: &str| {
            let id = key.split_once(':').map_or(key, |(_, id)| id);
            groups.iter().find(|g| g.id == id).map(|g| g.name.clone())
        };
        let names: Vec<String> = folding.iter().filter_map(|(k, _)| name(k)).collect();
        folding.retain(|(k, _)| {
            name(k).is_some_and(|n| !names.iter().any(|outer| folders::below(&n, outer)))
        });
        // One that is shutting keeps its rows until it is shut.
        let is_shutting = |id: &str| {
            shut(id) == Some(true) && folding.iter().any(|(k, _)| k.ends_with(&format!(":{id}")))
        };
        let laid: Vec<copper_core::groups::TabGroup> = groups
            .iter()
            .cloned()
            .map(|mut g| {
                g.collapsed &= !is_shutting(&g.id);
                g
            })
            .collect();
        let wanted: Vec<&TabView<Icon>> = saved.iter().chain(today.iter()).collect();
        // Gone.
        let gone: Vec<TabId> = self
            .rows
            .keys()
            .filter(|id| !wanted.iter().any(|t| &t.id == *id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(r) = self.rows.remove(&id) {
                self.forget_targets(ui, r.node);
                ui.tree.remove(r.node);
            }
        }
        // New and changed.
        for t in &wanted {
            let d = Drawn::of(t);
            match self.rows.get_mut(&t.id) {
                Some(r) if r.drawn == d => {}
                Some(r) => {
                    let icon = super::build::icon_id(ui, images, t.favicon.as_ref());
                    update_row(ui, r, &d, icon);
                    r.drawn = d;
                }
                None => {
                    let icon = super::build::icon_id(ui, images, t.favicon.as_ref());
                    let r = new_row(ui, self.list, t, icon);
                    self.targets.insert(r.node, Hit::Tab(t.id.clone()));
                    self.targets.insert(r.close, Hit::Close(t.id.clone()));
                    self.rows.insert(t.id.clone(), r);
                }
            }
        }
        // Each block as folders and rows (`FolderTree.plan`).
        let plan = |rows: &[TabView<Icon>]| {
            let filed: Vec<Option<&str>> = rows.iter().map(|t| t.group.as_deref()).collect();
            let mut lines = folders::plan(&filed, &laid);
            for line in &mut lines {
                if let FolderRow::Head { id, collapsed, .. } = line {
                    *collapsed |= is_shutting(id);
                }
            }
            lines
        };
        let blocks = [("saved", saved, plan(saved)), ("today", today, plan(today))];
        // Folder lines: made, redrawn when they change, dropped when gone.
        let mut wanted_heads: Vec<String> = Vec::new();
        for (block, _, lines) in &blocks {
            for line in lines {
                if let FolderRow::Head { id, .. } = line {
                    let key = format!("{block}:{id}");
                    let mark = shared.get(&id.to_ascii_uppercase()).cloned();
                    if self
                        .heads
                        .get(&key)
                        .is_some_and(|h| &h.drawn != line || h.shared != mark)
                    {
                        let h = self.heads.remove(&key).expect("present");
                        self.forget_targets(ui, h.node);
                        ui.tree.remove(h.node);
                    }
                    if !self.heads.contains_key(&key) {
                        let node = new_head(ui, self.list, line, mark.as_ref());
                        self.targets.insert(node, Hit::Folder(id.clone()));
                        self.heads.insert(
                            key.clone(),
                            Head {
                                node,
                                drawn: line.clone(),
                                shared: mark,
                            },
                        );
                    }
                    wanted_heads.push(key);
                }
            }
        }
        let stale: Vec<String> = self
            .heads
            .keys()
            .filter(|k| !wanted_heads.contains(k))
            .cloned()
            .collect();
        for k in stale {
            if let Some(h) = self.heads.remove(&k) {
                self.forget_targets(ui, h.node);
                ui.tree.remove(h.node);
            }
        }
        // Order: header, saved, divider, new tab, today — each block's lines
        // as its plan has them; rows inside a shut folder after, hidden.
        let mut order: Vec<NodeId> = Vec::with_capacity(wanted.len() + wanted_heads.len() + 3);
        let header = ui.tree.parent(self.header_name).unwrap_or(self.header_name);
        order.push(header);
        let mut shown: std::collections::HashSet<TabId> = Default::default();
        // The pill rides under the live row.
        let mut y = HEADER + side::GAP;
        let mut at = None;
        let step = side::ROW + side::GAP;
        self.lines.clear();
        for (bi, (block, rows, lines)) in blocks.iter().enumerate() {
            // The folders open above the line, by depth.
            let mut open: Vec<String> = Vec::new();
            if bi == 1 {
                // The live folders, at the foot of Saved.
                for n in &self.live_lines {
                    order.push(*n);
                    y += step;
                }
                order.push(self.divider);
                order.push(self.new_tab);
                if !today.is_empty() {
                    y += crate::clear::seam_height(ui, self.divider) + side::GAP;
                }
                y += step; // New tab.
            }
            for line in lines {
                match line {
                    FolderRow::Head {
                        id,
                        depth,
                        collapsed,
                        ..
                    } => {
                        open.truncate(*depth);
                        if let Some(h) = self.heads.get(&format!("{block}:{id}")) {
                            order.push(h.node);
                            self.lines.push((
                                bi == 0,
                                h.node,
                                line_of(
                                    Kind::Folder {
                                        id: id.clone(),
                                        collapsed: *collapsed,
                                    },
                                    *depth,
                                    open.last().cloned(),
                                ),
                            ));
                        }
                        open.push(id.clone());
                    }
                    FolderRow::Tab { index, depth } => {
                        let t = &rows[*index];
                        let Some(r) = self.rows.get_mut(&t.id) else {
                            continue;
                        };
                        if r.depth != *depth {
                            r.depth = *depth;
                            let left = side::ROW_INSET + *depth as f32 * FOLDER_STEP;
                            ui.tree.edit(r.node, |n| n.style.padding.left = left);
                        }
                        ui.tree.set_hidden(r.node, false);
                        order.push(r.node);
                        let group = depth.checked_sub(1).and_then(|d| open.get(d)).cloned();
                        self.lines.push((
                            bi == 0,
                            r.node,
                            line_of(Kind::Tab(t.id.clone()), *depth, group),
                        ));
                        shown.insert(t.id.clone());
                        if t.live {
                            at = Some(y);
                        }
                    }
                }
                y += step;
            }
        }
        for t in &wanted {
            if !shown.contains(&t.id)
                && let Some(r) = self.rows.get(&t.id)
            {
                ui.tree.set_hidden(r.node, true);
                order.push(r.node);
            }
        }
        if ui.tree.children(self.list) != order.as_slice() {
            for (i, id) in order.iter().enumerate() {
                if ui.tree.children(self.list).get(i) != Some(id) {
                    ui.tree.reorder(*id, i);
                }
            }
        }
        ui.tree.set_hidden(self.divider, today.is_empty());

        let live = wanted.iter().find(|t| t.live).map(|t| t.id.clone());
        let (at, how) = self.fold(ui, folding, at, live.as_ref());
        if let Some(y) = at {
            // A folder opened above the live row moves it, and is no reason
            // to scroll: only another tab is.
            let came = live != self.pill_tab;
            if y != self.pill_y || came {
                self.pill_y = y;
                if came || how != motion::FOLD {
                    self.keep_in_view(ui, y);
                }
            }
            self.pill_tab = live;
        }
        match at {
            Some(y) if self.pill_placed => {
                if how == motion::FOLD {
                    // From a standstill, as the drawers start.
                    let now = ui
                        .tree
                        .get(self.pill)
                        .map_or(y, |n| n.transform.translate.y);
                    ui.tree.set_prop(self.pill, Prop::Y, now);
                }
                ui.tree.animate(self.pill, Prop::Y, y, how);
                ui.tree
                    .animate(self.pill, Prop::Opacity, 1.0, motion::QUICK);
            }
            Some(y) => {
                ui.tree.set_prop(self.pill, Prop::Y, y);
                ui.tree.set_prop(self.pill, Prop::Opacity, 1.0);
                self.pill_placed = true;
            }
            None => {
                ui.tree
                    .animate(self.pill, Prop::Opacity, 0.0, motion::QUICK);
            }
        }
    }

    /// Put the folders in `folding` in drawers, each from how far out it is
    /// (Mac `Fork/FolderFold.swift`). Where the live row will stand once they
    /// are still (`at` is where it is laid out), and how the pill goes there:
    /// with the drawers, while there are any.
    fn fold(
        &mut self,
        ui: &mut Ui,
        folding: Vec<(String, f32)>,
        mut at: Option<f32>,
        live: Option<&TabId>,
    ) -> (Option<f32>, Motion) {
        let live_line = self
            .lines
            .iter()
            .position(|(_, _, l)| matches!(&l.kind, Kind::Tab(t) if Some(t) == live));
        let mut how = motion::GLIDE;
        for (key, from) in folding {
            let Some(head) = self.heads.get(&key) else {
                continue;
            };
            let FolderRow::Head { collapsed, .. } = head.drawn else {
                continue;
            };
            let Some(i) = self.lines.iter().position(|(_, n, _)| *n == head.node) else {
                continue;
            };
            let depth = self.lines[i].2.depth;
            let rows: Vec<NodeId> = self.lines[i + 1..]
                .iter()
                .take_while(|(_, _, l)| l.depth > depth)
                .map(|(_, n, _)| *n)
                .collect();
            let full = Drawer::full(rows.len(), side::ROW, side::GAP);
            if collapsed && let Some(l) = live_line {
                if l > i + rows.len() {
                    at = at.map(|y| y - full);
                } else if l > i {
                    at = None;
                }
            }
            // A folder inside one already in a drawer goes with it: it is
            // not in the list to be put in one of its own.
            if let Some(d) = Drawer::new(
                &mut ui.tree,
                self.list,
                self.lines[i].1,
                rows,
                (side::ROW, side::GAP),
                from.min(full),
                !collapsed,
                motion::FOLD,
            ) {
                how = motion::FOLD;
                self.folds.push((key, d));
            }
        }
        (at, how)
    }

    /// Glide the rows so the live one (at `y` in the list) is in view.
    fn keep_in_view(&self, ui: &mut Ui, y: f32) {
        let pad = side::SCROLL_TOP;
        let view = ui.tree.get(self.scroll).map_or(0.0, |n| n.frame.h);
        if view <= 0.0 {
            return;
        }
        let top = pad + y;
        let off = ui.tree.scroll_offset(self.scroll);
        let to = if top - pad < off {
            top - pad
        } else if top + side::ROW + pad > off + view {
            top + side::ROW + pad - view
        } else {
            return;
        };
        ui.tree.scroll(self.scroll, |s| s.scroll_to(to, true));
    }

    /// The space chips (`SpaceStrip`): rebuilt when the spaces change. One
    /// space still shows its chip — the way to its page. Only an order
    /// changed (a drag) moves the chips that are there, each gliding from
    /// where it was to its new place.
    fn sync_chips(&mut self, ui: &mut Ui, spaces: &[SpaceView]) {
        if spaces == self.chips_drawn.as_slice() {
            return;
        }
        let reordered = spaces.len() == self.chips_drawn.len()
            && spaces.iter().all(|s| self.chips_drawn.contains(s));
        if reordered {
            let before: Vec<String> = self.chip_nodes.iter().map(|(id, _)| id.clone()).collect();
            for (i, s) in spaces.iter().enumerate() {
                let Some(node) = self.chip_node(&s.id) else {
                    continue;
                };
                ui.tree.reorder(node, i);
                let old = before.iter().position(|id| *id == s.id).unwrap_or(i);
                if self.held.as_ref().is_some_and(|h| h.id == s.id) {
                    continue;
                }
                if old != i {
                    // Where it was, as an offset from its new place.
                    let now = ui.tree.get(node).map_or(0.0, |n| n.transform.translate.x);
                    ui.tree
                        .set_prop(node, Prop::X, now + (old as f32 - i as f32) * CHIP_STEP);
                    ui.tree.animate(node, Prop::X, 0.0, motion::SETTLE);
                }
            }
            self.chip_nodes = spaces
                .iter()
                .filter_map(|s| self.chip_node(&s.id).map(|n| (s.id.clone(), n)))
                .collect();
            self.chips_drawn = spaces.to_vec();
            self.place_held(ui);
            self.fade_chips(ui);
            return;
        }
        for c in ui.tree.children(self.chips_row).to_vec() {
            self.forget_targets(ui, c);
        }
        ui.tree.clear_children(self.chips_row);
        self.chip_nodes.clear();
        self.hide_bubble(ui);
        for s in spaces {
            let title = symbols::title(s.icon.as_deref(), &s.title);
            let help = if s.current {
                format!("{title} \u{2014} click to customize")
            } else {
                title.clone()
            };
            let mut chip = Node::stack()
                .size(side::CHIP, side::CHIP)
                .shrink(0.0)
                .radius(side::CHIP_RADIUS)
                .align(Align::Center)
                .justify(Justify::Center)
                .layer()
                .button(&title)
                .tooltip(&help);
            if !s.current {
                chip = chip.hover_fill(Token::ColumnHover);
            }
            let chip = ui.tree.add(self.chips_row, chip);
            ui.tree.edit(chip, |n| n.flags.selected = s.current);
            let ink = Swatch::Token(Token::ColumnInk);
            if s.current {
                space_mark(ui, chip, s, CHIP_GLYPH, ink, 1.0);
            } else {
                // Greyed and thinned at rest (`.saturation(0)`, .42); a
                // second copy, in colour, lifts it under the pointer.
                // Over a grey picture the lift is the colour itself at the
                // hover's opacity; over the same mark it composes to it.
                let lift = if resting_mark(ui, chip, s, ink) {
                    side::CHIP_HOVER
                } else {
                    CHIP_LIFT
                };
                let lift = space_mark(ui, chip, s, CHIP_GLYPH, ink, lift);
                ui.tree.edit(lift, |n| n.flags.reveal = true);
            }
            self.targets.insert(chip, Hit::Space(s.id.clone()));
            self.chip_nodes.push((s.id.clone(), chip));
        }
        // More chips than room: slide the row so the current one is in
        // the middle of what shows, and soften the edges.
        let n = spaces.len() as f32;
        let whole = n * side::CHIP + (n - 1.0).max(0.0) * side::CHIP_GAP;
        let room = chip_room();
        let at = spaces.iter().position(|s| s.current).unwrap_or(0) as f32;
        let centre = at * CHIP_STEP + side::CHIP / 2.0;
        let slide = if whole > room {
            (centre - room / 2.0).clamp(0.0, whole - room)
        } else {
            0.0
        };
        self.slide_chips(ui, slide);
        self.chips_drawn = spaces.to_vec();
    }

    fn chip_node(&self, id: &str) -> Option<NodeId> {
        self.chip_nodes
            .iter()
            .find(|(s, _)| s == id)
            .map(|(_, n)| *n)
    }

    /// Slide the chips' row to `slide` (clamped to the row's overflow).
    fn slide_chips(&mut self, ui: &mut Ui, slide: f32) {
        let n = self.chip_nodes.len().max(self.chips_drawn.len()) as f32;
        let whole = n * side::CHIP + (n - 1.0).max(0.0) * side::CHIP_GAP;
        let most = (whole - chip_room()).max(0.0);
        self.chips_slide = slide.clamp(0.0, most);
        ui.tree.animate(
            self.chips_row,
            Prop::X,
            -self.chips_slide.round(),
            motion::GLIDE,
        );
        self.fade_chips(ui);
    }

    /// The soft edges an overflowing row runs out under (`SpaceStrip.fade`,
    /// a mask clear at each end and whole from 8% in): each chip takes the
    /// mask's mean over the width it shows at — the column's ground is
    /// see-through, so a band of it over the chips would not match.
    fn fade_chips(&self, ui: &mut Ui) {
        let room = chip_room();
        let n = self.chip_nodes.len() as f32;
        let whole = n * side::CHIP + (n - 1.0).max(0.0) * side::CHIP_GAP;
        let overflowing = whole > room + 1.0;
        let soft = room * 0.08;
        let held = self.held.as_ref().map(|h| h.id.as_str());
        for (i, (id, node)) in self.chip_nodes.iter().enumerate() {
            let left = i as f32 * CHIP_STEP - self.chips_slide.round();
            let k = if !overflowing || held == Some(id.as_str()) {
                1.0
            } else {
                const SAMPLES: usize = 8;
                (0..SAMPLES)
                    .map(|j| {
                        let x = left + side::CHIP * (j as f32 + 0.5) / SAMPLES as f32;
                        (x.min(room - x) / soft).clamp(0.0, 1.0)
                    })
                    .sum::<f32>()
                    / SAMPLES as f32
            };
            ui.tree.animate(*node, Prop::Opacity, k, motion::GLIDE);
        }
    }

    /// The wheel over the chips: along the row when it overflows (`true`
    /// if it moved). `lines` is the wheel's notches, positive away from
    /// you (to the left).
    pub fn wheel_chips(&mut self, ui: &mut Ui, lines: f32) -> bool {
        let before = self.chips_slide;
        self.slide_chips(ui, before - lines * CHIP_STEP);
        (self.chips_slide - before).abs() > 0.01
    }

    /// The chips' window (clipped).
    pub fn chips_window(&self) -> NodeId {
        self.chips
    }

    /// Whether `p` (window DIPs) is over the chips' window.
    pub fn over_chips(&self, ui: &Ui, p: Point) -> bool {
        ui.tree.visible_rect(self.chips).contains(p)
    }

    /// The chip under `p` (window DIPs): its index and space.
    pub fn chip_at(&self, ui: &Ui, p: Point) -> Option<(usize, String)> {
        if !self.over_chips(ui, p) {
            return None;
        }
        self.chip_nodes
            .iter()
            .enumerate()
            .find(|(_, (_, n))| ui.tree.window_rect(*n).contains(p))
            .map(|(i, (id, _))| (i, id.clone()))
    }

    /// The pointer is over chip `space` (or none): its name, at once,
    /// above it (`SpaceStrip.label`), never while a chip is held.
    pub fn name_chip(&mut self, ui: &mut Ui, space: Option<&str>) {
        let space = space.filter(|_| self.held.is_none());
        if space == self.named.as_deref() {
            return;
        }
        let Some(id) = space else {
            self.hide_bubble(ui);
            return;
        };
        let (Some(node), Some(s)) = (
            self.chip_node(id),
            self.chips_drawn.iter().find(|s| s.id == id),
        ) else {
            self.hide_bubble(ui);
            return;
        };
        let title = symbols::title(s.icon.as_deref(), &s.title);
        ui.tree.set_text(self.bubble_text, &title);
        let chip = ui.tree.window_rect(node);
        let column = ui.tree.window_rect(self.side);
        let width = column.w;
        // Roughly half the label's width, so it stays in the column.
        let half = title.chars().count().min(28) as f32 * 3.4 + 10.0;
        let mid = chip.x + chip.w / 2.0 - column.x;
        let x = mid.clamp(half, (width - half).max(half)) - width / 2.0;
        let y = chip.y - column.y - BUBBLE_ABOVE - BUBBLE_HEIGHT / 2.0;
        let was = self.named.is_some();
        ui.tree.set_prop(self.bubble, Prop::X, x.round());
        if was {
            ui.tree.set_prop(self.bubble, Prop::Y, y.round());
        } else {
            ui.tree.set_prop(self.bubble, Prop::Y, (y + 3.0).round());
            ui.tree
                .animate(self.bubble, Prop::Y, y.round(), motion::QUICK);
        }
        ui.tree
            .animate(self.bubble, Prop::Opacity, 1.0, motion::QUICK);
        self.named = Some(id.to_string());
    }

    fn hide_bubble(&mut self, ui: &mut Ui) {
        if self.named.take().is_some() {
            ui.tree
                .animate(self.bubble, Prop::Opacity, 0.0, motion::QUICK);
        }
    }

    /// The row (not its cross, not a favourite) under `p`, window DIPs.
    pub fn row_at(&self, ui: &Ui, p: Point) -> Option<TabId> {
        match self.targets.get(&ui.tree.pick(p).target?) {
            Some(Hit::Tab(id)) if self.rows.contains_key(id) => Some(id.clone()),
            _ => None,
        }
    }

    /// The favourite under `p`, window DIPs.
    pub fn pin_under(&self, ui: &Ui, p: Point) -> Option<TabId> {
        self.pin_at(ui.tree.pick(p).target?)
    }

    /// The column as a dragged row sees it, in window DIPs.
    pub fn drop_layout(&self, ui: &Ui) -> sidedrop::Layout {
        let new_tab = ui.tree.window_rect(self.new_tab);
        let mut layout = sidedrop::Layout {
            pins: ui.tree.window_rect(self.scroll).y,
            saved_top: ui.tree.window_rect(self.header).bottom(),
            new_tab: (new_tab.y, new_tab.bottom()),
            gap: side::GAP,
            ..Default::default()
        };
        // The rows of a folder still shutting are no place to land.
        let mut shut: Option<usize> = None;
        for (saved, node, line) in &self.lines {
            if shut.is_some_and(|d| line.depth > d) {
                continue;
            }
            shut = matches!(
                line.kind,
                Kind::Folder {
                    collapsed: true,
                    ..
                }
            )
            .then_some(line.depth);
            let r = ui.tree.window_rect(*node);
            let line = Line {
                top: r.y,
                bottom: r.bottom(),
                ..line.clone()
            };
            if *saved {
                layout.saved.push(line);
            } else {
                layout.today.push(line);
            }
        }
        layout
    }

    /// Pick `id`'s row up: it dims where it is.
    pub fn lift(&mut self, ui: &mut Ui, id: &TabId) {
        if let Some(r) = self.rows.get(id) {
            ui.tree.animate(r.node, Prop::Opacity, 0.35, motion::QUICK);
        }
    }

    /// Show where `id`'s row would land: a line, stepped in as the
    /// folder's rows are, or a ghost at the end of the favourites.
    pub fn show_drop(&mut self, ui: &mut Ui, target: Option<&Target>) {
        if target == Some(&Target::Pins) {
            self.show_pin_ghost(ui);
        } else {
            self.hide_pin_ghost(ui);
        }
        let Some(Target::Spot(s)) = target else {
            ui.tree.set_hidden(self.marker, true);
            ui.tree.set_hidden(self.onto, true);
            return;
        };
        // The marker's frame is in the scroll's content, the spot's y in
        // the window's.
        let top = ui.tree.window_rect(self.scroll).y - ui.tree.scroll_offset(self.scroll);
        if let sidedrop::Anchor::Onto(id) = &s.anchor
            && let Some(r) = self.rows.get(id)
        {
            let row = ui.tree.window_rect(r.node);
            ui.tree.edit(self.onto, |n| {
                if let Some(a) = n.style.absolute.as_mut() {
                    a.top = Some(row.y - top - 3.0);
                }
            });
            ui.tree.set_hidden(self.onto, false);
            ui.tree.set_hidden(self.marker, true);
            return;
        }
        ui.tree.set_hidden(self.onto, true);
        let left = side::INSET + s.depth as f32 * FOLDER_STEP;
        ui.tree.edit(self.marker, |n| {
            n.style.absolute = Some(copper_win_ui::Abs {
                left: Some(left),
                top: Some(s.y - top - MARKER / 2.0),
                right: Some(side::INSET),
                bottom: None,
            });
        });
        ui.tree.set_hidden(self.marker, false);
    }

    /// The drag is over: the row back, the line and the ghost gone.
    pub fn end_drag(&mut self, ui: &mut Ui, id: &TabId) {
        if let Some(r) = self.rows.get(id) {
            ui.tree.animate(r.node, Prop::Opacity, 1.0, motion::QUICK);
        }
        ui.tree.set_hidden(self.marker, true);
        ui.tree.set_hidden(self.onto, true);
        self.hide_pin_ghost(ui);
    }

    fn show_pin_ghost(&mut self, ui: &mut Ui) {
        if self.pin_ghost.is_some_and(|g| ui.tree.get(g).is_some()) {
            return;
        }
        let w = side::pin_width(metrics::SIDE);
        let h = side::pin_height(w);
        let last = ui.tree.children(self.pins_box).last().copied();
        let line = match last {
            Some(l) if ui.tree.children(l).len() < side::pin_columns(metrics::SIDE) => l,
            _ => ui.tree.add(self.pins_box, Node::row().gap(side::PIN_GAP)),
        };
        // Ringed as the Mac's `PinDropGhost`, its mark faint.
        let ghost = ui.tree.add(
            line,
            Node::stack()
                .size(w, h)
                .shrink(0.0)
                .radius(side::pin_radius(w, h))
                .fill(Token::ColumnHover)
                .stroke(Swatch::Fade(Token::ColumnInk, 0.5), 1.5)
                .align(Align::Center)
                .justify(Justify::Center)
                .opacity(0.7)
                .role(Role::None),
        );
        mark(ui, ghost, None, side::pin_mark(h));
        ui.tree.set_hidden(self.pins_box, false);
        self.pin_ghost = Some(ghost);
    }

    fn hide_pin_ghost(&mut self, ui: &mut Ui) {
        let Some(ghost) = self.pin_ghost.take() else {
            return;
        };
        // A redraw of the favourites meanwhile took it already.
        if let Some(line) = ui.tree.parent(ghost) {
            ui.tree.remove(ghost);
            if ui.tree.children(line).is_empty() {
                ui.tree.remove(line);
            }
        }
        ui.tree
            .set_hidden(self.pins_box, self.pins_drawn.is_empty());
    }

    /// The chip being dragged, if one is.
    pub fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    /// Pick chip `id` up (it started at `from`).
    pub fn hold_chip(&mut self, ui: &mut Ui, id: &str, from: usize) {
        self.hide_bubble(ui);
        self.held = Some(Held {
            id: id.to_string(),
            from,
            travel: 0.0,
        });
        if let Some(node) = self.chip_node(id) {
            ui.tree.edit(node, |n| {
                n.look.shadow = Some(copper_win_ui::tokens::Shadow::new(0.16, 8.0, 2.0));
            });
        }
    }

    /// The held chip has gone `travel` from where it was picked up: where
    /// it belongs now (`SpaceStrip.reorder`'s target), if not where it is.
    pub fn drag_chip(&mut self, ui: &mut Ui, travel: f32) -> Option<(String, usize)> {
        let h = self.held.as_mut()?;
        h.travel = travel;
        let (id, from) = (h.id.clone(), h.from);
        let here = self.chip_nodes.iter().position(|(s, _)| *s == id)?;
        self.place_held(ui);
        let moved = (travel / CHIP_STEP).round() as isize;
        let last = self.chip_nodes.len().saturating_sub(1) as isize;
        let target = (from as isize + moved).clamp(0, last) as usize;
        (target != here).then_some((id, target))
    }

    /// Let go of the held chip: it settles into its place.
    pub fn drop_chip(&mut self, ui: &mut Ui) -> bool {
        let Some(h) = self.held.take() else {
            return false;
        };
        if let Some(node) = self.chip_node(&h.id) {
            ui.tree.animate(node, Prop::X, 0.0, motion::SETTLE);
            ui.tree.edit(node, |n| n.look.shadow = None);
        }
        true
    }

    /// The held chip under the pointer: offset from its slot by what the
    /// pointer travelled less the slots it has already moved.
    fn place_held(&self, ui: &mut Ui) {
        let Some(h) = &self.held else {
            return;
        };
        let Some(i) = self.chip_nodes.iter().position(|(s, _)| *s == h.id) else {
            return;
        };
        let node = self.chip_nodes[i].1;
        let x = h.travel - (i as f32 - h.from as f32) * CHIP_STEP;
        ui.tree.set_prop(node, Prop::X, x);
    }
}

/// A drawn line, its frame read later.
fn line_of(kind: Kind, depth: usize, group: Option<String>) -> Line {
    Line {
        kind,
        top: 0.0,
        bottom: 0.0,
        depth,
        group,
    }
}

/// How wide the chips' window is: the foot less its padding, its three
/// doors, the plus and the two spacers either side of the chips.
fn chip_room() -> f32 {
    metrics::SIDE - 2.0 * side::FOOT_PAD_H - 4.0 * side::FOOT_DOOR - 3.0 * 2.0 - 2.0 * (4.0 + 2.0)
}

/// A resting chip's mark: an emoji greyed (a picture of it, see
/// `palette::emoji`), thinned to [`side::CHIP_RESTING`]; a symbol or a dot
/// has no colour to take out. `true` when it is the grey picture.
fn resting_mark(ui: &mut Ui, chip: NodeId, space: &SpaceView, ink: Swatch) -> bool {
    if let symbols::Mark::Emoji(e) = symbols::mark(space.icon.as_deref(), &space.title)
        && let Some(id) =
            crate::palette::emoji::grey(ui, &e, CHIP_GLYPH, (CHIP_GLYPH * 0.9).round())
    {
        let holder = ui.tree.add(
            chip,
            Node::stack()
                .absolute(copper_win_ui::Abs::FILL)
                .align(Align::Center)
                .justify(Justify::Center)
                .role(Role::None),
        );
        ui.tree.add(
            holder,
            Node::image(id, CHIP_GLYPH)
                .opacity(side::CHIP_RESTING)
                .role(Role::None),
        );
        return true;
    }
    space_mark(ui, chip, space, CHIP_GLYPH, ink, side::CHIP_RESTING);
    false
}

/// Draw `space`'s mark (`SpaceGlyph`, bare) into `parent`, `size` square:
/// its emoji, its symbol, or a dot — never a letter. Returns the mark.
fn space_mark(
    ui: &mut Ui,
    parent: NodeId,
    space: &SpaceView,
    size: f32,
    ink: Swatch,
    opacity: f32,
) -> NodeId {
    let node = match symbols::mark(space.icon.as_deref(), &space.title) {
        symbols::Mark::Emoji(e) => Node::text(&e, (size * 0.9).round())
            .text_align(TextAlign::Center)
            .size(size, size),
        symbols::Mark::Symbol(g) => Node::glyph(g, (size * 0.78).round(), size)
            .weight(Weight::Semibold)
            .ink(ink),
        symbols::Mark::Dot => {
            let d = size * 0.42;
            Node::new().size(d, d).radius(d / 2.0).fill(ink)
        }
    };
    let node = node.opacity(opacity).role(Role::None);
    let holder = ui.tree.add(
        parent,
        Node::stack()
            .absolute(copper_win_ui::Abs::FILL)
            .align(Align::Center)
            .justify(Justify::Center)
            .role(Role::None),
    );
    ui.tree.add(holder, node);
    holder
}

/// A new row for `t`, appended to `list` (ordered afterwards).
fn new_row(ui: &mut Ui, list: NodeId, t: &TabView<Icon>, icon: Option<u32>) -> Row {
    let d = Drawn::of(t);
    let node = ui.tree.add(
        list,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(side::ROW_INSET, 0.0, side::ROW_TRAILING, 0.0))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button(&t.label)
            .role(Role::ListItem),
    );
    let m = mark(ui, node, icon, side::MARK);
    // A private tab says so before its title: `eye.slash`, 9, the title's
    // ink at 0.7 (`Side.swift` 614–617).
    let shy = ui.tree.add(
        node,
        Node::glyph(glyph::EYE_SLASH, 9.0, 11.0)
            .ink(Swatch::Fade(Token::ColumnInk, 0.7))
            .hidden(true)
            .role(Role::None),
    );
    let label = ui.tree.add(
        node,
        Node::text(&t.label, side::TITLE_SIZE)
            .ink(Token::ColumnInk)
            .grow(1.0)
            .role(Role::None),
    );
    // The end's one place: the cross over the ring over the speaker.
    let end = ui.tree.add(
        node,
        Node::stack()
            .size(side::CLOSE, side::CLOSE)
            .shrink(0.0)
            .align(Align::Center)
            .justify(Justify::Center),
    );
    let audio = ui.tree.add(
        end,
        Node::glyph(glyph::AUDIO, side::CLOSE_GLYPH, side::CLOSE)
            .ink(Token::ColumnMuted)
            .conceal()
            .hidden(true)
            .role(Role::None),
    );
    // `Ring`: 10 across, 1.4 thick, muted at 0.7, one turn every 0.85 s.
    let ring = ui.tree.add(
        end,
        Node::ring(10.0, 1.4)
            .ink(Swatch::Fade(Token::ColumnMuted, 0.7))
            .conceal()
            .hidden(true)
            .role(Role::None),
    );
    let close = ui.tree.add(
        end,
        Node::stack()
            .size(side::CLOSE, side::CLOSE)
            .shrink(0.0)
            .radius(side::CLOSE / 2.0)
            .fill(Swatch::Fade(Token::ColumnInk, side::CLOSE_FILL))
            .align(Align::Center)
            .justify(Justify::Center)
            .reveal()
            .button("Close tab")
            .tooltip(&tip("Close tab", "close-tab")),
    );
    ui.tree.add(
        close,
        Node::glyph(glyph::CLOSE, side::CLOSE_GLYPH, side::CLOSE)
            .ink(Token::ColumnMuted)
            .role(Role::None),
    );
    let mut r = Row {
        depth: 0,
        node,
        mark: m,
        shy,
        label,
        close,
        ring,
        audio,
        drawn: d.clone(),
    };
    style_row(ui, &mut r, &d);
    r
}

/// Redraw what changed in a row.
/// A folder's line (`GroupHead`): a row like the tabs' — the folder in the
/// mark column, shut solid in its colour or open in outline, then its name
/// in the title's place, semibold; a shut one's count at the end.
fn new_head(
    ui: &mut Ui,
    list: NodeId,
    line: &FolderRow,
    shared: Option<&(bool, String)>,
) -> NodeId {
    let FolderRow::Head {
        label,
        depth,
        count,
        collapsed,
        hue,
        ..
    } = line
    else {
        return list;
    };
    let node = ui.tree.add(
        list,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(
                side::ROW_INSET + *depth as f32 * FOLDER_STEP,
                0.0,
                side::ROW_TRAILING,
                0.0,
            ))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button(label)
            .role(Role::ListItem),
    );
    // `GroupHead.colour`/`paper`: a folder with no colour of its own wears
    // the space's; deeper than the column either way round. Shut, a solid
    // folder in that colour; open, a paper one under its outline.
    let dark = ui.theme().dark;
    let space_hue = ui.theme().space.and_then(|t| t.hue());
    let colour = match hue.map(|h| h as f32).or(space_hue) {
        Some(h) if dark => Swatch::Fixed(copper_win_ui::Color::hsb(h, 0.52, 0.82)),
        Some(h) => Swatch::Fixed(copper_win_ui::Color::hsb(h, 0.82, 0.66)),
        None => Swatch::Token(Token::ColumnMuted),
    };
    let paper = match (dark, hue.map(|h| h as f32).or(space_hue)) {
        (true, h) => copper_win_ui::Color::hsb(h.unwrap_or(0.0), 0.10, 0.90),
        (false, _) => copper_win_ui::Color::WHITE.alpha(0.92),
    };
    let mark = ui.tree.add(
        node,
        Node::stack()
            .width(side::MARK)
            .height(side::MARK)
            .shrink(0.0)
            .role(Role::None),
    );
    if !*collapsed {
        ui.tree.add(
            mark,
            Node::glyph(glyph::FOLDER_FILL, 15.0, side::MARK)
                .ink(Swatch::Fixed(paper))
                .role(Role::None),
        );
    }
    ui.tree.add(
        mark,
        Node::glyph(
            if *collapsed {
                glyph::FOLDER_FILL
            } else {
                glyph::FOLDER
            },
            15.0,
            side::MARK,
        )
        .ink(colour)
        .role(Role::None),
    );
    ui.tree.add(
        node,
        Node::text(label, side::TITLE_SIZE)
            .weight(Weight::Semibold)
            .ink(Token::ColumnInk)
            .shrink(1.0)
            .role(Role::None),
    );
    // Shared (`SharedFolderMark`): two small people beside the name, red
    // with the reason under the pointer when it isn't syncing.
    if let Some((bad, why)) = shared {
        let ink = if *bad {
            Swatch::Fixed(DANGER)
        } else {
            Swatch::Token(Token::ColumnMuted)
        };
        ui.tree.add(
            node,
            Node::glyph(glyph::PEOPLE, 10.0, 14.0)
                .ink(ink)
                .shrink(0.0)
                .role(Role::None),
        );
        let why = why.clone();
        ui.tree.edit(node, |n| n.tooltip = Some(why));
    }
    ui.tree.add(node, Node::new().grow(1.0).role(Role::None));
    if *collapsed && *count > 0 {
        ui.tree.add(
            node,
            Node::text(&count.to_string(), 11.0)
                .ink(Token::ColumnFaint)
                .shrink(0.0)
                .reveal()
                .role(Role::None),
        );
    }
    node
}

/// Why a live folder shows no pull requests, if it says (`LiveFolderView`):
/// the words, the glyph, whether it is a problem.
fn live_note(f: &LiveFolder) -> Option<(&str, char, bool)> {
    if let Some(p) = &f.problem {
        Some((p.as_str(), glyph::WARNING, true))
    } else if f.refreshed.is_some() && f.items.is_empty() {
        Some(("No open pull requests", glyph::CHECK, false))
    } else if f.refreshed.is_none() {
        Some(("Loading\u{2026}", glyph::RELOAD, false))
    } else {
        None
    }
}

/// A live folder's line: the folder's glyph in the space's colour, the
/// name, and at the end a ring while it fills or, shut, how many changed.
fn live_head(ui: &mut Ui, list: NodeId, f: &LiveFolder, refreshing: bool) -> NodeId {
    let node = ui.tree.add(
        list,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(side::ROW_INSET, 0.0, side::ROW_TRAILING, 0.0))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button(&f.name)
            .tooltip("GitHub pull requests \u{2014} right-click to refresh")
            .role(Role::ListItem),
    );
    let dark = ui.theme().dark;
    let ink = match ui.theme().space.and_then(|t| t.hue()) {
        Some(h) if dark => Swatch::Fixed(copper_win_ui::Color::hsb(h, 0.52, 0.82)),
        Some(h) => Swatch::Fixed(copper_win_ui::Color::hsb(h, 0.82, 0.66)),
        None => Swatch::Token(Token::ColumnMuted),
    };
    ui.tree.add(
        node,
        Node::glyph(glyph::CODE, 13.0, side::MARK)
            .ink(ink)
            .shrink(0.0)
            .role(Role::None),
    );
    ui.tree.add(
        node,
        Node::text(&f.name, side::TITLE_SIZE)
            .weight(Weight::Semibold)
            .ink(Token::ColumnInk)
            .grow(1.0)
            .role(Role::None),
    );
    let unread = f.unread_count();
    if refreshing {
        ui.tree.add(
            node,
            Node::ring(10.0, 1.4)
                .ink(Swatch::Fade(Token::ColumnMuted, 0.7))
                .role(Role::None),
        );
    } else if f.collapsed && unread > 0 {
        ui.tree.add(
            node,
            Node::text(&unread.to_string(), 11.0)
                .ink(Token::ColumnMuted)
                .shrink(0.0)
                .role(Role::None),
        );
        ui.tree.add(node, live_dot());
    }
    node
}

/// One pull request (`LiveItemRow`): an eye for a review asked of you,
/// else the pull request glyph; the title, grey for a draft; the copper dot
/// when it changed since you opened it. The pointer shows the repository,
/// number and author.
fn live_item(ui: &mut Ui, list: NodeId, item: &LiveItem, unread: bool) -> NodeId {
    let ink = if item.draft {
        Swatch::Token(Token::ColumnMuted)
    } else {
        Swatch::Token(Token::ColumnInk)
    };
    let g = if item.review { glyph::EYE } else { glyph::CODE };
    let n = live_line(
        ui,
        list,
        g,
        Swatch::Token(Token::ColumnMuted),
        &item.title,
        ink,
    );
    let tip = format!(
        "{} #{} \u{b7} {}{}",
        item.repo,
        item.number,
        item.author,
        if item.draft { " \u{b7} Draft" } else { "" }
    );
    ui.tree.edit(n, |node| node.tooltip = Some(tip));
    if unread {
        ui.tree.add(n, live_dot());
    }
    n
}

/// A line stepped in under a live folder: a glyph and words.
fn live_line(
    ui: &mut Ui,
    list: NodeId,
    g: char,
    mark_ink: Swatch,
    words: &str,
    ink: Swatch,
) -> NodeId {
    let node = ui.tree.add(
        list,
        Node::row()
            .height(side::ROW)
            .shrink(0.0)
            .padding(Insets::new(
                side::ROW_INSET + FOLDER_STEP,
                0.0,
                side::ROW_TRAILING,
                0.0,
            ))
            .gap(side::MARK_GAP)
            .align(Align::Center)
            .radius(side::ROW_RADIUS)
            .hover_fill(Token::ColumnHover)
            .button(words)
            .role(Role::ListItem),
    );
    ui.tree.add(
        node,
        Node::glyph(g, 11.0, side::MARK)
            .ink(mark_ink)
            .shrink(0.0)
            .role(Role::None),
    );
    ui.tree.add(
        node,
        Node::text(words, side::TITLE_SIZE)
            .ink(ink)
            .grow(1.0)
            .shrink(1.0)
            .role(Role::None),
    );
    node
}

/// The copper dot: new or changed since you looked.
fn live_dot() -> Node {
    Node::new()
        .size(6.0, 6.0)
        .radius(3.0)
        .fill(Swatch::Fixed(COPPER))
        .shrink(0.0)
        .role(Role::None)
}

fn update_row(ui: &mut Ui, r: &mut Row, d: &Drawn, icon: Option<u32>) {
    if r.drawn.label != d.label {
        ui.tree.set_text(r.label, &d.label);
        let label = d.label.clone();
        ui.tree.edit(r.node, |n| n.a11y.name = label);
    }
    if r.drawn.icon != d.icon {
        fill_mark(ui, r.mark, icon, side::MARK);
    }
    style_row(ui, r, d);
}

/// The row's state: live (semibold, selected, its mark at full strength),
/// private, loading (the ring), playing audio (the speaker, unless the
/// ring is turning), stopped. A sleeping tab is not dimmed (`Side.swift`
/// 723–728).
fn style_row(ui: &mut Ui, r: &mut Row, d: &Drawn) {
    ui.tree.set_weight(
        r.label,
        if d.live {
            Weight::Semibold
        } else {
            Weight::Regular
        },
    );
    ui.tree.set_selected(r.node, d.live);
    let mark_alpha = if d.live { 1.0 } else { side::MARK_RESTING };
    ui.tree.set_prop(r.mark, Prop::Opacity, mark_alpha);
    ui.tree.set_hidden(r.shy, !d.private);
    ui.tree.set_hidden(r.ring, !d.loading);
    ui.tree.set_hidden(r.audio, !d.audio || d.loading);
    let ink = if d.crashed {
        Swatch::Token(Token::ColumnMuted)
    } else {
        Swatch::Token(Token::ColumnInk)
    };
    ui.tree.repaint(r.label, |n| n.look.ink = ink);
}

/// What the pointer on the address says: "Not secure" first for an http
/// page, then how to change it.
fn address_tip(insecure: bool) -> String {
    let change = format!(
        "Change the address   {}",
        crate::keys::shortcut("focus-field").unwrap_or_default()
    );
    if insecure {
        format!(
            "{} \u{2014} {}\n{change}",
            copper_core::address::NOT_SECURE,
            copper_core::address::NOT_SECURE_HELP
        )
    } else {
        change
    }
}
