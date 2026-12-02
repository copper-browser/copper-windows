//! Ctrl+K › Restore previous session (Mac `Fork/SessionRecovery.swift`):
//! offered while `session.previous.json` — the session the guard set aside
//! when the tab count fell by half or more — exists. Copper quits as
//! always (everything saved), keeps the session it is leaving as
//! `session.replaced-<unix>.json`, puts the previous one in its place and
//! starts again.

use crate::commands::Command;
use crate::platform::Shell;
use copper_core::store::DataFile;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    /// Asked for: the session file to restore over, once Copper has quit.
    static ASKED: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

fn previous(session: &Path) -> PathBuf {
    session.with_file_name("session.previous.json")
}

/// The command.
pub fn register(shell: &Shell) {
    shell.view().commands().add(
        Command::new(
            "session-restore",
            "Restore previous session",
            crate::chrome::glyph::HISTORY,
            |s| {
                let session = s.store().path(DataFile::Session);
                if !previous(&session).exists() {
                    return;
                }
                s.toast("Restoring previous session — Copper will relaunch");
                ASKED.with(|a| *a.borrow_mut() = Some(session));
                crate::app::quit(s);
            },
        )
        .when(|s| previous(&s.store().path(DataFile::Session)).exists()),
    );
}

/// After the loop ended and everything was saved: if a restore was asked
/// for, swap the files, let this world go (`guard`) and start Copper again.
pub fn finish<G>(guard: G) {
    let Some(session) = ASKED.with(|a| a.borrow_mut().take()) else {
        return;
    };
    if let Err(e) = swap(&session) {
        tracing::error!("restore previous session: {e}");
        return;
    }
    // The new start must find the world free, not hand itself to this one.
    drop(guard);
    match std::env::current_exe().map(|exe| std::process::Command::new(exe).spawn()) {
        Ok(Ok(_)) => tracing::info!("previous session restored; Copper starts again"),
        Ok(Err(e)) | Err(e) => tracing::error!("restore previous session: no relaunch ({e})"),
    }
}

/// Keep `session` as `session.replaced-<unix>.json`, then put the previous
/// session in its place.
fn swap(session: &Path) -> std::io::Result<()> {
    let previous = std::fs::read(previous(session))?;
    if let Ok(now) = std::fs::read(session) {
        let stamp = copper_core::date::now_unix() as i64;
        std::fs::write(
            session.with_file_name(format!("session.replaced-{stamp}.json")),
            now,
        )?;
    }
    copper_core::store::write_atomic(session, &previous, false, false)
        .map_err(|e| std::io::Error::other(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_previous_session_takes_the_place_of_this_one() {
        let dir = std::env::temp_dir().join(format!("copper-restore-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join("session.json");
        std::fs::write(&session, b"{\"now\":1}").unwrap();
        std::fs::write(previous(&session), b"{\"before\":1}").unwrap();
        swap(&session).unwrap();
        assert_eq!(std::fs::read(&session).unwrap(), b"{\"before\":1}");
        let kept: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("session.replaced-"))
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(dir.join(&kept[0])).unwrap(), b"{\"now\":1}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
