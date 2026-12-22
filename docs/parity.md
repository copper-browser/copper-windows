# Parity with Copper for Mac

The Mac is the reference. This table lists every user-visible Mac feature and
whether Copper for Linux (`copper-linux`, GTK) and Copper for Windows (this
repo) have it. It is the to-do list for both ports: when a Mac change lands,
add or update its row here (the Mac repo's CONTRIBUTING.md asks for that).

**Audited against** `copper-browser/copper` `fork` @ **21ae4fc1** (2026-12-01; before
that ebb6883, 2026-11-23); statuses as of copper-linux 0.8.0, copper-windows 0.5.0
(2026-12-02). Update the commit when you re-audit.

Status: **yes** · **part** (partial, note says what's missing) · **no** ·
**mac** (can't exist off the Mac; note says why). *Shared* names the
toolkit-free crate in copper-linux that holds (or should hold) the logic; the
platform shells only draw it. "L" = Linux, "W" = Windows.

| Area | Feature | Linux | Windows | Shared | Note |
|---|---|---|---|---|---|
| Tabs | Tabs in a column / across the top, Ctrl+Shift+S toggles | yes | yes | shell-core | |
| Tabs | Hide the column (⌘S) + reveal on edge hover | part | part | platform | both fold on Ctrl+S, no hover reveal |
| Tabs | Resize the column by dragging its edge | no | yes | core `sidebar_width_or_default` | |
| Tabs | Sidebar on the right (synced) (Mac #228) | no | yes | core `sidebar.right` | |
| Tabs | Live tab pill becomes the address field (top row) | no | yes | platform | |
| Tabs | Pinned tabs (favourites grid), pin/unpin, Change Letter | yes | yes | core | L has no Change Letter UI |
| Tabs | Drag to reorder pins / reorder in the top row | yes | no | shell-core `drop_tab` | |
| Tabs | Drag a row onto favourites to pin it | yes | yes | shell-core `drop_on_pins` | |
| Tabs | Saved / Today sections, seam, Save/Unsave, ⌘W puts a Saved tab down | yes | yes | core, shell-core | |
| Tabs | Archive Today after 12/24/48 h | yes | yes | shell-core `archive` | W sweep (`start_timers`) + Settings › Tabs row |
| Tabs | Drag across the seam with a landing marker; "Drop here to save" | yes | part | shell-core `sidedrop` | W no empty-Saved slot |
| Tabs | Folders drawn in the column, fold/unfold | yes | yes | shell-core `folders::plan` | L draws flat rows |
| Tabs | Drag a tab into / out of a folder, Remove from Folder | yes | yes | shell-core `sidedrop`, `groups::take_out` | |
| Tabs | New folder from tab (⌃⇧G), Move to folder, folder menu (rename/colour/ungroup/close all) | no | yes | shell-core `groups` | W Ctrl+Alt+G; L shared code only |
| Tabs | Drop a tab onto a tab to make a folder; Recently Cleaned (7 days, 100/space); Clean Up Tabs ⌥⌘K (Mac #210) | part | yes | shell-core `cleaned`, `sidedrop`, `agents::groups` | L Clean Up key only |
| Tabs | A folder opens and shuts like a drawer, cut off at its edge (Mac #322, #323); Recently Cleaned found in ⌘K, not in the column (Mac #325) | no | yes | W copper-win-ui `drawer` | L rows still snap, and its Recently Cleaned is an action |
| Tabs | A one-colour site icon that would vanish on the column is redrawn in ink (Mac `Fork/IconInk.swift`) | no | yes | W copper-win-ui `ink` | |
| Tabs | Live folders (GitHub PRs, 5 min poll, unread dots) and shared folders (local/synced folder, `.cps`, invite/24 words) (Mac #226) | no | yes | shell-core `live_folders`, `shared_folders` | L shared code only |
| Tabs | Sidebar mini player (Mac #223) | no | part | shell-core `miniplayer` | W favicon, no progress bar |
| Tabs | Tab menu: Duplicate, Copy Address, Close, Close Others | yes | yes | shell-core | |
| Tabs | Middle-click closes a row; middle/Ctrl-click link opens behind | yes | yes | platform | |
| Tabs | Mouse thumb buttons / two-finger swipe back-forward | part | part | platform | engine defaults over the page only |
| Tabs | ⌘1–9 nth tab, ⌃Tab / Ctrl+PgUp/PgDn | yes | yes | shell-core | |
| Tabs | ⌃Tab in most-recent order (setting) + hold strip | part | part | shell-core `recent`, `switch_tab` | order yes on both, no hold strip |
| Tabs | Reopen closed ⌘⇧T (restores place + folder) | yes | yes | core | |
| Tabs | Recently Closed list | part | part | core `closed_tabs` | Ctrl+T / palette section on both |
| Tabs | Clear tabs ⌘⇧K + Undo; "↓ Clear" seam button | yes | yes | shell-core `clear` | L no seam button |
| Tabs | Tab sleep (idle / memory), site marks, audio badge | yes | yes | shell-core `sleep` | W also freezes hidden WebView2s |
| Tabs | Heavy pages (over memory/32, at least 500 MB) and finished agent tabs sleep at the half hour, under the budget; pages that may sleep keep at most memory/16 (Mac #131, #181) | yes | yes | shell-core `sleep::choose`/`Plan`, engine `PageView::weight` | L: the WebKit web process that started during the page's load, by PSS; W: the renderer of the page's main frame, by working set |
| Tabs | Pinned tabs never unload: loaded in the background at launch and when pinned, Ctrl+W steps away, Close Others leaves pins, a crashed pin reloads in the background at most 3× in 10 min (Mac #134) | yes | yes | shell-core `pins`, `crash::Limit` | |
| Tabs | Let big pins sleep (Settings › Tabs, on by default): a pin over 300 MB not looked at for 2 h sleeps only within 10 min of OS memory pressure; a pin asleep at quit stays asleep at launch; `copper pins [status] / sleep on\|off` (Mac #181, #238) | yes | yes | shell-core `pins`, copper-mcp `copper/pins` | |
| Tabs | Hot-tab CPU sleep sooner | no | no | platform sampling | no per-tab CPU reading on either |
| Tabs | Tidy: "Tidy" on the seam from 3 loose tabs and ⌘K › Tidy Tabs file loose tabs into named folders (model names them from titles + hosts only; by site without one or past 8 s), Undo pill + Ctrl+Z (Mac #200) | yes | yes | shell-core `tidy`, core `browser/tidy` | private tabs never filed; no bench verb |
| Tabs | Pin light: a pin whose title starts with an unread count (`(1) Paper`, `Inbox (3)`) wears a copper dot on its square (column + top strip) until you go to it; a sleeping pin keeps it (Mac #199) | yes | yes | shell-core `pinlight` | |
| Tabs | Tabs and pins always show the site's icon; a plain globe until it lands, never a letter; the Letters choice is gone (Mac #181) | yes | yes | core `Glyph` (ignored), platform | a pin sent to a sign-in page keeps its own site's icon: no on both |
| Tabs | Wake cover (last picture while a page rebuilds), kept on disk across a launch by address and profile (100 MB, never private, cleared with browsing data) (Mac #181) | no | yes | shell-core `cover`, `cover::CoverStore` | L draws no covers |
| Tabs | Split view ⌘⇧D (three panes, side-by-side or stacked, divider drag, drop zones, Alt-click, Ctrl+Shift+D) (Mac #214) | no | part | shell-core `split` | W no merged split row, no pane outline or menu |
| Tabs | Multiple windows ⌘N, per-window space | no | no | shell-core | single window on both |
| Tabs | Full screen | yes | yes | platform | L F11, W F11 |
| Tabs | Drop a link / text on the column opens a tab | no | no | platform | |
| Spaces | Spaces: header, chips at the foot, click/drag reorder, + new | yes | yes | core, shell-core | |
| Spaces | Space menu: New Tab in, Move Tab Here, Move L/R, Colour, Profile, Delete | part | yes | shell-core | L lacks New Tab in / Move Here / Colour / Profile |
| Spaces | Delete space sheet (close or move tabs) | yes | yes | shell-core | |
| Spaces | 10 named colours, column tint from the space | yes | yes | shell-core `colour`, `Tint` | |
| Spaces | Space icon: emoji + symbol | part | yes | core | L emoji only |
| Spaces | Profiles per space (own cookie jar, named / shared) + per-profile history and passwords (Mac #225) | yes | yes | core `history`, shell-core `forms::vault` | L own-jar switch only in UI; both get per-profile history/passwords |
| Spaces | Gradient theme | part | part | shell-core `Theme` | L drawn not editable, W flattened to one colour |
| Spaces | Picture backdrop, intensity / grain / blur sliders, animated scene | no | no | core `SpaceTheme` | needs a web view host for the scene |
| Spaces | Settings › Spaces page with live preview | part | part | platform | L editor dialog, W no preview |
| Spaces | Switch slide / ground blend; swipe between spaces | no | part | platform | W slide only |
| Spaces | Warm other spaces' pages after launch | no | no | shell-core | |
| Spaces | ⌃⌥←/→ prev/next; ⌃1–9 nth space; ⌃N new space | yes | yes | shell-core | Alt+1–9 / Alt+N on both |
| Field | One field: Open Tabs → History → Bookmarks → Search, inline completion, Tab between sections | yes | yes | shell-core `palette/complete` | W has its own `rank.rs`; unify |
| Field | ⌘T launcher card (Recent Tabs + Recently Closed) | part | yes | shell-core | L no Closed section |
| Field | Search engine picker (7 built-ins + custom `%s`) + Search suggestions switch (Mac #216, #221) | part | yes | core `search` | L engine picker only |
| Field | Search suggestions while typing (Ctrl+T) (Mac #216) | no | yes | core `search` | |
| Field | Inline calculator (Return copies), 17 `.new` shortcuts, 200 !bangs, Tab site search (Mac #216, #221) | part | yes | core `search`, `bang_list` | L `.new` + !bangs on Return |
| Field | ⌘K palette: tabs, other spaces, bookmarks, canvases, commands | part | yes | shell-core | L no Canvases, no commands on empty |
| Field | ⌘K held walks rows, release lands; page's own ⌘K wins (Linear, Slack) | no | part | platform, pagejs | W walk yes, PageFirst no |
| Field | Copy address ⇧⌘C (clean link), Paste and Go ⇧⌘V (Mac #215) | part | yes | core `clean_links` | L clean Copy Address only, keys missing; W Ctrl+Shift+C + page Copy Link clean |
| Field | Copy as Markdown (Ctrl+Alt+Shift+C), Copy Link to Highlight (Mac #215) | no | yes | core `clean_links`, pagejs `tab::selection` | |
| Field | http pages say "Not secure" under the pointer (Mac #181) | yes | yes | core `address::is_not_secure` | L inline in the field, W first line of the address tooltip |
| Panels | History (by day, words-any-order + fuzzy search, paged, remove, clear) ⌘Y (Mac #204) | yes | yes | core `history` | L Ctrl+Y, W Ctrl+H |
| Panels | Bookmarks panel; Bookmark this page ⇧⌘B | yes | yes | core | L Ctrl+D |
| Panels | Downloads panel ⇧⌘J, door ring, Show in folder, cancel/retry | yes | yes | shell-core `downloads` | |
| Panels | Ask where to save each file | no | yes | core `downloads.ask` | |
| Page | Find in page ⌘F / ⌘G / ⇧⌘G | yes | yes | platform + engine | |
| Page | Reading mode ⌥⌘R | yes | yes | pagejs `tab::reader` | W Ctrl+Alt+R |
| Page | Hide element ⇧⌘H + undo, per site; Hidden here ⇧⌘U | yes | yes | shell-core `curtain` | L no ⇧⌘U key |
| Page | Ad blocker, off for this site; bundled EasyList/EasyPrivacy/Cookie/Regional lists + Your own filters (doc-only element hiding) (Mac #211, #238) | yes | yes | shield `lists`, shell-core `shield` | |
| Page | Private tabs ⇧⌘N | yes | yes | shell-core `private` | |
| Page | Float video (PiP) ⇧⌘P + auto-float on leaving (Mac #223) | no | part | shell-core `float` | WebKitGTK has no PiP; W Ctrl+Shift+P, no float when Copper goes to back |
| Page | Peek (Shift-click link card, keep as tab) (Mac #208) | no | part | shell-core `peek` | W no split shortcut; pin links apply from tab's next page |
| Page | Share…, Translate Page / Translate offer (Mac #215, #223) | no | no | — | Apple frameworks; not ported |
| Page | Stop sound in tab ⇧⌘M | yes | yes | engine `set_muted` | L engine has mute, no action |
| Page | Copper's image context menu | part | yes | platform | L WebKitGTK stock menu |
| Page | Pointer lock granted silently, Esc hint | part | yes | shell-core | L asks every time |
| Page | Web Inspector with the element picker armed ⇧⌘I | part | part | engine | picker not armed on either |
| Page | Camera / mic / location / notification prompts remembered per site; Forget choices | yes | yes | shell-core `ask_permission` | shared `permit.rs`; W still its own copy |
| Page | Camera / mic asks wait their turn, never refused for coming second; a call's mic + camera asked once, one Allow settles every waiting page of that site; Show for a tab you aren't on | part | part | shell-core `permit` | W refuses a second site while one waits (joins one getUserMedia's two asks); L one dialog per ask |
| Page | Allow kept per site and device; Don't allow never kept (holds until the page reloads, Allow and reload for 8 s); older noes dropped; Permissions API says granted for an allowed site | no | no | shell-core `permit` | both keep a refusal per kind (`capture.{host}\|camera`) |
| Page | The OS refusing the camera / mic said in the bar (open its settings; Reload once allowed); a blocked camera never costs a call its mic | no | part | platform | W does this for location and notifications only |
| Page | A call keeps hearing you in a background tab or a covered window (its re-asks answered at once, never parked as hidden); the call on screen takes back a mic another tab paused (Use it here) | no | no | platform | engine-specific; not audited on either port |
| Page | Share a single tab from getDisplayMedia: Copper's picker (this space's tabs, then other spaces', then A window… / Entire screen…), the tab alone at up to 30 fps, kept painting while you are elsewhere; only the asking frame gets it; no tab audio | no | no | platform | L portal (screen / window), W WebView2's own picker |
| Page | Sharing *tab* with *site* · Stop at the foot of the window; closing the tab, leaving the call or the page's stop end it (`ended`) | no | no | platform | |
| Page | Bad certificate: ask once, local hosts trusted | no | part | engine, shell-core | L load just fails |
| Page | JS dialogs, HTTP auth, file chooser, crashed-tab page | yes | yes | engine | |
| Page | A page that can't load: "Can't connect to <site>", why, Try Again (Ctrl+R), Details (Mac #181) | yes | yes | shell-core `failure_status`, core reasons | W Details arrow doesn't turn |
| Page | A page that keeps closing as it loads stops after its third crash in 30 s: "This page keeps closing as it loads." + Try Again (Mac #127); the page in front whose process dies reloads at once | yes | yes | shell-core `crash` | the Mac's extension-shim half is Mac-only |
| Page | Tab audio in a shared tab; a second page's microphone never mutes a call (Mac #192) | no | no | platform | needs tab share first |
| Page | `window.copper.voice.listen()` for listed sites (Phonon-2 on audio the page pushes) (Mac #121, #122) | no | no | needs Voice | |
| Page | Print ⌘P | yes | yes | platform | L print dialog, W WebView2's own |
| Page | Zoom ⌘+/−/0; zoom remembered per site | yes | yes | shell-core `zoom` | L per-site memory missing; W per site from shell-core (`pages.rs`) |
| Page | Light / Dark / System | yes | yes | core | |
| App | Announcement toast, length-scaled timing | yes | yes | platform | shared `view::toast_time` |
| App | Send Feedback (GitHub issue) | no | yes | platform | |
| App | Update check (15 min + Check now) | yes | yes | shell-core `updates` | |
| App | In-app update download + install + relaunch; update pill in the column | part | part | shell-core + installer | L notify + link only; W installed copy downloads, verifies (size, SHA-256, same signer) and stages, Restart to Update, or installs itself at quit or the next plain start (before any window), no prompts; outcome in Settings › About (`self_update`); Restart to Update above the column's foot once staged |
| App | Links from other apps land in the front window; default browser; one instance | yes | yes | platform | |
| App | Little Copper (Ctrl+Alt+N, Open in Copper) & Air Traffic Control rules (Mac #208) | no | part | core `air_traffic`, shell-core `bring_in` | W New Window rule → tab |
| App | Task Manager: memory, CPU, Sleep, End Process (Mac #227) | no | yes | shell-core `tasks` | |
| App | Session never overwritten by a half-built launch | yes | yes | core `store` | |
| App | Restore previous session (command) | no | yes | core has the file | |
| App | Crash records, `copper crashes`, About › Diagnostics | part | part | shell-core `crash` | web-process faults only, no panic capture |
| App | Welcome / onboarding + "Pick a look" + What's New card after update (Mac #223) | no | yes | shell-core `updatenews` | |
| App | Anonymous daily ping (`copper.exowatt.com/ping`, Privacy › Usage switch) (Mac #222) | yes | yes | core `ping`, shell-core `ping` | |
| App | Morning page: Settings › General › Morning page (`daily.url`, empty = off); the first launch, return to Copper or wake after `daily.hour` (default 3, local) opens it as the active tab or brings back the tab showing it, once a day (Mac #198) | yes | yes | core settings `daily.*`, shell-core `daily` | L wake = logind PrepareForSleep (Flatpak talks to login1); W wake = PBT_APMRESUMEAUTOMATIC (Modern Standby may not send it) |
| App | Keyboard shortcuts list in About | no | yes | platform | |
| App | Launch watchdog, traffic lights, column scroll bounce, menu-bar menus | mac | mac | — | AppKit / SwiftUI |
| Cloud | Settings › Cloud: Connect (link code / join link / pairing code), by hand, pinned cert, TOFU | yes | yes | copper-cloud `link`, `tls` | |
| Cloud | Sign in / Create account; Continue with Google (PKCE); password form folded by server flag | yes | yes | copper-cloud `sso`, shell-core `cloud` | |
| Cloud | `copper://cloud/join` deep link starts SSO; typed join link offers "Join Copper Cloud — HOST" | yes | yes | shell-core `cloud/join` | |
| Cloud | Pair another device (code, copy, countdown, revoke); pair from a `cp_` code | yes | yes | copper-cloud | |
| Cloud | Sync switches: spaces, settings, bookmarks, tabs, history; Personal canvas | yes | yes | copper-cloud `sync` | |
| Cloud | Spaces + kept tabs + folders sync; every pin syncs, two on one site too (`extra`); pins re-key; unfiled duplicate Saved tabs folded (Mac #237, #285) | yes | yes | copper-cloud `merge`/`intent`, shell-core `adapter` | |
| Cloud | Intents (overwrite only what changed here), pull-first; a reconnect pushes edits made offline (Mac #275) | yes | yes | copper-cloud `intent` | |
| Cloud | Brake (>10 unfiled/removed asks) as a column card | part | part | copper-cloud `held` | modal question, not a card |
| Cloud | Settings sync (9-key allowlist), bookmarks merge | yes | yes | core `CLOUD_SETTINGS_KEYS` | |
| Cloud | "On your other devices" card | yes | yes | copper-cloud | |
| Cloud | History push/pull; Clear History / Forget page delete on the cloud too | yes | yes | shell-core `history_cleared/forgot` | fixed in copper-linux 0.6.0 |
| Cloud | Settings › Cloud › Delete history on cloud (span + site) | yes | yes | copper-cloud `delete`, shell-core `cloud::eraser` | |
| Cloud | Sign out, rename device, log card, SSE reconnect, 401 signs out | yes | yes | copper-cloud | |
| Cloud | Model keys from the cloud, shown as the source | part | yes | copper-mcp `intelligence::merge` | L has no Intelligence page |
| Addons | Agent sidebar ⌘E filled from the cloud; width drag; hidden slot keeps running | yes | yes | core `addons` | |
| Addons | Fetch / verify / stage; check at launch, 6 h, update check | yes | yes | copper-cloud `addons` | |
| Addons | Install offer in the update pill; ⌘K "Install <name>"; Remind Me Later | part | part | platform | toast instead of pill on both |
| Addons | Fallback to the agent pane after load failure / 3 crashes, reason shown | part | part | core `addons/state` | reload on crash only |
| Addons | Built-in agent when no addon | no | yes | shell-core `chat` | L placeholder text |
| Addons | Settings › Extensions › Addons (list, use, remove, check); dev folder + Reload | yes | yes | core | |
| Addons | Bridge `copper.*`: info, settings, identity, storage, fetch, oauth, openUrl, page | yes | yes | core `addons/bridge` | bridge.js byte-identical |
| Addons | Bridge `copper.agent.*` + `agent` event | no | yes | core bridge, shell-core chat | L "no native agent yet" |
| Addons | Bridge `copper.voice.*` + `voice` event, ⌃⇧D into the addon | no | no | needs Voice | shared `run()` answers `bad_request` as the Mac |
| Addons | `oauth.authorize` in its own window | yes | part | core | W uses a tab |
| Agent links | Settings › Agents › Your agents: per-app cards, token, grants, recent calls, Revoke | no | no | copper-mcp (to add) | |
| Agent links | Outbound link stream (hello / heartbeat / backoff), Jev progress over the link, `copper link` CLI | no | no | copper-mcp (to add) | |
| Passwords | OS store save / fill / forget | yes | yes | copper-creds `store` | L Secret Service, W Credential Manager |
| Passwords | Offer to save after a sign-in that took; offer to update a changed password | yes | yes | copper-creds `offer`, shell-core `watch` | |
| Passwords | Fill only on click; list under the box; merged sources | yes | yes | shell-core `vault` | |
| Passwords | Sites never asked (Forget / Forget all); no save/fill in private tabs | yes | yes | shell-core | |
| Passwords | Sign-ins inside iframes | no | no | pagejs relay, shell-core `watch` | relay is main-frame only |
| Passwords | Google / Microsoft name-first sign-in pages fill the picked account (`fillName` → Next → sign in) | yes | yes | pagejs `forms` | ahead of the Mac (the Mac still says "Couldn't find the sign-in fields") |
| Passwords | Accounts popup (key door, ⇧⌘Y, search, Fill / Copy / Open) | no | no | shell-core `vault::all_credentials` | data there, no UI |
| Passwords | Two-step code rows (Bitwarden / 1Password TOTP) | yes | yes | copper-creds `totp` | |
| Passwords | Fill two-step codes on their own after a pick (setting) | yes | yes | shell-core `watch` | |
| Passwords | Two-step codes for OS-store logins (Add code) | no | no | copper-creds `store` | |
| Passwords | Suggest strong password; save first, fill new + confirm; offer to save a typed new password | no | no | copper-creds, pagejs `relay.js` | |
| Passwords | Identity / card autofill rows; "Fill addresses and cards" switch | yes | yes | shell-core `view` | L switch missing |
| Passwords | Custom-field rows; most-used usernames on any email box | no | no | shell-core `watch` | |
| Passwords | Bitwarden: connect, lock / unlock / sign out / sync, authenticator + YubiKey code | yes | yes | copper-creds `bitwarden` | |
| Passwords | Bitwarden: email code + new-device code (interactive `bw login`) | part | part | copper-creds `bitwarden` | one-shot login only |
| Passwords | Bitwarden: API-key sign-in; stay unlocked between launches; auto-lock 5/15/60/Never | yes | yes | copper-creds, shell-core `forms::autolock` | L no auto-lock, stay-unlocked off |
| Passwords | 1Password via `op` (app / password / service account), vault for new logins | yes | yes | copper-creds `onepassword` | |
| Passwords | 1Password extension sign-in / app link (native messaging) | mac | mac | — | needs WebExtensions + native messaging |
| Passwords | BotPass source (pair, unlock, fill) | yes | part | copper-botpass | W fills, no pairing card; not on Mac |
| Passwords | Save new passwords to (chooser); Agent access (share everything + per item) | yes | yes | shell-core | |
| Passwords | `browser_sign_in`, `browser_autofill` card / identity / field + CLI | yes | yes | shell-core `forms/mcp` | |
| Passwords | `browser_autofill kind=new-password` | no | no | shell-core `forms/mcp` | needs strong password |
| Passwords | Passwords list: search, add, show, copy, remove; re-auth before show / export | part | part | shell-core `vault` | no Windows Hello / polkit gate |
| Passwords | CSV import / export | yes | yes | copper-import `passwords_csv`, shell-core `forms::csv` | L unwired |
| Passwords | Copper's own passkeys (page authenticator, picker, Settings list) | no | part | pagejs (to add) | W Windows Hello only; L removes WebAuthn |
| Passwords | Bitwarden passkeys switch (Settings › Passwords › Bitwarden, off by default): sign in with the vault's passkeys, save new ones there | yes | yes | creds `passkey` + `bitwarden::passkeys`, pagejs `forms/passkeys.js`, shell-core `forms::passkeys` | Mac: Bitwarden's own extension. L/W: Copper's page authenticator signs with the vault's keys (ES256) after a check naming site and account (L a sheet; W Windows Hello, else Copper's question; several: a chooser); counters written back. L Copper is the only authenticator (WebKitGTK has none), create refused while Bitwarden is locked; W what the vault doesn't answer falls through to WebView2's own WebAuthn. Agents refused on both (a tab not in front) |
| Agents | Loopback MCP server, bearer, Origin check, `--mcp-stdio` bridge | yes | yes | copper-mcp | |
| Agents | Settings › Agents: switch, status, port, token, Copy config / stdio config | yes | yes | shell-core `agents` | W port not typed |
| Agents | Copy prompt / Copy /jev / install command; `copper setup` for phi, Claude Code | no | no | shell-core, copper-mcp `cli` | |
| Agents | The Mac's tool catalogue (one-line descriptions, a third smaller; canvas tools beyond create/join once a canvas is in use; op shapes with the first `canvas_read`) (Mac #181) | yes | yes | copper-mcp `catalogue` | leaves out what the ports don't do: frames, autofill new-password, Jev vision |
| Agents | `browser_history`, `browser_bookmarks`, `browser_spaces`, `browser_downloads` (+ `copper downloads`) (Mac #181) | yes | yes | copper-mcp `state_tools`, `downloads` | `spaces move` takes only the caller's own tab; 1 in 10 popup downloads missed from the opener's list in e2e |
| Agents | `browser_mouse_click_xy`; `browser_handoff` bar (Show / Done / Not now, the call waits) (Mac #181) | yes | yes | copper-mcp, shell-core `agents/handoff` | L no urgency hint; W bar unseen on real Windows |
| Agents | `browser_vault_save` / `browser_vault_note` + `copper bitwarden save -` / `note -` (Mac #136) | yes | yes | copper-creds `bitwarden/save` | other `copper bitwarden` ops not yet |
| Agents | `browser_handle_dialog`, `browser_file_upload` (+ drop on `ref`), `browser_pdf_save`, `browser_network_requests`, `browser_cookies`, `browser_permissions`; CLI hover/select/scroll/wait/back/forward/upload/dialog/pdf (Mac #181) | yes | yes | copper-mcp `page_tools`, `dialogs`; engine | L no folder uploads |
| Agents | Page tools say what really happened: `browser_evaluate` awaits Promises / takes an expression (compact JSON), covered or hidden clicks are errors naming what's in the way, unfilled fields, unknown keys, no history, absurd numbers refused (Mac #181) | yes | yes | copper-mcp `tools`, pagejs | no `:hover` check, no drag "page did not change", no scroll-lazy full-page shots |
| Agents | An all-digit tab id (8+ digits or a leading zero) is an id (Mac #125) | yes | yes | copper-mcp `agent_tabs::reading` | |
| Agents | A login or custom field fills only on the exact address it was saved for (scheme, host, port; bare loopback never agent-filled); keyring / Credential Manager keep protocol + port (Mac #181) | yes | yes | copper-creds `origin`, shell-core `forms/mcp` | |
| Agents | Every agent fill and the account list fill only while the page is still the origin they started on (Mac #181) | yes | yes | pagejs `Call::at`, shell-core `watch` | fills go to the main frame only |
| Agents | A tab-less agent reads but never changes the user's tab; `browser_close` closes only its own; a named tab that closes mid-call fails the call (Mac #181) | yes | yes | copper-mcp `agent_tabs` | |
| Agents | A one-time code fill sends its form; Agents-folder cards / identities count as shared; an unshared account says where to share it; page titles one quoted line; page text fenced as untrusted (Mac #181) | yes | yes | pagejs, copper-creds, copper-mcp | |
| Agents | Agents work inside frames (`[frame=f2]`, `f2:e7`, `frame` arg); Copper's page scripts in an isolated world (Mac #181) | no | yes | pagejs `World::Agent`, mcp `frames`, engine `PageView::frames` | L iframe lines only, frames refused, scripts stay in page world; W CDP frames + `CopperAgent` world |
| Agents | `browser_read` (1–12 pages or search with DDG→Bing fallback, arrival wait, research guide) + agent coverage loop (`Fill in missing rows`) (Mac #231) | yes | yes | copper-mcp `read`, shell-core `chat/coverage` | L no built-in agent chat UI |
| Agents | `copper shot --size WxH --scheme light\|dark` viewport & colour scheme pose (Mac #203) | no | yes | copper-mcp `screenshot`, `shot`, engine `PageView::pose` | L engine returns unsupported |
| Agents | `voice_status`, `voice_transcript` | no | no | needs Voice | |
| Agents | `browser_take_screenshot` / `copper shot` of any part: element (`ref`, `selector`), `region`, whole page; `padding`; `scale` 1–4 (HD); `filename` folder → `copper-YYYYMMDD-HHMMSS.png` | yes | yes | copper-mcp `screenshot`, `shot`; engine `PageView::capture` | Same schema, rules and answer as the Mac. HD is re-rendered: L for an agent's background tab (backstage lens: page laid out k× bigger at k× zoom for the snapshot), the tab on screen is enlarged and says `Upscaled`; W by CDP `clip.scale` (the tab on screen too, may show for a frame). `frame` (+ selector) is refused on both: no frame addressing yet |
| Agents | A secret Copper filled (password, one-time code, card number/code, vault field) never reads back: placeholder in every read path (snapshot, text, find, evaluate, console, network, Jev/extract, screenshots, errors, agent pane, timeline); `browser_sign_in` only into a real shown password box beside the same account | yes | yes | copper-mcp `secrets`, pagejs `forms/sign_in.js`, `page/helper.js`, `jev/fast.js` | Same two layers as the Mac (copper-browser/Copper#188): structural placeholder + per-tab in-memory scrubber |
| Agents | Who is calling, per-caller agent tabs, backstage paints, announce each call | yes | yes | copper-mcp, shell-core | |
| Agents | CLI page verbs, `signin`, `autofill`, `cloud-history` | yes | yes | copper-mcp `cli` | |
| Agents | CLI `run --vision/--model/--strategy/--json-run` | no | no | copper-mcp `ultrafast` | |
| Agents | CLI `intelligence`, `claude`, `link`, `bitwarden`, `session`, `crashes`, `listen` | part | part | copper-mcp `Host::control` | `intelligence`, `claude`, `pins`, `downloads` and `bitwarden save/note` work on both; the rest need lanes |
| Agents | Headless mode | yes | no | platform | L weston; low value on W |
| Jev | Jev mode switch, ultrafast loop, page trail | yes | yes | copper-mcp `ultrafast`, pagejs `trail` | |
| Jev | TypeSafe key in Settings (+ Get a key); text model picker | yes | part | copper-core `intelligence` | W no text-model row |
| Jev | Fast mode + strategies (literal / burst / paste / watch / lean) | yes | no | copper-mcp `ultrafast` | shared; no Settings switch, `jevFast` in intelligence.json |
| Jev | What Jev sees (auto / marks / box / pixels), `json` trace | no | no | copper-mcp `ultrafast`, `shot` | |
| Jev | The Mac's loop (Mac #181, #182): one-edit typing + Return in a lone search box, values the goal states typed without a model (fast model first), waits for the page's own requests (engine log), second look under the 80% floor → unsure, payments/forms sent once, question goals end DONE on the answer found (`answer` + `snippet`), covered controls left out, four empty scrolls stop, shadow DOM + same-origin frames, human checks hand back, sponsored links skipped, `private: true`; `browser_click` waits for a late navigation | yes | yes | copper-mcp `ultrafast`, `ultrafast/{rules,net,strategies}`, pagejs `jev/*` | no picture loop (box / pixels); L guesses request kinds from address + type |
| Jev | SIGN_IN / AUTOFILL controls inside a run | yes | no | shell-core `jev_extras` | |
| Jev | Text helper over the Claude account | yes | yes | copper-mcp `claude`, shell-core `AppHost::claude_ask` | |
| Driving | Drive events; "X is driving" pill + Stop; Stop refuses 30 s | yes | yes | copper-mcp `drive` | |
| Driving | Warm ring inside the page edge; per-tab hand badges | part | yes | platform | L no ring |
| Driving | "Let it back in" (end refusal early) | yes | yes | shell-core `Agents::resume_hand` | |
| Driving | Driver card (who, goal, steps, clock), Details timeline, concurrent band, Driver Timeline ⌥⌘J | no | part | shell-core `chat/transcript` | W card, no Details |
| Agent pane | ⌘E chat with in-process tools, model pill, activity row, markdown, nested Jev, Stop | no | yes | shell-core `chat` | W built-in web UI `agent-ui/`; L unwired |
| Agent pane | Page chip + suggestions, `/jev` toggle, tool rounds (cloud max_turns), error callouts | no | yes | shell-core `chat` | |
| Agent pane | Ask About This Page ⌘⇧E | no | no | platform | Ctrl+Shift+E is New canvas off-Mac |
| Agent pane | Your other MCP servers (`mcp.json`, `server__tool`), Open / Reload | no | no | copper-mcp (client to add) | |
| Agent pane | "Sign in with Claude" empty state | no | yes | shell-core `claude::sign_in` | W built-in `agent-ui/` (wait, Cancel, failure); L pane unwired |
| Intelligence | Settings › Intelligence page | part | part | copper-mcp `intelligence` | L no Claude lane row; W no text model / Voice |
| Intelligence | API-key lane: gateway key + address, tier picker, model names | yes | yes | copper-mcp `intelligence` | L env / file only |
| Intelligence | Claude account sign-in (OAuth PKCE, refresh) + Claude lane inference | part | yes | copper-mcp `claude`, shell-core `claude` | W Settings › Intelligence Use › Claude account (Sign in with Claude, paste the code, Sign out); L `copper claude signin` only, no Settings row |
| Intelligence | Check (one ask per lane) | yes | yes | copper-mcp `intelligence::check` | |
| Intelligence | Prompt cache marks; keys from Copper Cloud | yes | yes | shell-core `chat/wire`, copper-cloud | L Jev one-shots only |
| Voice | Dictation into the composer, ⌃⇧D, Listen live transcript, model download | no | no | platform STT + copper-mcp `Transcript` | needs whisper.cpp / ONNX |
| Voice | Phonon-2 Core ML runner | mac | mac | — | Core ML / Neural Engine |
| Canvas | Canvas page `copper://canvas/<id>`, Personal, local canvases, Yjs store, live room, status line, theme | yes | yes | shell-core `canvas`, copper-cloud `canvas` | same canvas-app commit c425198 |
| Canvas | New Canvas ⌃⇧E; Personal Canvas ⌘⇧O | part | yes | shell-core | L New makes a shared canvas when signed in |
| Canvas | ⌘K: Open Canvas · name, New Shared, Share, Join | no | yes | W `rank::canvas_offers` → shell-core | |
| Canvas | Canvas door at the sidebar foot (Personal / Invitations / My / Shared), dot, row menu | no | yes | W `canvas/door.rs`, `copy.rs` → shell-core | biggest L gap |
| Canvas | Rename / Delete / Leave (door + tab menu) | no | yes | W `canvas/ops.rs` → shell-core | |
| Canvas | Canvas mark favicon, "Canvas · name" pill, joins Saved, one tab per canvas | part | yes | shell-core `serve` | |
| Canvas | Share sheet (links, people search, invite, members, resend / withdraw) | no | yes | W `canvas/share.rs` → shell-core | L: MCP only |
| Canvas | Join links (`copper://` + `https://<cloud>/join/`), pending join kept until sign-in | part | yes | shell-core `join` | L no https intercept, no pending |
| Canvas | Invite pill, Invitations list; mentions inbox (pill, badge, mark read), OS notification | no | yes | W `inbox.rs`, `pills.rs` → shell-core | |
| Canvas | Chat panel, send @mentions / assignment notices | yes | yes | shell-core `host` | |
| Canvas | Checklists, comments, assignees, timeline, comment threads (page) | yes | yes | canvas-app bundle | |
| Canvas | Live frames + posters; frames on sites that forbid embedding | part | part | engine | no XFO bypass |
| Canvas | MCP canvas tools, paged read, screenshot waits for settled, staged ready-wait | yes | yes | shell-core `canvas::mcp` | `canvas_list.invitations` on both |
| Canvas | "Switching from Chrome" canvas after import | yes | yes | shell-core `land_chrome_canvas` | W Move in's "Open the Chrome guide" |
| Canvas | Xos whiteboard insert (`copper://canvas/insert`) | no | no | shell-core `canvas::xos` (to add) | |
| Canvas | Easel → canvas import | mac | mac | — | easels only existed on the Mac |
| Calendar | Calendar peek on the Google Calendar pin (next 4 meetings, Join links, clock) | yes | yes | shell-core `calendar`, copper-calendar | |
| Calendar | Meetings source | part | part | copper-calendar `feeds` | iCal feeds instead of EventKit (mac) |
| Settings | ⌘, panel; ten pages in four groups; blurbs | part | yes | platform | L 9 pages (no Spaces), no groups/blurbs |
| Settings | Reopens at last page; open at a row (deep link) | part | yes | core `SETTINGS_PAGE` | L no deep link |
| Settings | Search (typo-tolerant, grouped), opens folded rows, ⌘F, ↑↓↩, Esc clears | part | yes | W `search.rs` → shell-core | L adw search: titles only |
| Settings | ⌘W closes Settings; typing starts a search | no | yes | platform | |
| Settings | Asks before destructive actions | part | yes | platform | |
| Settings | General: default browser, appearance, interface size, page frame, Move in, bring in history, Downloads folder, Ask where (Mac #228) | part | yes | core | W square page corners, interface size scales all chrome; L no history bring-in/Ask where/size/frame |
| Settings | Shortcuts page: rebind, clear, reset, Reset All (Mac #224) | no | yes | shell-core `shortcuts` | |
| Settings | General: Correct spelling as you type | no | part | core `AUTOCORRECT` | engine spellcheck is the stand-in |
| Settings | Tabs: sidebar, show, ⌃Tab order, swipe, sleep, archive, calendar feeds | part | part | core | swipe inert on both |
| Settings | Spaces page: pick, name, look, profile, icon, colours, adjust, delete | part | part | shell-core | no look / adjust on either |
| Settings | Extensions: Chrome extensions manager (CWS link/ID CRX3 install, Load unpacked, enable/disable, Remove, options) | mac | yes | shell-core `extensions` | L WebKitGTK has no WebExtensions; W WebView2 `ICoreWebView2Profile7` |
| Settings | Agents: ⌘E context + tool rounds; agent apps; other MCP servers; terminal setup | part | part | copper-mcp | W has context + rounds |
| Settings | Passwords: fill codes, fill addresses/cards, offer passkeys, Bitwarden passkeys, CSV | part | part | shell-core | Copper's own passkeys only |
| Settings | Privacy: block lists (Ads/Trackers/Cookies/Regional/Custom), block on this site, Usage ping, forget camera/mic, clear history / cookies / cache (Mac #211, #222) | yes | yes | shield, core | |
| Settings | About: identity, Send Feedback, Diagnostics, shortcuts, Updates | part | part | platform | L check + link only |
| Move in | One sheet: choose → working → summary; keeps running when closed | yes | part | copper-import | |
| Move in | Chrome, Edge, Brave, Chromium, Vivaldi, Firefox, Zen, Opera, Helium, Comet (Mac #212) | yes | yes | copper-import `browsers`, `firefox` | Opera GX / side profiles & Flatpak/Snap Firefox not handled |
| Move in | Arc sidebar (spaces, pins, folders) + ATC rules & archived tabs (Mac #218) | n/a | part | copper-import `arc` | W imports ATC rules; archived tabs read in shared crate |
| Move in | Safari, Dia | mac | mac | — | Mac-only browsers |
| Move in | Bookmarks, history, open tabs → sleeping spaces, profile picker | yes | yes | copper-import | |
| Move in | Passwords from the browser's store | yes | no | copper-import `passwords` | W by design: CSV export only |
| Move in | Export files: passwords CSV, bookmarks HTML | no | part | copper-import | no bookmarks-HTML parser in Rust |
| Move in | Cookies (stay signed in), localStorage | no | part | copper-import (to add) | W one-shot from a Mac Copper: `tools/signins/mac-*.py` → sealed `import\*.dpapi`, read at start-up (`signins.rs`); no IndexedDB, no UI |
| Move in | Extensions, passkeys | mac | no | — | depend on extensions / passkey store |
| Move in | Counts before moving; second move adds only new; "Work (Chrome)" clash | part | part | copper-import | tabs duplicate on a rerun |
| Move in | Locked-card access explanation | mac | part | — | TCC is macOS; L/W show keyring / in-use errors |
| Extensions | Install from the Chrome Web Store, popups, pages, worker, native messaging, manager | mac | part | shell-core `extensions` | W CRX3/CWS + Load unpacked + WebView2 manager; native messaging not ported |
| Signing | Release signing keeps OS grants | mac | part | CI | W optional Authenticode |

## Mac-only, in one line each

- **See-through window (Mac #202), arrow keys that no longer beep (#130), an agent's tab that no longer flashes on a desktop switch (#129), Core Animation space slides and motion (#183, #185, #186), App Nap pacing for tab share (#124), Safari's version in the user agent (#184)**: AppKit / Core Animation / macOS behaviour with no counterpart off the Mac.
- **Folders survive a second window (#128)**: both ports have one window.
- **Menu bar, Dock, traffic lights, scroll bounce, launch watchdog**: AppKit / SwiftUI.
- **Chrome extensions on Linux**: WebKitGTK 2.52 has no WebExtensions API. (Windows is *not* Mac-only: WebView2 supports extensions.)
- **1Password extension sign-in / app link**: needs WebExtensions with native messaging.
- **Phonon-2 speech model**: Core ML on the Neural Engine; another STT is needed elsewhere.
- **Calendar from EventKit**: iCal feeds do the same job off the Mac.
- **Safari and Dia as Move in sources; Easel → canvas import; TCC locked cards; Touch ID gates; signing-tied grants**: macOS-only software or frameworks.

## Keeping this current

- A Mac PR with a user-visible change gets a row here (or an update to one), in the same week.
- Shared logic goes in copper-linux's toolkit-free crates first; Linux and Windows then wire it. A feature only one platform has is a smell — move its logic down.
- Re-audit: `git log --since=<last audit> fork` in the Mac repo, one row per entry that a user would notice, then update the commit at the top.
