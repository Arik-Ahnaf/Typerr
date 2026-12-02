# Typerr

## General Description

Typerr is a native desktop typing-test app written in Rust and heavily inspired by Monkeytype. It offers Words and Time tests with optional punctuation and numbers, a Score page with measured WPM, accuracy, raw WPM, consistency, and a performance graph, a Dashboard of local history (summary, personal bests, activity calendar, WPM histogram, history plot), a Settings page, a first-launch name prompt, a profile picture editor, three bundled themes, and a startup updater that installs GitHub releases. Responsive input, accurate text layout, and smooth caret movement take priority over feature count.

It deliberately has no web technology (no HTML, CSS, JavaScript, webviews, or embedded browsers), no accounts or online sync, and no telemetry. The only network use is the startup release check and downloads the user accepts.

## Target OS / Browser

| Target | Minimum version | Architecture | Notes |
|---|---|---|---|
| Arch Linux | Rolling (current) | x86_64 | Primary development host. X11, XWayland, or Wayland session with working graphics drivers. Portable `.tar.gz` and pacman package. |
| Windows | TBD (built against the current MSVC SDK) | x64 | Cross-compiled from Arch with cargo-xwin. Portable ZIP and per-user NSIS installer. Native Windows GUI behavior must be tested on Windows itself. |

## Tech Stack

Versions come from `Cargo.toml`, `Cargo.lock`, and `rust-toolchain.toml`.

| Area | Choice | Version |
|---|---|---|
| Language | Rust, edition 2024 | pinned toolchain 1.98.1 (`rust-toolchain.toml`) |
| UI | iced, features `advanced`, `svg`, `canvas`, `image-without-codecs` | =0.14.0 |
| Build tool | cargo, always with `--locked`; `Cargo.lock` is committed | bundled with Rust |
| Build script | `build.rs` validates `themes/*.json` and generates color constants (build dependency `serde_json`) | |
| Storage | rusqlite with bundled SQLite | =0.41.1 |
| Randomness | rand (injectable seeded RNG in tests) | =0.10.3 |
| Images and dialogs | image (PNG and JPEG only), rfd native file dialog | =0.25.10, =0.17.2 |
| Updater | ureq (rustls, gzip), semver, sha2, zip, tar, flate2, tempfile | ureq =3.5.1, zip =2.6.1, tempfile =3.27.0 |
| Settings | serde_json | 1.0 |
| Testing | `cargo test` (unit tests in modules, integration tests in `tests/`) | |
| Fonts and art | Google Sans Code (static faces), Jomhuria, SVG icons, PNG wordmark, all embedded at compile time | |

Add a dependency only for a concrete need, and keep its license notice collectable for packaging (see [PACKAGING.md](PACKAGING.md)).

## Code Map

The release version lives only in `Cargo.toml`; window title, footer label, updater, and package names read it from `CARGO_PKG_VERSION`.

| Path | Responsibility |
|---|---|
| `src/main.rs` | Startup, embedded font registration, window settings, `--version` flag, app launch |
| `src/lib.rs` | Exposes the library modules below for tests |
| `src/engine.rs` | Target and entered characters, correctness, completion. No iced |
| `src/words.rs` | Embedded word list, 500-token generation, punctuation and number options |
| `src/layout.rs` | Pure measured-cell wrapping, visual lines, caret positions. No iced |
| `src/statistics.rs` | Pure timing, frozen `Score`, graph samples. No iced, no wall clock |
| `src/settings.rs` | `settings.json` loading and atomic saving, course choices, mode and amount enums |
| `src/storage.rs`, `src/storage/` | SQLite schema and checked-in SQL, typed queries, background `ScoreWriter` worker |
| `src/profile_picture.rs` | Bounded image decoding, crop geometry, atomic `avatar.png` saving |
| `src/update.rs`, `src/update/` | Release check worker, bounded HTTPS downloads, archive validation, portable replacement and pacman install |
| `src/app.rs` | Application state, page switching (Typing, Transition, Score, Dashboard, Settings), modals, input policy |
| `src/ui/page_host.rs` | Synchronous keyboard and focus forwarding, countdown and fade redraw scheduling |
| `src/ui/typing_panel.rs`, `src/ui/caret.rs` | Typing widget (measured glyphs, errors, viewport, scrolling) and caret animation |
| `src/ui/score.rs`, `src/ui/dashboard.rs`, `src/ui/dashboard/` | Score page and graph; Dashboard cards, charts, history plot |
| `src/ui/settings_page.rs`, `src/ui/settings_choice.rs` | Settings form and combo-box focus adapter |
| `src/ui/name_prompt.rs`, `src/ui/picture_prompt.rs`, `src/ui/update_prompt.rs`, `src/ui/blur.rs` | Modals and their blurred backdrop |
| `src/ui/chrome.rs`, `src/ui/sizing.rs`, `src/ui/theme.rs` | Header and footer, discrete size presets, centralized fonts and colors |
| `themes/` | Dracula, Gruvbox, VSCode palettes (source of truth for colors); see `themes/README.md` |
| `assets/` | Fonts with OFL notices, icons, word list; all compiled into the binary |
| `tests/` | `session_layout.rs` (engine, layout, viewport together), `score_storage.rs` |
| `packaging/` | Packaging scripts, PKGBUILD, NSIS script, shipped usage READMEs, release notes, license notices |

