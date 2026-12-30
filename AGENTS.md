# Typerr

## General Description

Typerr is a native desktop typing-test app written in Rust, heavily inspired by Monkeytype. It offers Words and Time modes with optional punctuation and numbers, a Score page with measured WPM/raw/accuracy/consistency and a graph, a Dashboard of local history (summary, personal bests, activity calendar, WPM histogram, filterable history plot), a Settings page, first-launch name and profile-picture editing, selectable themes and caret styles, and a GitHub-release startup updater. Responsive input, accurate measured text layout, and smooth caret movement take priority over feature count.

The foundation is complete (current version is in `Cargo.toml`, 2.4.0 at the time of writing). Do not change the tech stack or core behaviour unless a task requires it, and do not expand scope beyond what the user asked for. The UI is native only: no HTML, CSS, JavaScript, webviews, or embedded browsers.

## Target OS / Browser

| Target | Minimum version | Architecture | Notes |
|---|---|---|---|
| Arch Linux | Rolling (current) | x86_64 | Primary development host. X11/XWayland verified natively; native Wayland not yet verified |
| Windows | 10/11 (TBD minimum) | x64 | Cross-compiled from Arch (MSVC target). Native Windows runtime not yet verified |

## Tech Stack

| Area | Choice | Version |
|---|---|---|
| Language | Rust, edition 2024 | 1.98.1, pinned in `rust-toolchain.toml` |
| UI | iced (`advanced`, `svg`, `canvas`, `image-without-codecs`) | =0.14.0 |
| Build tool | cargo, always with `--locked`; `Cargo.lock` is committed | bundled with Rust |
| Storage | rusqlite with bundled SQLite | =0.41.1 |
| Updater | ureq (rustls, gzip), semver, sha2, zip, tar, flate2, tempfile | see `Cargo.toml` |
| Images / dialogs | image (png, jpeg only), rfd native file dialog | =0.25.10, =0.17.2 |
| Audio | rodio (`playback`, `hound` WAV decoding only; ALSA on Linux, WASAPI on Windows) | =0.23.0 |
| Multiplayer | App: tungstenite (WebSocket over the updater's rustls), serde. Server: TypeScript on Cloudflare Workers with a SQLite-backed Durable Object, free plan | =0.30.0; see `server/package.json` |
| Other | rand (word generation, seeded in tests), serde_json (settings, multiplayer messages; build-time theme validation), unicode-properties (multiplayer names) | =0.10.3, 1.0, =0.1.4 |
| Testing | `cargo test` (unit tests in modules, integration tests in `tests/`) | |
| Packaging | makepkg, cargo-xwin, NSIS | see [PACKAGING.md](PACKAGING.md) |

Add a dependency only for a concrete need; pin versions the same way and keep dependency notices collectable (packaging fails on unreviewed notices).

## Code Map

| Path | Responsibility |
|---|---|
| `src/main.rs` | Updater bootstrap, settings/theme load, font registration, window setup, app launch |
| `src/app.rs` | App state and messages: Typing/Transition/Score/MultiplayerScore/Dashboard/Settings pages, modes, countdown, course options, modals |
| `src/app/online.rs` | Lobby and race state: connects the multiplayer worker to the modals, typing page and results |
| `src/engine.rs` | Pure typing engine: target, entered characters, correctness, completion (no iced) |
| `src/words.rs` | Embedded word list (`assets/words/english.txt`, 200 words) and 500-token generation with punctuation/numbers |
| `src/layout.rs` | Pure measured-cell wrapping, visual lines, caret and separator positions (no iced) |
| `src/statistics.rs` | Pure timing, frozen `Score`, WPM/raw/accuracy/consistency, graph samples (no iced) |
| `src/settings.rs` | `settings.json` load/save, `Profile`, `Course`, `Mode`, allowed amounts, config paths |
| `src/sound.rs` | Optional key press sound: embedded `sounds/*.wav` clip decoded once, audio device opened only while the setting is on |
| `src/storage.rs`, `src/storage/` | `ScoreStore`, background `ScoreWriter` worker, checked-in parameterized `*.sql` queries, schema v1 |
| `src/update.rs`, `src/update/` | Updater worker; `release.rs` (GitHub API, HTTPS limits), `archive.rs` (validation/extraction), `install.rs` (portable replace, pacman, recovery) |
| `src/multiplayer.rs` | Multiplayer messages and the background WebSocket worker (no iced) |
| `src/profile_picture.rs` | Bounded image decode, EXIF orientation, crop geometry, atomic `avatar.png` save |
| `src/ui/` | Native widgets: `typing_panel`, `caret`, `page_host` (synchronous input forwarding, redraw scheduling), `chrome` (header/footer), `score`, `dashboard/` (cards, `charts`, `plot`), `settings_page`, `name_prompt`, `picture_prompt`, `update_prompt`, `multiplayer` (create, join, name warning, joining, failed and lobby modals, host buttons), `match_updater` (header message on the race page), `multiplayer_score` (race results page), `blur`, `sizing` (window presets), `theme` |
| `server/` | Race server: `src/index.ts` (routes, lobby codes, rate limit), `src/room.ts` (one Durable Object per lobby), `src/protocol.ts` (messages and validation), `test/` |
| `build.rs` | Validates `themes/*.json` and generates colour constants; Windows icon/version resource via `llvm-rc` |
| `themes/` | Dracula, Gruvbox, VSCode palettes (shared schema; sources in `themes/README.md`) |
| `sounds/` | Embedded key press sound (Mixkit free sound effect) |
| `assets/` | Embedded fonts (Google Sans Code, Jomhuria, and the typing fonts JetBrains Mono, IBM Plex Mono, DM Mono, with OFL notices), icons/SVGs, word list |
| `tests/` | `session_layout.rs` (engine + layout + viewport), `score_storage.rs` (SQLite) |
| `packaging/` | Build/package scripts, PKGBUILD, NSIS script, notices, shipped user READMEs, release notes |
| `design_references/` | PNG renders of each page; used together with the Figma file |

## Important Behaviors

**Architecture**
- Keep the engine, layout, and statistics modules pure (no iced, no I/O). Text, error markers, and the caret all use the same measured layout; measure the font through iced's renderer, never estimate advances from font size.
- `PageHost` forwards keyboard and focus events synchronously with `Shell::publish`. Do not route typing through `iced::event::listen` (its async queue dropped keystrokes in burst tests). Redraws are requested only while something is animating or a countdown deadline is due.
- `App::default` performs no filesystem, database, or network access (tests rely on it); `App::new` does the real initialization.
- Add pages by separating page state and view; no generic routing framework or empty placeholder pages.

**Typing**
- Every test generates 500 space-separated tokens. Numbers replace one word per group of ten (0–9999); punctuation appends one of `, . ! ? ; :` to one token per group of four. Each token counts as one word.
- Every printable input consumes one position, correct or not (spaces included). Backspace removes exactly one character, across word boundaries. Completion is terminal. Committed text is processed exactly once; never synthesize text from key codes.
- Words mode (10/25/50/100, default 50) finishes on the final character of the target word; Time mode (15/30/60/120 s, default 30) starts on first input, uses monotonic time, and keeps running while unfocused. Exhausting the buffer finishes either mode. Completion freezes input and crossfades to Score over 300 ms.
- Unmodified, non-repeated Tab restarts at any time (including during the fade). Right-click a mode to open its amount menu. Score's Next makes new text, Retry reuses the target.
- Viewport: four whole rows at most; after each completed line the next becomes the top row; a 50% opacity preview row only when more text follows; wheel scrolling inspects in whole lines until the next accepted edit or resize.
- Caret: 100 ms `inOut(1.25)` movement retargeted from its current position; snaps on reset, resize, font change, and focus loss; Line/Block/Underline styles; no blink.

**Scoring and history**
- WPM = retained correct chars / 5 / minutes; Raw counts all retained chars; accuracy counts every printable attempt (deleted mistakes still count); consistency is based on per-second speed variation. Details and tests live in `src/statistics.rs`.
- Exactly one record is saved per completed test, at the Typing-to-Transition boundary, through the single background writer, which drains on normal shutdown. Abandoned tests, target text, graph samples, and profile data are never stored.
- Never block the UI on SQLite. Never overwrite or delete a corrupt or unsupported database; log and keep typing working. Future schema migrations must preserve data. Tests must never touch the real user database.
- Dashboard data (summary, eight bests, histogram, 12-month UTC activity, history plot) is read in one worker transaction, queued after pending saves. Missing data shows N/A; no data is ever fabricated.

**Settings and profile**
- `settings.json` keys: `font-size` (8–48, default 16), `font-family` (typing text only: Google Sans Code/JetBrains Mono/IBM Plex Mono/DM Mono, case-insensitive, default Google Sans Code), `caret-style`, `theme` (Dracula/Gruvbox/VSCode, case-insensitive, default Dracula), `sound`, `name` (1–16 chars), and `course` (`mode`, `words`, `seconds`, `punctuation`, `numbers`). Unknown keys are preserved.
- Lookup order: user config file, then working directory, then beside the executable. Writes are atomic; if the original location is unwritable, a merged copy goes to the user config dir. Never overwrite malformed JSON.
- Settings page edits apply only on Save, and take effect after restart, except `sound`, which applies on Save. When on, each printable key or Backspace on the Typing page plays the clip (overlapping, never blocking input); an audio device failure is logged once and typing continues silently. Course choices save automatically when a control changes them, never on typing or redraws.
- The avatar is saved as a 512 × 512 `avatar.png` in the user config dir; inputs are capped (20 MiB, 8192 px per axis).

**Multiplayer**
- `src/multiplayer.rs` and `server/src/protocol.ts` describe the same messages; change them together. A breaking change needs a new path version (`/v1/rooms`), because older apps stay in use.
- The app uses the server in `TYPERR_SERVER`, or else the deployed one (`SERVER` in `src/multiplayer.rs`). It connects only when the user creates or joins a lobby.
- The deployed server is live for every released app. Deploy only when the user asks, and never rename or remove it.
- Lobbies hold 2 to 10 players and exist while somebody is connected. The longest-connected player is the host, and only the host can start a race or disband the lobby. The host's app generates the text when the race starts.
- The lobby modal holds the race settings: time (1 to 60 seconds) or words (10 to 500), starting from the host's own course. Guests can only read them. The host cannot leave the modal with Start while the amount is invalid, and only valid settings are sent. Punctuation and numbers come from the host's own course. The lobby message carries the settings of whoever is host; without them (a 2.4.0 host or an older server) guests see no settings and the app sends no changes.
- Everyone sees the lobby modal with its players. The host leaves it for the race page with Start and begins each race with Play; guests get no buttons there and stay until the race starts or they leave with Escape. Typing, Tab and options do nothing there until the race runs. The Match-Updater shows the countdown and lobby news, with a name chip only when the message is about a player.
- A race runs from the shared start (4 s countdown) rather than the first key, ignores Tab and option changes, and is left with Escape, the header's leave button, Dashboard or Settings. Races are never saved to local history, and the host's course never replaces the player's saved one.
- Every race ends at most 60 seconds after its start (`RACE_SECONDS` in both `src/multiplayer.rs` and `server/src/protocol.ts`), whatever its course. The app then sends the player's result as it stands. The server waits 5 more seconds and fills in anyone missing from their last progress report.
- The server refuses names with Unicode category C characters. The app warns the player and drops those characters for that lobby only; the saved name never changes.
- Typing stays local; positions go out at most twice a second. Results are ranked by WPM, then accuracy, and are self-reported (no cheat protection).
- The room must survive hibernation: keep its state in storage or socket attachments, never in fields.

**Updater**
- At most one stable-release check per launch against `Arik-Ahnaf/Typerr`, honouring the persisted HTTP 403/429 cooldown (`update-check-retry-at`). Check errors are silent (logged only). Offers wait until no test is running.
- Downloads require the exact platform/version asset, a `SHA256SUMS` entry, and safe archive contents. Portable installs use a journal, backups, and a helper process with recovery; pacman installs go through `pkexec pacman -U` only. Never weaken signature policy or replace package-owned files directly.
- `typerr --version` must stay side-effect free (packaging and the updater rely on it).

**Runtime data locations**

| Data | Linux | Windows |
|---|---|---|
| Settings fallback, `avatar.png` | `$XDG_CONFIG_HOME/typerr/` (or `~/.config/typerr/`) | `%LOCALAPPDATA%\typerr\` |
| `scores.db`, `scores-errors.log`, `updates-errors.log`, `update-check-retry-at`, `updates/` | `$XDG_DATA_HOME/typerr/` (or `~/.local/share/typerr/`) | `%LOCALAPPDATA%\Typerr\` |

Use isolated `XDG_DATA_HOME`/`XDG_CONFIG_HOME` (or `LOCALAPPDATA`) when launching the app for manual checks, so real history and settings are untouched.

**Verification and safety**
- Be precise about evidence: a compile check, an automated test, a GUI launch, a screenshot inspection, and native-platform verification are different things. Linux builds do not prove Windows support; unit tests do not prove visual behaviour.
- Never package a builder's `name`, `course`, `avatar.png`, `scores.db`, or logs.
- `.env` (gitignored) holds `GITHUB_PAT` for local use. Never commit it or print its value. The app does not read it.
- Do not commit, push, tag, or publish releases unless the user asks.

## Design References

The Figma file is the source of truth for visuals; `design_references/*.png` are renders of the same pages. Colourful rectangles in frames named "Outline" only mark layout areas and must not be drawn. Page bodies scale through the discrete presets in `src/ui/sizing.rs` (100/125/150/200%); the header branding and "Tab" hint use the typing page's scale on every page.

| Page | Figma node |
|---|---|
| Typing | `54:22` |
| Score | `59:3` (graph `94:66`) |
| Dashboard | `86:50` (history plot `197:12`) |
| Settings | `91:26` (Save button `159:12`) |
| Name setter modal | `122:10` |
| Profile picture modal | `143:15` |
| Multiplayer modals | `501` (create or join), `808` (join), `1098` (joining), `1483` (join failed), `655` (lobby), `1698` (race settings) in `Typerr.figcraft` |
| Race page | `1206` (guest), `1300` (host), `1202` (Match-Updater) in `Typerr.figcraft` |
| Multiplayer score | `936` (guest), `1372` (host), `1007` (rows) in `Typerr.figcraft` |

## When to Use the Other Docs

| Read this | When you are |
|---|---|
| [BUILD.md](BUILD.md) | Setting up the environment, running the app, running checks or tests, or making a build |
| [PACKAGING.md](PACKAGING.md) | Producing an installer or bundle, signing, or preparing a release or deployment |
| [TRACKER.md](TRACKER.md) | Almost never. Only to investigate a regression, understand why a past change was made, or answer a question about project history. Search it (for example with `grep -n "keyword" TRACKER.md`); do not read it top to bottom. |

`themes/README.md` documents palette sources and role mappings. `packaging/README.md` and `packaging/windows/README.md` are the user guides shipped inside the packages; keep them in step with user-visible behaviour.

## Project Links

| Resource | Link | Use it for |
|---|---|---|
| Repository | https://github.com/Arik-Ahnaf/Typerr | Source, issues, releases (the updater reads releases from here) |
| Design | https://www.figma.com/design/80x3SZRgeqDp8xOz7FzGdU/Typerr?node-id=0-1 | UI layouts and assets; source of truth for visuals |
| Twitter / X | https://x.com/ArikAhnaf1 | In-app footer link |
| Discord | https://discord.gg/FYehF2KCw4 | In-app footer link; release and push notifications |

## Rules for These Documents

1. **Read only what the task needs.** Read BUILD.md or PACKAGING.md only when the task involves building or packaging.
2. **Do not read TRACKER.md routinely.** Open it only when history is truly necessary, and search for the relevant entries rather than reading the whole file. Tracker entries describe the past; check the current code before trusting them.
3. **Log every major implementation in TRACKER.md.** After completing a major feature, fix, refactor, or infrastructure change, append one entry to the end of TRACKER.md in the format described at its top. Get the timestamp from the system (`date '+%Y-%m-%d %H:%M %Z'`); never guess it. You can append without reading the file, for example with `cat >> TRACKER.md <<'EOF'`. Small edits, typo fixes, and work in progress do not get entries.
4. **Leave AGENTS.md, BUILD.md, and PACKAGING.md alone unless they are stale.** Edit them only when what they say is no longer true, such as a changed command, a new dependency, a new target, or a moved link. Fix the stale part only. Never add progress notes, achievements, or feature write-ups to them; that history belongs in TRACKER.md.
