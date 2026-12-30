# Tracker

> **Agents: do not read this file unless it is truly necessary.** It is a write-mostly history log. Open it only to investigate a regression, understand why a past change was made, or answer a question about project history, and then search for what you need (`grep -n "keyword" TRACKER.md`) instead of reading it top to bottom.
>
> **Writing:** after each major implementation (feature, significant fix, refactor, dependency or infrastructure change), append one entry at the **end** of this file. Take the timestamp from `date '+%Y-%m-%d %H:%M %Z'`. Never edit or reorder past entries.

<!-- Entry format. Keep the "Files" line short: main paths only. Omit "Limitations" when there are none.

## YYYY-MM-DD HH:MM TZ — Short title of what was implemented
- **What:** What changed and why, in one to three sentences.
- **Files:** Main files or modules touched.
- **Verified:** Checks actually run and their results, or "not verified".
- **Limitations:** Known gaps or follow-ups, if any.
-->

## 2026-12-03 04:28 UTC — Project documentation initialized
- **What:** Regenerated AGENTS.md, BUILD.md, and PACKAGING.md for the existing 2.2.0 codebase and created TRACKER.md. Folded the still-relevant rules from STORAGE.md, UPDATING.md, and PLAN.md into AGENTS.md/PACKAGING.md, then deleted those three files. Their full text, including the dated verification history in PLAN.md (2026-10-21 to 2026-11-24), is in git at commit 8f6806c; the uncommitted PLAN.md note "Local 2.2.0 builds — 2026-11-23" (all four 2.2.0 artifacts built on Arch, 141 tests passed, no GUI/Windows/Wayland runtime check) was not in git and is summarized here.
- **Files:** AGENTS.md, BUILD.md, PACKAGING.md, TRACKER.md; removed STORAGE.md, UPDATING.md, PLAN.md
- **Verified:** Documentation only; build and packaging commands not run. Commands and paths were checked against Cargo.toml, rust-toolchain.toml, packaging scripts, and src/settings.rs.
- **Limitations:** Signing undecided; native Windows and native Wayland runtime still unverified. packaging/README.md and packaging/windows/README.md still say course selections last only until the app closes, which is stale since persistent course choices.

## 2026-12-13 06:18 UTC — Key press sound setting
- **What:** The existing Settings "Sound" On/Off toggle now plays the bundled Mixkit key press clip on every printable key or Backspace on the Typing page. The clip is embedded and decoded once; the audio device is opened only while the setting is on, the setting applies on Save without a restart, and audio failures are logged once without affecting typing. Added rodio (playback + hound WAV only).
- **Files:** src/sound.rs, src/app.rs, src/settings.rs, sounds/, Cargo.toml, packaging (PKGBUILD `alsa-lib`, notices, READMEs)
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; `cargo test --no-fail-fast` 143 of 146 passed in a root Linux container (the 3 failures are read-only file/folder tests, which root bypasses; the 2 settings ones were confirmed to fail on main there too); clip decode unit test passes; notice collection succeeds for Linux and Windows metadata. No audio playback, GUI launch or Windows build checked.
- **Limitations:** Sound plays only on the Typing page. Confirm the Mixkit license fits redistribution before release.

## 2026-12-19 20:05 UTC — Key press sound falls back to PipeWire/PulseAudio ALSA devices
- **What:** On an Arch PipeWire setup without `pipewire-alsa`, ALSA's `default` opened the raw card, which PipeWire already held ("Device or resource busy"), so the key press sound stayed silent. When the default output fails on Linux, the app now tries the ALSA `pipewire` and then `pulse` devices.
- **Files:** src/sound.rs
- **Verified:** fmt, clippy (-D warnings) and the sound/settings unit tests pass in a Linux container. The busy-default failure was reproduced on the user's Arch machine with ffmpeg; the fallback itself was not yet heard there.