Keep the engine, layout, and statistics modules free of iced, filesystem, and network code. Keep `App::default` free of filesystem, storage, and network side effects (tests rely on it); real startup goes through `App::new`. Small structural changes are fine when this table is updated.

## Important Behaviors

These are invariants. Change one only when the user asks, and then update this section.

**Project rules**
- The app already exists. Add features and fix bugs without changing the existing UI design or the tech stack.
- The UI stays native iced. No web technology of any kind.
- Do not push, tag, or publish releases unless the user asks.
- Distinguish a compile check, an automated test, a GUI launch, screenshot inspection, and native-platform verification when reporting. Linux compiling does not mean Windows works; unit tests passing does not mean visuals are verified.

**Input**
- `PageHost` forwards keyboard and focus events synchronously, exactly once, with `Shell::publish`. Never route typing through `iced::event::listen`; its async queue dropped keystrokes during burst input.
- Process committed keyboard text once; handle Backspace separately; ignore control characters, shortcut combinations, held-Tab repeats, and modified Tab. Never synthesize text from physical key codes.
- An unmodified, non-repeated Tab starts a fresh session from Typing, Score, or Dashboard, and can cancel the Score fade. Modal keys never reach underlying pages.

**Typing rules**
- Every test generates exactly 500 space-separated tokens (499 spaces, no trailing space). Numbers replaces one word in each group of ten with 0–9999; punctuation appends one of `, . ! ? ; :` to one token in each group of four.
- Positions are character indices, not byte offsets. Every printable character consumes one position, even when wrong; a wrong character at a space, or a space at a letter, advances and is incorrect. Show the expected glyph in the error color, and mark wrong spaces visibly.
- Backspace removes one character, across word boundaries, and does nothing at position zero. Completion is terminal.
- Words mode (startup default, targets 10/25/50/100, default 50) finishes when the final character of the target word is entered, right or wrong. Time mode (15/30/60/120 s, default 30) starts on the first accepted character, uses monotonic time, keeps running while unfocused, and finishes at the deadline. Exhausting the buffer finishes either mode.
- Right-click a mode to open its amount menu; left-click switches mode with its remembered amount. Mode, both amounts, punctuation, and numbers save to `settings.json` (`course`) automatically when changed, and restore on launch as a fresh test.

**Layout and caret**
- Show at most four whole rows, the bottom one at 50% opacity when more text follows. After each completed line, the next line becomes the top row. Wheel scrolling inspects whole lines; the next edit or resize returns to the active line.
- Wrapping uses the renderer's measured font metrics. Never estimate glyph width from font size. Text, error marks, and caret share one layout result.
- The caret moves over 100 ms with `inOut(1.25)` easing from its current position; it snaps on session replacement, resize, metric changes, and focus loss. No blinking. Styles are Line (default), Block, and Underline.

**Score**
- Timing starts on the first accepted character and freezes at completion or the exact Time deadline. WPM = retained correct characters / 5 / minutes; Raw = all retained characters / 5 / minutes. Accuracy counts every printable attempt, so corrected mistakes still count. Consistency = clamp(100 × (1 − stddev / mean), 0, 100) of characters per second over one-second intervals.
- Typing crossfades to Score over 300 ms (smoothstep); pointer input is ignored during the fade. Next gives new text, Retry the same text.

