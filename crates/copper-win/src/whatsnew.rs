//! What's New after an update (Mac `Fork/UpdateNews.swift`,
//! copper-browser/Copper#223): once, the first launch of a newer Copper, a
//! card says "What’s new in Copper", the release's notes (or "You're on
//! VERSION now."), "Everything that changed" (the release page) and ✕.
//! When it shows is copper-shell-core's `updatenews`, shared with Linux.
//!
//! In the column it sits above the foot, on the column's own pill; with
//! the tabs across the top or the column folded away, the same card sits
//! in the window's bottom-left corner over the page, on the window's
//! ground. The card is nodes, platform-free so it is tested on any host.

use copper_win_ui::tokens::Shadow;
use copper_win_ui::tree::Tree;
use copper_win_ui::{Abs, Align, Insets, Node, NodeId, Role, Token, Trim, Weight};

/// The card's title (the Mac's words, its curly apostrophe).
pub const TITLE: &str = "What’s new in Copper";
/// The link to the release page.
pub const CHANGES: &str = "Everything that changed";
/// The corner card's width (the Mac's 280) and its gap from the edges.
const CORNER_WIDTH: f32 = 280.0;
const CORNER_GAP: f32 = 12.0;
/// Segoe Fluent Icons: Cancel, Lightbulb.
const CROSS: char = '\u{E8BB}';
const SPARK: char = '\u{E945}';

/// What a click on the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Close,
    /// Open the release page, and close.
    Changes,
}

/// The card's node and its buttons.
pub struct Card {
    pub node: NodeId,
    /// Over the page, rather than in the column.
    pub corner: bool,
    acts: Vec<(NodeId, Act)>,
}

impl Card {
    /// The card in `parent`: the column's slot, or (`corner`) the window's
    /// content, over the page.
    pub fn build(tree: &mut Tree, parent: NodeId, corner: bool) -> Card {
        let n = Node::column()
            .shrink(0.0)
            .padding(Insets::all(10.0))
            .gap(6.0)
            .radius(10.0)
            .layer()
            .hit()
            .role(Role::Group)
            .name(TITLE);
        let n = if corner {
            n.absolute(Abs {
                left: Some(CORNER_GAP),
                top: None,
                right: None,
                bottom: Some(CORNER_GAP),
            })
            .width(CORNER_WIDTH)
            .fill(Token::Ground)
            .stroke(Token::Hairline, 1.0)
            .shadow(Shadow::new(0.12, 16.0, 5.0))
        } else {
            n.fill(Token::Pill).shadow(Shadow::new(0.10, 2.0, 1.0))
        };
        let node = tree.add(parent, n);
        Card {
            node,
            corner,
            acts: Vec::new(),
        }
    }

    /// Draw the card's `words` (the notes, or the version line).
    pub fn draw(&mut self, tree: &mut Tree, words: &str) {
        tree.clear_children(self.node);
        self.acts.clear();
        let (ink, muted) = if self.corner {
            (Token::Ink, Token::Muted)
        } else {
            (Token::ColumnInk, Token::ColumnMuted)
        };
        let head = tree.add(self.node, Node::row().gap(6.0).align(Align::Center));
        tree.add(
            head,
            Node::glyph(SPARK, 11.0, 14.0).ink(ink).role(Role::None),
        );
        tree.add(
            head,
            Node::text(TITLE, 12.0)
                .weight(Weight::Semibold)
                .ink(ink)
                .grow(1.0)
                .shrink(1.0)
                .role(Role::None),
        );
        let close = tree.add(
            head,
            Node::stack()
                .size(18.0, 18.0)
                .shrink(0.0)
                .radius(4.0)
                .hover_fill(if self.corner {
                    Token::Hover
                } else {
                    Token::ColumnHover
                })
                .align(Align::Center)
                .justify(copper_win_ui::Justify::Center)
                .button("Close")
                .tooltip("Close"),
        );
        tree.add(
            close,
            Node::glyph(CROSS, 9.0, 18.0).ink(muted).role(Role::None),
        );
        self.acts.push((close, Act::Close));
        tree.add(
            self.node,
            Node::text(words, 11.5)
                .ink(muted)
                .trim(Trim::Wrap)
                .fill_width(),
        );
        let link = tree.add(
            self.node,
            Node::row()
                .align(Align::Center)
                .button(CHANGES)
                .tooltip(CHANGES),
        );
        tree.add(
            link,
            Node::text(CHANGES, 11.5)
                .weight(Weight::Medium)
                .ink(ink)
                .hover_ink(muted)
                .role(Role::None),
        );
        self.acts.push((link, Act::Changes));
    }

