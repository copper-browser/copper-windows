# Changelog

Copper for Windows. Versions follow the installers on the GitHub releases;
dates are release dates. The shared crates come from copper-linux
(`shared/copper-linux`); its CHANGELOG has their side of each change.

## Unreleased

### Fixed

- **Copper Cloud sync no longer deletes what it shouldn't.** A frozen window or
  a lost session could empty bookmarks or delete spaces on every device, and
  settings only the Mac has were erased. Now neither happens, and a deletion
  you confirmed isn't asked about again.
- **Clear History clears the backup copy too.** The whole old list used to stay
  on disk beside the empty one.
- **From copper-linux:** closing a space with its tabs closes their pages,
  tabs on local files survive a restart, links to other apps ask first,
  Archive Today leaves busy tabs alone, and a cancelled Replace download keeps
  the old file.

## 0.5.3 — 2026-12-21

### Added

- **Restart to Update, above the sidebar's foot.** It comes up by itself once
  a new Copper is downloaded and checked. Before, only Settings › About said
  so. Not on a portable copy.

### Changed

- **Folders open and shut like a drawer.** Their tabs slide out from under the
  folder's line, cut off at the moving edge, and the tabs below move with it;
  they used to jump. A folder opened above the tab you're on no longer scrolls
  the column.
- **Copper looks for updates every 15 minutes**, not every six hours. A
  download that fails is tried again in an hour, or at Check now.
- **Recently Cleaned is out of the sidebar.** The tabs are still kept for a
  week: type "recently cleaned" in Ctrl+K, then part of a title.

### Fixed

- **ChatGPT's icon shows.** A site's one-colour icon made for the other look
  (white on a light sidebar, black on a dark one) is drawn in a colour you can
  see.

## 0.5.2 — 2026-12-16

Bitwarden passkeys (copper-linux 0.8.2).

### Added

- **Bitwarden passkeys** (Settings › Passwords › Bitwarden, off by default;
  `bitwarden.passkeys`). With the switch on, Copper answers a site's passkey
  request with the passkeys in the unlocked Bitwarden vault: the vault's
  passkeys for exactly that site (the site's own list, or the discoverable
  ones), a chooser when there are several, then **Windows Hello** with the
  site and the account named ("Sign in to example.com with your Bitwarden
  passkey (ann)"); without Windows Hello, Copper's own question. The
  assertion is signed by Copper (ES256) with the key read from `bw` at that
  moment and overwritten right after; a non-zero counter is advanced and
  written back. A passkey a site creates is saved to Bitwarden in its own
  shape when Bitwarden is unlocked. Everything else — no vault passkey for
  the site, Bitwarden locked, a sign-in box's passkey autofill, *Use Another
  Passkey* in the chooser — goes to WebView2's own WebAuthn (Windows Hello
  passkeys, security keys, phones), as with the switch off. A request Copper
  refuses reaches the site as a bare `NotAllowedError`. Agents don't use
  passkeys yet: a request from a tab that isn't in front is refused.
  Settings search finds it under passkeys, WebAuthn and FIDO2. How it works:
  copper-linux `docs/passkeys.md`.

### Changed

- Shared crates at copper-linux 0.8.2 (from 0.8.1), which also brings its
  Agent Telemetry changes (copper-linux #67–#70).
