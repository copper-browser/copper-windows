//! A folder opens in place, like a drawer (Mac `Fork/FolderFold.swift`).
//!
//! While one moves, its line and its rows are taken out of the list into a
//! box of their own: the line on top, the rows under it in a part that is
//! cut off at its lower edge. That part's height is the one thing that
//! moves, so the rows can't run ahead of the room made for them, the rows
//! below lie against the edge, and nothing above moves.

use crate::layout::Dim;
use crate::node::Node;
use crate::spring::Motion;
use crate::tree::{NodeId, Prop, Tree};

pub struct Drawer {
    list: NodeId,
    line: NodeId,
    rows: Vec<NodeId>,
    whole: NodeId,
    part: NodeId,
}

impl Drawer {
    /// Put `line`, a child of `list`, and the `rows` that follow it in a
    /// drawer that is `from` DIPs out, and move it all the way out or in.
    /// Rows are `row` tall and `gap` apart, as the list has them.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tree: &mut Tree,
        list: NodeId,
        line: NodeId,
        rows: Vec<NodeId>,
        (row, gap): (f32, f32),
        from: f32,
        open: bool,
        how: Motion,
    ) -> Option<Drawer> {
        let at = tree.children(list).iter().position(|c| *c == line)?;
        let whole = tree.insert(list, at, Node::column().shrink(0.0));
        let part = tree.add(
            whole,
            Node::column().shrink(0.0).clip().gap(gap).height(from),
        );
        // The gap above the first row is the drawer's: shut, it takes no room.
        tree.edit(part, |n| n.style.padding.top = gap);
        tree.adopt(line, whole, 0);
        for r in &rows {
            tree.adopt(*r, part, usize::MAX);
        }
        let full = Drawer::full(rows.len(), row, gap);
        tree.animate(part, Prop::Height, if open { full } else { 0.0 }, how);
        Some(Drawer {
            list,
            line,
            rows,
            whole,
            part,
        })
    }

    /// How far out a drawer of `rows` goes.
    pub fn full(rows: usize, row: f32, gap: f32) -> f32 {
        rows as f32 * (row + gap)
    }

    /// How far out it is.
    pub fn out(&self, tree: &Tree) -> f32 {
        match tree.get(self.part).map(|n| n.style.height) {
            Some(Dim::Px(h)) => h,
            _ => 0.0,
        }
    }

    /// Whether it still has a way to go that anyone could see.
    pub fn moving(&self, tree: &Tree) -> bool {
        (tree.target_of(self.part, Prop::Height) - self.out(tree)).abs() > 0.5
    }

    /// The line and its rows back in the list, where they stood.
    pub fn dissolve(self, tree: &mut Tree) {
        let at = tree
            .children(self.list)
            .iter()
            .position(|c| *c == self.whole)
            .unwrap_or(usize::MAX);
        for (i, n) in std::iter::once(self.line).chain(self.rows).enumerate() {
            tree.adopt(n, self.list, at.saturating_add(i));
        }
        tree.remove(self.whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Size;
    use crate::layout::NoContent;
    use crate::tokens::motion;

    const ROW: f32 = 34.0;
    const GAP: f32 = 4.0;

    fn column() -> (Tree, NodeId, Vec<NodeId>) {
        let mut t = Tree::new();
        let root = t.add_root(Node::column());
        let list = t.add(root, Node::column().gap(GAP).shrink(0.0));
        let kids = (0..6)
            .map(|_| t.add(list, Node::row().height(ROW).shrink(0.0)))
            .collect();
        t.layout(Size::new(200.0, 900.0), &mut NoContent);
        (t, list, kids)
    }

    /// Two rows stand above and the folder's line is third, holding the
    /// next two; the last is below it.
    fn run(open: bool) {
        let (mut t, list, k) = column();
        let step = ROW + GAP;
        let full = Drawer::full(2, ROW, GAP);
        let from = if open { 0.0 } else { full };
        let d = Drawer::new(
            &mut t,
            list,
            k[2],
            vec![k[3], k[4]],
            (ROW, GAP),
            from,
            open,
            motion::FOLD,
        )
        .expect("the line is in the list");
        let mut last = from;
        for _ in 0..600 {
            t.layout(Size::new(200.0, 900.0), &mut NoContent);
            let out = d.out(&t);
            // Only one way, and never past the end.
            assert!(if open { out >= last } else { out <= last });
            assert!((-0.01..=full + 0.01).contains(&out));
            last = out;
            for (i, n) in k[..3].iter().enumerate() {
                assert_eq!(t.window_rect(*n).y, i as f32 * step, "above moved");
            }
            for (i, n) in k[3..5].iter().enumerate() {
                assert_eq!(t.window_rect(*n).y, (3 + i) as f32 * step, "a row moved");
            }
            // The row below lies on the drawer's edge, a gap under it.
            let below = t.window_rect(k[5]).y;
            assert!(
                (below - (3.0 * step + out)).abs() < 0.01,
                "{below} at {out}"
            );
            if !t.step(1.0 / 120.0) {
                break;
            }
        }
        assert!(!d.moving(&t));
        assert!((last - if open { full } else { 0.0 }).abs() < 0.6);
        d.dissolve(&mut t);
        assert_eq!(t.children(list), k.as_slice());
    }

    #[test]
    fn opens_in_place() {
        run(true);
    }

    #[test]
    fn shuts_in_place() {
        run(false);
    }
}