**Persistence** (details in [STORAGE.md](STORAGE.md))
- One summary per completed test is saved to `scores.db` in the user data directory, through one background worker, at the Typing-to-Transition boundary. Abandoned tests, target text, and graph samples are never stored. Never overwrite a corrupt or unknown-version database. Never block the UI on SQLite.
- `settings.json` lookup: user config (`$XDG_CONFIG_HOME/typerr/` or `~/.config/typerr/`, `%LOCALAPPDATA%\typerr\` on Windows), then the working directory, then beside the executable. Saves are atomic, keep unrelated keys, fall back to the user config folder when the original is read-only, and never overwrite malformed JSON.
- Font size, theme, and caret style apply after restart. Font family and sound are saved but have no runtime effect yet.

**Sizing**
- Window minimum and startup size is 700 × 400 logical pixels. `src/ui/sizing.rs` picks one of four discrete presets (100%, 125% above 1000 × 500, 150% at 1400 × 800, 200% at 1800 × 1000; both axes must pass). Within a preset, sizes are fixed and only positions follow the window. Header branding, account button, and greeting keep fixed sizes.

**Updater** (details in [UPDATING.md](UPDATING.md))
- At most one stable-release check per launch, honoring stored HTTP 403/429 cooldowns. Offers wait until the user is not mid-test. Downloads require SHA256SUMS and exact asset names. Pacman installs go through authenticated pacman only. Never offer the legacy v1.0.0 release (it contains 0.1.0 packages).

## Design References

The design is the source of truth for visuals; do not copy its measurements into these docs.

- Figma file (link below). Main frames: Typing `54:22`, Score `59:3`, Dashboard `86:50`, Settings `91:26`, Name prompt `122:10`, Picture editor `143:15`, Settings Save `159:12`, history plot `197:12`.
- `design_references/` holds PNG exports of the Typing, Score, Dashboard, Settings, and picture-editor pages and charts. Images whose name ends in "Outline" only mark layout areas; never render their colored rectangles.
- The developer also keeps the app's design file in their local `~/Documents` folder.
- Colors come only from `themes/*.json` through `src/ui/theme.rs`. Editing a palette requires a rebuild.

## When to Use the Other Docs

| Read this | When you are |
|---|---|
| [BUILD.md](BUILD.md) | Setting up the environment, running the app, running checks or tests, or making a build |
| [PACKAGING.md](PACKAGING.md) | Producing an installer or bundle, signing, or preparing a release or deployment |
| [STORAGE.md](STORAGE.md) | Changing the database schema, SQL queries, data paths, or score saving |
| [UPDATING.md](UPDATING.md) | Changing the startup updater, release validation, or installation and recovery |
| [themes/README.md](themes/README.md) | Adding or changing a theme palette |
| [TRACKER.md](TRACKER.md) | Almost never. Only to investigate a regression, understand why a past change was made, or answer a question about project history. Search it (for example with `grep -n "keyword" TRACKER.md`); do not read it top to bottom. |
| [PLAN.md](PLAN.md) | Almost never. Frozen history from before TRACKER.md (to 2026-11-24), including dated verification records. Search it like TRACKER.md and never append to it. |

## Project Links

| Resource | Link | Use it for |
|---|---|---|
| Repository | https://github.com/Arik-Ahnaf/Typerr | Source, issues, pull requests |
| Releases | https://github.com/Arik-Ahnaf/Typerr/releases | Published packages; the updater reads the latest stable release |
| Design | https://www.figma.com/design/80x3SZRgeqDp8xOz7FzGdU/Typerr?node-id=0-1 | UI layouts and assets |
| Twitter (footer link) | https://x.com/ArikAhnaf1 | Opened by the footer button |
| Discord (footer link) | https://discord.gg/FYehF2KCw4 | Opened by the footer button; GitHub workflows post pushes and releases there |

## Rules for These Documents

1. **Read only what the task needs.** Read BUILD.md or PACKAGING.md only when the task involves building or packaging.
2. **Do not read TRACKER.md routinely.** Open it only when history is truly necessary, and search for the relevant entries rather than reading the whole file. Tracker entries describe the past; check the current code before trusting them.
3. **Log every major implementation in TRACKER.md.** After completing a major feature, fix, refactor, or infrastructure change, append one entry to the end of TRACKER.md in the format described at its top. Get the timestamp from the system (`date '+%Y-%m-%d %H:%M %Z'`); never guess it. You can append without reading the file, for example with `cat >> TRACKER.md <<'EOF'`. Small edits, typo fixes, and work in progress do not get entries.
4. **Leave AGENTS.md, BUILD.md, and PACKAGING.md alone unless they are stale.** Edit them only when what they say is no longer true, such as a changed command, a new dependency, a new target, or a moved link. Fix the stale part only. Never add progress notes, achievements, or feature write-ups to them; that history belongs in TRACKER.md.
