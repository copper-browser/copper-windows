//! The sidebar's mini player (Mac `Fork/MiniPlayer.swift`,
//! copper-browser/Copper#223): a tab you left that plays gets a card just
//! above the column's foot — its icon, what is playing and the site on one
//! row (a click goes to the tab), back 15 s, play/pause and forward 15 s
//! on the next, and ✕ to put it away until the tab plays again. Which tab
//! and what plays in it are copper-shell-core's `miniplayer`, shared with
//! Linux; this is the card as nodes, platform-free so it is tested on any
//! host, and (Windows) its clicks.

use copper_shell_core::miniplayer::Now;
use copper_win_ui::tokens::Shadow;
use copper_win_ui::tree::Tree;
use copper_win_ui::{Abs, Align, Insets, Justify, Node, NodeId, Role, Swatch, Token, Weight};

/// Segoe Fluent Icons: Play, Pause, Rewind, FastForward, Cancel.
const PLAY: char = '\u{E768}';
const PAUSE: char = '\u{E769}';
const BACK: char = '\u{EB9E}';
const FORWARD: char = '\u{EB9D}';
const CROSS: char = '\u{E8BB}';

/// What a click on the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Go to the tab.
    Go,
    Back,
    Toggle,
    Forward,
    Hide,
}

/// The card's node and its buttons.
pub struct Card {
    pub node: NodeId,
    acts: Vec<(NodeId, Act)>,
    drawn: Option<(Now, Option<u32>)>,
}

impl Card {
    /// The card, hidden, at the end of `parent`.
    pub fn build(tree: &mut Tree, parent: NodeId) -> Card {
        let node = tree.add(
            parent,
            Node::column()
                .shrink(0.0)
                .padding(Insets::all(8.0))
                .gap(4.0)
                .radius(10.0)
                .fill(Token::Pill)
                .shadow(Shadow::new(0.10, 2.0, 1.0))
                .hit()
                .role(Role::Group)
                .name("Now playing")
                .hidden(true),
        );
        Card {
            node,
            acts: Vec::new(),
            drawn: None,
        }
    }

    /// Show `now` (with the tab's icon, a picture number), or hide.
    pub fn draw(&mut self, tree: &mut Tree, shown: Option<(&Now, Option<u32>)>) {
        let Some((now, icon)) = shown else {
            tree.set_hidden(self.node, true);
            self.drawn = None;
            return;
        };
        tree.set_hidden(self.node, false);
        let want = (now.clone(), icon);
        if self.drawn.as_ref() == Some(&want) {
            return;
        }
        self.drawn = Some(want);
        tree.clear_children(self.node);
        self.acts.clear();
        // Two rows: the words get the column's whole width, the buttons a
        // line of their own under them (one row cut the title to a word).
        let go = tree.add(
            self.node,
            Node::row()
                .gap(8.0)
                .align(Align::Center)
                .radius(6.0)
                .button(&now.title)
                .tooltip("Go to the tab"),
        );
        self.acts.push((go, Act::Go));
        let mark = tree.add(
            go,
            Node::stack()
                .size(32.0, 32.0)
                .shrink(0.0)
                .radius(6.0)
                .fill(Token::Square)
                .align(Align::Center)
                .justify(Justify::Center)
                .role(Role::None),
        );
        tree.add(
            mark,
            match icon {
                Some(id) => Node::image(id, 18.0).role(Role::None),
                None => Node::glyph('\u{E774}', 14.0, 18.0)
                    .ink(Token::ColumnMuted)
                    .role(Role::None),
            },
        );
        let words = tree.add(go, Node::column().gap(1.0).grow(1.0).shrink(1.0));
        tree.add(
            words,
            Node::text(&now.title, 12.0)
                .weight(Weight::Medium)
                .ink(Token::ColumnInk)
                .shrink(1.0)
                .role(Role::None),
        );
        tree.add(
            words,
            Node::text(&now.artist, 11.0)
                .ink(Token::ColumnMuted)
                .shrink(1.0)
                .role(Role::None),
        );
        let controls = tree.add(
            self.node,
            Node::row()
                .gap(18.0)
                .align(Align::Center)
                .justify(Justify::Center),
        );
        let (toggle, toggle_label) = if now.playing {
            (PAUSE, "Pause")
        } else {
            (PLAY, "Play")
        };
        for (glyph, label, size, act) in [
            (BACK, "Back 15 seconds", 12.0, Act::Back),
            (toggle, toggle_label, 14.0, Act::Toggle),
            (FORWARD, "Forward 15 seconds", 12.0, Act::Forward),
        ] {
            let b = tree.add(
                controls,
                Node::stack()
                    .size(24.0, 24.0)
                    .radius(6.0)
                    .hover_fill(Token::ColumnHover)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .button(label)
                    .tooltip(label),
            );
            tree.add(
                b,
                Node::glyph(glyph, size, 24.0)
                    .ink(Token::ColumnInk)
                    .role(Role::None),
            );
            self.acts.push((b, act));
        }
        // ✕ in the corner, while the pointer is on the card.
        let hide = tree.add(
            self.node,
            Node::stack()
                .absolute(Abs {
                    left: None,
                    top: Some(4.0),
                    right: Some(4.0),
                    bottom: None,
                })
                .size(16.0, 16.0)
                .radius(8.0)
                .fill(Token::ColumnGround)
                .stroke(Token::ColumnHairline, 1.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .reveal()
                .button("Hide the player")
                .tooltip("Hide the player"),
        );
        tree.add(
            hide,
            Node::glyph(CROSS, 8.0, 16.0)
                .ink(Swatch::Token(Token::ColumnInk))
                .role(Role::None),
        );
        self.acts.push((hide, Act::Hide));
    }

    /// What clicking `id` does, if it is one of the card's buttons.
    pub fn act(&self, id: NodeId) -> Option<Act> {
        self.acts.iter().find(|(n, _)| *n == id).map(|(_, a)| *a)
    }
}

#[cfg(windows)]
pub use win::{click, mount, sync};

#[cfg(windows)]
mod win {
    use super::{Act, Card};
    use crate::platform::Shell;
    use copper_shell_core::miniplayer::{self, SKIP};
    use copper_win_ui::NodeId;
    use copper_win_ui::win::Ui;
    use std::cell::RefCell;