## 2026-12-20 20:25 UTC — Settings page matches the FigCraft design
- **What:** Matched the Settings frame in `Typerr.figcraft` (node 150): dropdown values are left-aligned 10px in with the chevron 10px from the right, controls are 20px tall, widths follow the design (Font size/Font family/Theme 160, Caret Style 80, Sound 78; a choice widens only if its longest option would hit the chevron, so Caret Style fits "Underline"), and Save is a 52×24 Bold 16 button with a permanent 1px border. Added the header "Tab to start a new test" hint; Tab on Settings now starts a new test, Shift+Tab still moves focus backwards through the fields.
- **Files:** src/ui/settings_page.rs, src/ui/page_host.rs, packaging/README.md, packaging/windows/README.md
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; new `settings_tab` unit test passes; `cargo test` 3 failures are the known root-container read-only tests. Launched under Xvfb (X11, isolated XDG dirs) at 700×400 and inspected screenshots of General/Caret/Sound sections and the open Caret menu; Tab opens a fresh Typing test. Not checked on Wayland or Windows.
- **Limitations:** Forward keyboard focus traversal on Settings is gone. Save's border uses the theme's pending colour, not the design's #666666. Section spacing stays a uniform 120px (design: 120/107/127). `design_references/Settings Page.png` is not yet re-exported from FigCraft.

## 2026-12-26 11:13 +06 — Selectable typing fonts
- **What:** Settings "Font family" now offers JetBrains Mono, IBM Plex Mono and DM Mono beside Google Sans Code. The choice applies to the typing text only (the rest of the UI keeps Google Sans Code) and, like font size, after a restart. Only each font's Regular face is embedded and tracked. The Google Sans Code folder was renamed to `Google-Sans-Code`.
- **Files:** src/settings.rs, src/main.rs, src/ui/typing_panel.rs, src/ui/settings_page.rs, assets/fonts/, .gitignore, packaging (notices, READMEs)
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` clean; `cargo test` 148 passed. Launched the debug build under a virtual KWin/XWayland session with isolated XDG dirs: inspected screenshots of the typing page in all four fonts, and picked and saved a font through the Settings menu. Packaging scripts and Windows not run.

## 2026-12-27 09:25 +06 — Consistent header branding and larger Tab hint
- **What:** The Score, Dashboard and Settings branding was fixed at 100% while the typing page scaled it with the window; all pages now use the typing page's scale. The "Tab to start a new test" hint was added to the Dashboard, enlarged by 20% and scaled with the header. The Score name button and Dashboard greeting follow the same scale; the greeting wraps to two lines when it would shrink below 75% and is hidden below 900px width. The Dashboard body starts lower at larger scales to clear the header.
- **Files:** src/ui/chrome.rs, src/ui/dashboard.rs, src/ui/score.rs, src/ui/settings_page.rs, src/app.rs, AGENTS.md
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, including a new test comparing branding pixels across all four pages at the four presets. Inspected headless software renders at 700×400, 1001×501 and 1920×1080. No GUI launch or Windows check.

## 2026-12-27 11:06 +06 — Multiplayer modals and new typing page icons
- **What:** Added the "Create or join a multiplayer lobby" and lobby modals from `Typerr.figcraft` (nodes 501 and 655), opened from a new broadcast button in the typing page header. Opening one resets a running test, and update offers wait until it closes. Tab, Enter and Escape work in both. Replaced the header and footer icons with the design's new set: `#` now means punctuation and `123` means numbers. The settings cog is 24px and scales with the header. Added PURPLE and SKY theme roles and four Google Sans Code Proportional faces.
- **Files:** src/ui/multiplayer.rs, src/ui/chrome.rs, src/app.rs, src/ui/theme.rs, src/main.rs, assets/icons/, assets/fonts/, themes/
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, including new keyboard/input isolation and pointer tests. Compared headless renders of both modals with the design at 700×400 and inspected 1920×1080. Launched the debug build under a virtual KWin/XWayland session and inspected the typing page. Modals were not clicked through in a live window; clipboard copy, Wayland and Windows not checked.
- **Limitations:** No multiplayer backend: Join and Start do nothing, and the lobby shows the design's sample code and players. The design has no Join screen yet.

