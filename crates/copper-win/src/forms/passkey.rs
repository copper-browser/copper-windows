//! Bitwarden passkeys on Windows (`copper_shell_core::forms::passkeys`):
//! the check before a vault passkey signs anyone in, or a new one is saved.
//!
//! * Several passkeys for the site: a chooser on the card's question —
//!   "Sign in to example.com", one button per account, *Use Another
//!   Passkey* (Windows' own WebAuthn takes the request) and Cancel.
//! * Then Windows Hello (`UserConsentVerifier`, owned by Copper's window)
//!   with the sentence that names site and account — "Sign in to
//!   example.com with your Bitwarden passkey (ann)". A computer without
//!   Windows Hello gets Copper's own question with the same words instead
//!   (none after the chooser: picking the account there was the answer).
//!
//! Everything Copper doesn't answer goes to WebView2's own
//! `navigator.credentials` (the lane's `PASSKEY_FALLBACK`).

use crate::platform::Shell;
use copper_shell_core::forms::{PasskeyAnswer, PasskeyAsk};
use copper_shell_core::{Question, ShellView};
use copper_win_ui::NodeId;
use std::cell::RefCell;

/// The chooser on show: what it asked, and who hears the answer.
struct Choosing {
    ask: PasskeyAsk,
    answer: Box<dyn FnOnce(PasskeyAnswer)>,
}

thread_local! {
    static CHOOSING: RefCell<Option<Choosing>> = const { RefCell::new(None) };
}

/// Ask; `answer` is called at most once (dropped unanswered means no).
pub fn ask(shell: &Shell, ask: PasskeyAsk, answer: Box<dyn FnOnce(PasskeyAnswer)>) {
    if ask.accounts.len() <= 1 {
        verify(shell, ask, 0, false, answer);
        return;
    }
    let mut buttons: Vec<(String, bool)> = ask.rows().into_iter().map(|r| (r, false)).collect();
    if ask.elsewhere {
        buttons.push(("Use Another Passkey".into(), false));
    }
    buttons.push(("Cancel".into(), false));
    let title = format!("Sign in to {}", ask.site);
    // The card holds one question: the space-delete one, if it was up,
    // is gone, and a chooser before this one is answered no.
    crate::palette::forget_question();
    CHOOSING.with(|c| *c.borrow_mut() = Some(Choosing { ask, answer }));
    let chrome = shell.view().chrome().clone();
    chrome.edit(move |ui, st| {
        st.card
            .ask(ui, &title, "Choose the Bitwarden passkey to use.", &buttons)
    });
    shell.view().overlay_changed();
}

/// The card's question went to someone else: this chooser is no more.
pub fn forget() {
    CHOOSING.with(|c| c.borrow_mut().take());
}

/// A click on one of the chooser's buttons. `false`: not one.
pub fn answered(shell: &Shell, id: NodeId) -> bool {
    if CHOOSING.with(|c| c.borrow().is_none()) {
        return false;
    }
    let chrome = shell.view().chrome().clone();
    let Some(Some(i)) = chrome.read(|ui, st| st.card.answer(ui, id)) else {
        return false;
    };
    shell.view().overlay_changed();
    let Some(Choosing { ask, answer }) = CHOOSING.with(|c| c.borrow_mut().take()) else {
        return true;
    };
    let n = ask.accounts.len();
    if i < n {
        verify(shell, ask, i, true, answer);
    } else if ask.elsewhere && i == n {
        answer(PasskeyAnswer::Elsewhere);
    } else {
        answer(PasskeyAnswer::Cancel);
    }
    true
}

/// Windows Hello for `row`; without it, Copper's question (skipped when
/// the person just picked the row in the chooser).
fn verify(
    shell: &Shell,
    ask: PasskeyAsk,
    row: usize,
    chosen: bool,
    answer: Box<dyn FnOnce(PasskeyAnswer)>,
) {
    let hwnd = shell.view().chrome().window().hwnd();
    let weak = shell.downgrade();
    copper_win_rt::spawn_local(async move {
        let sentence = ask.sentence(row);
        match hello::verify(hwnd, &sentence).await {
            Some(true) => answer(PasskeyAnswer::Use(row)),
            Some(false) => answer(PasskeyAnswer::Cancel),
            None if chosen => answer(PasskeyAnswer::Use(row)),
            None => {
                let Some(shell) = weak.upgrade() else { return };
                let question = Question {
                    title: sentence,
                    detail: None,
                    deny: "Cancel".into(),
                    allow: ask.allow().into(),
                };
                shell.view().ask(
                    &shell,
                    question,
                    Box::new(move |ok| {
                        answer(if ok {
                            PasskeyAnswer::Use(row)
                        } else {
                            PasskeyAnswer::Cancel
                        })
                    }),
                );
            }
        }
    });
}

mod hello {
    //! Windows Hello through `Windows.Security.Credentials.UI.UserConsentVerifier`,
    //! its prompt owned by Copper's window (`IUserConsentVerifierInterop`).

    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    use windows_core::HSTRING;
    use windows_future::IAsyncOperation;

    /// `Some(true)`: verified; `Some(false)`: refused or cancelled;
    /// `None`: Windows Hello isn't set up here (or couldn't be asked).
    pub async fn verify(hwnd: HWND, message: &str) -> Option<bool> {
        let available = match UserConsentVerifier::CheckAvailabilityAsync() {
            Ok(op) => op.await.ok(),
            Err(_) => None,
        };
        if available != Some(UserConsentVerifierAvailability::Available) {
            tracing::info!(
                ?available,
                "passkeys: Windows Hello is not available; asking instead"
            );
            return None;
        }
        let op = (|| -> windows_core::Result<IAsyncOperation<UserConsentVerificationResult>> {
            let interop =
                windows_core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
            // SAFETY: `hwnd` is Copper's own top-level window, alive on this
            // (the UI) thread for the length of the call.
            unsafe { interop.RequestVerificationForWindowAsync(hwnd, &HSTRING::from(message)) }
        })();
        let op = match op {
            Ok(op) => op,
            Err(e) => {
                tracing::warn!("passkeys: Windows Hello could not be asked: {e}");
                return None;
            }
        };
        match op.await {
            Ok(r) => Some(r == UserConsentVerificationResult::Verified),
            Err(e) => {
                tracing::warn!("passkeys: Windows Hello failed: {e}");
                Some(false)
            }
        }
    }
}