    thread_local! {
        static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
    }

    /// Build the card into the column's slot above the foot, and listen.
    pub fn mount(ui: &mut Ui, parent: NodeId) {
        let card = Card::build(&mut ui.tree, parent);
        CARD.with(|c| *c.borrow_mut() = Some(card));
        miniplayer::start();
    }

    /// Draw what the model says (`Model::player`).
    pub fn sync(
        ui: &mut Ui,
        images: &mut crate::chrome::images::Images,
        shown: Option<&crate::chrome::model::Player>,
    ) {
        let icon = shown.and_then(|p| crate::chrome::build::icon_id(ui, images, p.icon.as_ref()));
        CARD.with(|c| {
            if let Some(card) = c.borrow_mut().as_mut() {
                card.draw(&mut ui.tree, shown.map(|p| (&p.now, icon)));
            }
        });
    }

    /// A click on the card; `false` when it is not the card's.
    pub fn click(shell: &Shell, id: NodeId) -> bool {
        let Some(act) = CARD.with(|c| c.borrow().as_ref().and_then(|c| c.act(id))) else {
            return false;
        };
        match act {
            Act::Go => {
                if let Some((tab, _)) = miniplayer::shown(shell) {
                    shell.select(&tab);
                }
            }
            Act::Back => miniplayer::skip(shell, -SKIP),
            Act::Toggle => miniplayer::toggle(shell),
            Act::Forward => miniplayer::skip(shell, SKIP),
            Act::Hide => miniplayer::hide(shell),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use copper_win_ui::node::Content;

    fn texts(t: &Tree, id: NodeId) -> Vec<String> {
        let mut out = Vec::new();
        // Words only: a glyph is one private-use character.
        if let Some(Content::Text(x)) = t.get(id).map(|n| &n.content)
            && !x
                .text
                .chars()
                .all(|c| ('\u{E000}'..='\u{F8FF}').contains(&c))
        {
            out.push(x.text.clone());
        }
        for c in t.children(id).to_vec() {
            out.extend(texts(t, c));
        }
        out
    }

    #[test]
    fn two_rows_the_words_then_the_buttons() {
        let mut t = Tree::new();
        let root = t.add_root(Node::column());
        let mut c = Card::build(&mut t, root);
        assert!(t.get(c.node).unwrap().style.hidden);
        let now = Now {
            title: "A long song title".into(),
            artist: "music.test".into(),
            playing: true,
            ..Now::default()
        };
        c.draw(&mut t, Some((&now, None)));
        assert!(!t.get(c.node).unwrap().style.hidden);
        assert_eq!(texts(&t, c.node), ["A long song title", "music.test"]);
        let acts: Vec<Act> = c.acts.iter().map(|(_, a)| *a).collect();
        assert_eq!(
            acts,
            [Act::Go, Act::Back, Act::Toggle, Act::Forward, Act::Hide]
        );
        let names: Vec<String> = c
            .acts
            .iter()
            .map(|(n, _)| t.get(*n).unwrap().a11y.name.clone())
            .collect();
        assert_eq!(
            names,
            [
                "A long song title",
                "Back 15 seconds",
                "Pause",
                "Forward 15 seconds",
                "Hide the player"
            ]
        );
        let paused = Now {
            playing: false,
            ..now.clone()
        };
        c.draw(&mut t, Some((&paused, None)));
        let toggle = c.acts[2].0;
        assert_eq!(t.get(toggle).unwrap().a11y.name, "Play");
        assert_eq!(c.act(toggle), Some(Act::Toggle));
        c.draw(&mut t, None);
        assert!(t.get(c.node).unwrap().style.hidden);
    }
}