## 2026-12-27 12:46 +06 — Multiplayer score page
- **What:** Added the multiplayer results page from `Typerr.figcraft` (node 936): placement, picture, name, relative WPM bar, WPM and accuracy per racer, with the local player's row highlighted and scrolling past six racers. The lobby's Start button now opens it with the design's sample results. Next, Retry and Tab return to the typing page as on the Score page. Added a YELLOW theme role for first place.
- **Files:** src/ui/multiplayer_score.rs, src/ui/multiplayer.rs, src/ui/score.rs, src/app.rs, src/ui/theme.rs, themes/
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, including new navigation and bar width tests. Compared a headless render with the design at 700×400 and inspected 1001×501 (ten racers, 16-character name) and 1920×1080, plus Gruvbox and VSCode. No live window or Windows check.
- **Limitations:** No multiplayer backend: results are sample data, no race runs, and nothing is saved to history. The design's new Join modal (node 808) is not built.

## 2026-12-27 12:52 +06 — Join lobby modal
- **What:** Added the "Type lobby code" modal from `Typerr.figcraft` (node 808), opened by Join in the create-or-join modal. The code field is focused on open and keeps six digits, matching the design's sample code. Until a backend exists, Join (or Enter) with a complete code opens the sample lobby under that code. PageHost gained a mode where a modal's text field and the app both receive keys.
- **Files:** src/ui/multiplayer.rs, src/ui/page_host.rs, src/app.rs
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, including new keyboard and native text field tests. Compared a headless render with the design at 700×400 and inspected 1920×1080. No live window or Windows check.
- **Limitations:** Any six digits are accepted, and the joined lobby shows the host's view with Start, because the design has no guest view.

## 2026-12-27 13:05 +06 — Multiplayer backend foundation
- **What:** Added the race server (`server/`, a Cloudflare Worker with one Durable Object per lobby) and connected the app to it. Create, Join and Start now use live lobbies of 2 to 10 players: the host's text and a shared start time go to everyone, positions are relayed during the race, and the results page fills in as racers finish. A rematch keeps the lobby. Added tungstenite for WebSockets on a background thread. Connection messages, the lobby status line, and the countdown and standings strip are undesigned placeholders.
- **Files:** server/, src/multiplayer.rs, src/app/online.rs, src/app.rs, src/ui/multiplayer.rs, src/ui/multiplayer_score.rs, tests/multiplayer_server.rs
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass; 9 server tests pass in Cloudflare's local runtime. Three app instances without windows completed a race and a rematch through `wrangler dev`, with headless renders inspected at 700×400 and 1920×1080. Secure connections and certificate rejection checked against public hosts. Notice collection succeeds for Linux and Windows metadata.
- **Limitations:** Not deployed, so `SERVER` is unset and released builds report multiplayer as unavailable. No live window, two-machine or Windows check. Results are self-reported, a dropped player cannot rejoin a running race, and other players' pictures are not sent.