    /// What clicking `id` does, if it is one of the card's buttons.
    pub fn act(&self, id: NodeId) -> Option<Act> {
        self.acts.iter().find(|(n, _)| *n == id).map(|(_, a)| *a)
    }
}

#[cfg(windows)]
pub use win::{click, sync};

#[cfg(windows)]
mod win {
    use super::{Act, Card};
    use crate::chrome::State;
    use crate::platform::{Shell, Win};
    use copper_shell_core::shell::OpenTab;
    use copper_shell_core::{updatenews, updates};
    use copper_win_ui::NodeId;
    use copper_win_ui::win::Ui;
    use std::cell::RefCell;

    thread_local! {
        /// The card, while it is up, and what it says.
        static CARD: RefCell<Option<(Card, String)>> = const { RefCell::new(None) };
    }

    /// Show `words` (`Model::news`), in the column when it is there, else
    /// in the corner; `None` takes the card away.
    pub fn sync(ui: &mut Ui, st: &State, words: Option<&str>) {
        let corner = !(st.side && !st.folded);
        let words = words.filter(|_| !st.immersed);
        CARD.with(|c| {
            let mut c = c.borrow_mut();
            let stale = match (&*c, words) {
                (Some((card, _)), Some(_)) => card.corner != corner,
                (Some(_), None) => true,
                (None, _) => false,
            };
            if stale && let Some((card, _)) = c.take() {
                ui.tree.remove(card.node);
            }
            let Some(words) = words else { return };
            if c.as_ref().is_some_and(|(_, w)| w == words) {
                return;
            }
            let mut card = match c.take() {
                Some((card, _)) => card,
                None => {
                    let parent = if corner {
                        ui.content()
                    } else {
                        st.column.cards
                    };
                    let card = Card::build(&mut ui.tree, parent, corner);
                    // Just over the toasts, under the palette card.
                    let bars = st.toast.bars();
                    if corner
                        && let Some(i) = ui.tree.children(parent).iter().position(|c| *c == bars)
                    {
                        ui.tree.reorder(card.node, i + 1);
                    }
                    card
                }
            };
            card.draw(&mut ui.tree, words);
            *c = Some((card, words.to_string()));
        });
    }

    /// A click on the card; `false` when it is not the card's.
    pub fn click(shell: &Shell, id: NodeId) -> bool {
        let Some(act) = CARD.with(|c| c.borrow().as_ref().and_then(|(c, _)| c.act(id))) else {
            return false;
        };
        if act == Act::Changes {
            let page = updates::release_page::<Win>();
            if !page.is_empty() {
                shell.open(
                    &page,
                    OpenTab {
                        foreground: true,
                        ..OpenTab::default()
                    },
                );
            }
        }
        updatenews::close(shell);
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
    fn the_card_says_what_is_new_and_where_the_rest_is() {
        let mut t = Tree::new();
        let root = t.add_root(Node::column());
        let words = copper_shell_core::updatenews::words(None, "0.8.0");
        for corner in [false, true] {
            let mut c = Card::build(&mut t, root, corner);
            c.draw(&mut t, &words);
            assert_eq!(texts(&t, c.node), [TITLE, "You're on 0.8.0 now.", CHANGES]);
            let acts: Vec<Act> = c.acts.iter().map(|(_, a)| *a).collect();
            assert_eq!(acts, [Act::Close, Act::Changes]);
            assert_eq!(c.act(c.acts[0].0), Some(Act::Close));
            let n = t.get(c.node).unwrap();
            assert_eq!(n.style.absolute.is_some(), corner, "the corner floats");
        }
    }
}
