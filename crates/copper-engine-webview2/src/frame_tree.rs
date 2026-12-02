//! Frames for agents, without WebView2: which CDP session runs script in
//! each frame of a page, and the numbers agents call them by.
//!
//! A frame in the page's own process is reached through the page's CDP
//! session; one in another process (a cross-site frame, under site
//! isolation) is a target of its own, attached with `Target.setAutoAttach`
//! (flatten), and reached through that target's session. Each session's
//! `Page.getFrameTree` lists the frames its process holds; an attached
//! frame is the root of its session's tree.

use std::collections::HashMap;

use copper_engine::JsonValue;

/// The most frames a page lists for agents (the Mac's 40).
pub(crate) const MOST: usize = 40;

/// Where a frame's script runs: the session that holds its document
/// (`None`: the page's own) and its CDP frame id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub session: Option<String>,
    pub frame: String,
}

/// The frames below the main frame in `trees` — one `Page.getFrameTree`
/// reply per session, the page's own first — each with the session that
/// holds it: the one whose tree it is the root of, else the first to list
/// it. Breadth first, the page's frames before an attached frame's, at most
/// `most`.
pub(crate) fn places(trees: &[(Option<String>, JsonValue)], most: usize) -> Vec<Place> {
    let main = trees
        .first()
        .and_then(|(_, t)| t.pointer("/frameTree/frame/id"))
        .and_then(JsonValue::as_str);
    let roots: HashMap<&str, &String> = trees
        .iter()
        .filter_map(|(session, tree)| {
            let root = tree.pointer("/frameTree/frame/id")?.as_str()?;
            Some((root, session.as_ref()?))
        })
        .collect();
    let mut out: Vec<Place> = Vec::new();
    for (session, tree) in trees {
        let mut level: Vec<&JsonValue> = tree.get("frameTree").into_iter().collect();
        while !level.is_empty() {
            let mut next = Vec::new();
            for node in level {
                if let Some(id) = node.pointer("/frame/id").and_then(JsonValue::as_str)
                    && Some(id) != main
                    && !out.iter().any(|p| p.frame == id)
                {
                    if out.len() >= most {
                        return out;
                    }
                    let owner = roots
                        .get(id)
                        .map_or_else(|| session.clone(), |s| Some((*s).clone()));
                    out.push(Place {
                        session: owner,
                        frame: id.to_owned(),
                    });
                }
                if let Some(kids) = node.get("childFrames").and_then(JsonValue::as_array) {
                    next.extend(kids);
                }
            }
            level = next;
        }
    }
    out
}

/// Agents' numbers for frames: 1, 2, … in the order first seen, never
/// reused on the page (a frame that went and came back is a new one).
#[derive(Debug, Default)]
pub(crate) struct Numbers {
    known: Vec<(String, u32)>,
    next: u32,
}

impl Numbers {
    /// The number of each frame in `frames` (a new one gets the next);
    /// frames no longer there are forgotten.
    pub fn assign(&mut self, frames: &[String]) -> Vec<u32> {
        self.known.retain(|(id, _)| frames.contains(id));
        frames
            .iter()
            .map(|id| match self.known.iter().find(|(k, _)| k == id) {
                Some((_, n)) => *n,
                None => {
                    self.next += 1;
                    self.known.push((id.clone(), self.next));
                    self.next
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str, kids: Vec<JsonValue>) -> JsonValue {
        json!({ "frame": { "id": id }, "childFrames": kids })
    }

    #[test]
    fn each_frame_is_run_by_the_session_that_holds_it() {
        // The page holds a same-site frame (A) with its own child (A1), and
        // lists a cross-site one (X) that is a target of its own, holding X1.
        let page = json!({ "frameTree": node("MAIN", vec![
            node("A", vec![node("A1", vec![])]),
            node("X", vec![]),
        ]) });
        let x = json!({ "frameTree": node("X", vec![node("X1", vec![])]) });
        let trees = vec![(None, page), (Some("s-x".to_string()), x)];
        let got = places(&trees, MOST);
        let at = |frame: &str, session: Option<&str>| Place {
            session: session.map(str::to_owned),
            frame: frame.into(),
        };
        assert_eq!(
            got,
            vec![
                at("A", None),
                at("X", Some("s-x")),
                at("A1", None),
                at("X1", Some("s-x")),
            ]
        );
        // At most `most`.
        assert_eq!(places(&trees, 2).len(), 2);
        // No main frame, no frames.
        assert!(places(&[], MOST).is_empty());
    }

    #[test]
    fn numbers_are_kept_and_never_reused() {
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut n = Numbers::default();
        assert_eq!(n.assign(&ids(&["a", "b"])), [1, 2]);
        assert_eq!(n.assign(&ids(&["b", "c"])), [2, 3]);
        // a went: coming back, it is a new frame.
        assert_eq!(n.assign(&ids(&["a", "b"])), [4, 2]);
    }
}
