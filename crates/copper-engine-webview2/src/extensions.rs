//! The person's Chrome extensions in a WebView2 profile
//! (`ICoreWebView2Profile7`): the app says which should be there
//! ([`BrowserExtension`]), and each profile is brought in step with
//! [`plan`] — added from its folder, switched on or off, or removed. The
//! engine's own content-filter extensions (`dnr::EXTENSION_NAME_PREFIX`)
//! are never touched here.

use std::path::PathBuf;

use crate::dnr::EXTENSION_NAME_PREFIX;

/// An extension the app wants in every (non-InPrivate) profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserExtension {
    /// The Chrome id it runs under (its manifest `key`'s), as WebView2
    /// reports it once added.
    pub id: String,
    /// The unpacked folder (`manifest.json` inside).
    pub dir: PathBuf,
    pub enabled: bool,
}

/// One step towards the wanted extensions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Remove(String),
    Enable(String, bool),
    /// Add `wanted[i]` (then switch it off if it isn't enabled).
    Add(usize),
}

/// From what a profile has (`(id, name, enabled)`) to `wanted`.
pub(crate) fn plan(present: &[(String, String, bool)], wanted: &[BrowserExtension]) -> Vec<Step> {
    let mut steps = Vec::new();
    for (id, name, enabled) in present {
        if name.starts_with(EXTENSION_NAME_PREFIX) {
            continue;
        }
        match wanted.iter().find(|w| w.id == *id) {
            None => steps.push(Step::Remove(id.clone())),
            Some(w) if w.enabled != *enabled => steps.push(Step::Enable(id.clone(), w.enabled)),
            Some(_) => {}
        }
    }
    for (i, w) in wanted.iter().enumerate() {
        if !present.iter().any(|(id, _, _)| *id == w.id) {
            steps.push(Step::Add(i));
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(id: &str, enabled: bool) -> BrowserExtension {
        BrowserExtension {
            id: id.into(),
            dir: PathBuf::from(id),
            enabled,
        }
    }

    fn has(id: &str, name: &str, enabled: bool) -> (String, String, bool) {
        (id.into(), name.into(), enabled)
    }

    #[test]
    fn brings_a_profile_in_step() {
        let present = [
            has("aaa", "Kept", true),
            has("bbb", "Gone", true),
            has("ccc", "Switched", true),
            has("fff", "Copper filter: shield", true),
        ];
        let wanted = [want("aaa", true), want("ccc", false), want("ddd", false)];
        assert_eq!(
            plan(&present, &wanted),
            vec![
                Step::Remove("bbb".into()),
                Step::Enable("ccc".into(), false),
                Step::Add(2),
            ]
        );
    }

    #[test]
    fn content_filters_are_never_the_persons() {
        let present = [has("fff", "Copper filter: shield", true)];
        assert!(plan(&present, &[]).is_empty());
        // A filter's id is never matched to a wanted one either.
        assert_eq!(plan(&present, &[want("ggg", true)]), vec![Step::Add(0)]);
    }

    #[test]
    fn nothing_to_do_when_in_step() {
        let present = [has("aaa", "A", false)];
        assert!(plan(&present, &[want("aaa", false)]).is_empty());
    }
}