## 2026-12-27 13:24 +06 — Race server deployed
- **What:** Deployed `server/` to Tars's Cloudflare account (free plan) and made its address the app's default, so multiplayer works without setup. `TYPERR_SERVER` still overrides it. The user guides now cover multiplayer and what it sends. Fixed the two-copies test command, which made both copies write to the repository's `settings.json`.
- **Files:** src/multiplayer.rs, src/app.rs, BUILD.md, README.md, packaging/README.md, packaging/windows/README.md
- **Verified:** `tests/multiplayer_server.rs` ran a two-player race through the deployed server four times, the last with the default address. `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass.
- **Limitations:** Not checked between two separate machines or on Windows.

## 2026-12-28 00:02 +06 — Race pages and Match-Updater
- **What:** Built the new multiplayer pages from `Typerr.figcraft`: guest and host race pages (1206, 1300), the Match-Updater (1202), the joining and failed modals (1098, 1483), and guest and host results (936, 1372). They replace the placeholder connection text, lobby status line and race strip. Guests now go straight to the race page, and the host starts races there with Play. Added a host-only `disband` message that closes every connection with code 4001. Long account names in the header no longer wrap.
- **Files:** src/ui/match_updater.rs, src/ui/multiplayer.rs, src/ui/multiplayer_score.rs, src/ui/chrome.rs, src/app/online.rs, src/app.rs, src/multiplayer.rs, server/src/, assets/icons/
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass; 10 server tests pass. Against a local `wrangler dev`, three app instances without windows ran a refused join, two races, a leave and a disband, and `tests/multiplayer_server.rs` passed. Compared headless renders with the design at 700×400 and inspected 1001×501 and 1920×1080 renders. No live window, two-machine, Wayland or Windows check.
- **Limitations:** The deployed race server does not have `disband` yet. Until it is redeployed, Disband is expected (from the code, not tested) to only remove the host and pass the role on.

## 2026-12-28 00:13 +06 — Race server redeployed with disband
- **What:** Deployed the `disband` message to the live race server with Tars's approval, so Disband now closes the lobby for everyone.
- **Files:** none (deployment of server/)
- **Verified:** `tests/multiplayer_server.rs` (race and disband) failed right after the deploy, when disband was still refused with 1008, then passed three times in a row against the deployed server from about a minute later.
- **Limitations:** Still not checked between two separate machines or on Windows.

## 2026-12-28 11:53 +06 — Race limit, unsaved races and lobby names
- **What:** Multiplayer results are no longer saved to local history. Every race ends 60 seconds after its start at most, in both modes, and each app sends its player's result as it stands. Progress messages now carry accuracy, so the server can fill in a racer whose app never reports; its cut-off is 5 seconds after the race ends. Names with characters the server refuses (Unicode category C) now bring up a warning, and those characters are dropped for that lobby only. Before, such players only saw a lost connection.
- **Files:** src/app/online.rs, src/app.rs, src/multiplayer.rs, src/statistics.rs, src/ui/multiplayer.rs, server/src/, tests/multiplayer_server.rs, packaging/README.md, packaging/windows/README.md
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, with new tests for the limit, the empty history and the name warning; 10 server tests pass. `tests/multiplayer_server.rs` passed against a local `wrangler dev` and the deployed server. Inspected headless renders of the warning at 700×400 and 1920×1080. No live window, two-machine, Wayland or Windows check.
- **Limitations:** The deployed server still has the old, longer cut-off and leaves out racers whose app never reports, until it is redeployed. The new server disconnects development builds from before this change when they report progress; no release has multiplayer yet. The warning modal has no design and follows the failed modal.

## 2026-12-30 10:23 +06 — Lobby modal for guests
- **What:** Guests now see the host's lobby modal (code, copy button, player count and list) from joining until the race starts, instead of only the race page. In place of Start and Cancel it says to wait for the host and that Escape leaves. A guest who becomes the host while it is open gets the host's buttons.
- **Files:** src/ui/multiplayer.rs, src/app/online.rs, src/app.rs, AGENTS.md, packaging/README.md, packaging/windows/README.md
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, with a new test for the guest's lobby. Inspected headless renders of the host and guest modals at 700×400 and 1920×1080. No live window, two-machine, Wayland or Windows check.
- **Limitations:** The guest's hint line has no design. No server change.

## 2026-12-30 10:33 +06 — Race settings in the lobby modal
- **What:** The host now sets the race type and its length (1 to 60 seconds or 10 to 500 words) in the lobby modal, from FigCraft 1698, and guests see the same row read-only as it changes. Invalid amounts turn red, dim Start and stay on the host's side. The settings start from the host's own course, which they never change. `hello` now carries the player's course, a new `settings` message replaces it, and the server adds the host's course to the lobby message. The race page's counter shows the chosen length while the host waits there.
- **Files:** src/ui/multiplayer.rs, src/app/online.rs, src/app.rs, src/multiplayer.rs, server/src/, tests/multiplayer_server.rs, AGENTS.md, packaging/README.md, packaging/windows/README.md
- **Verified:** `cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` pass, with new tests for the limits, the validation, the read-only view and clicks through the page host; 11 server tests pass. `tests/multiplayer_server.rs` passed against a local `wrangler dev`. Compared headless renders of the host, invalid and guest modals with the design at 700×400 and 1920×1080. No live window, two-machine, Wayland or Windows check.
- **Limitations:** The deployed server does not have this change. Until it is redeployed, guests see no settings, and by its code it disconnects a host who starts a race with a length outside the old presets. 2.4.0 guests leave races with such lengths and are told to update.
