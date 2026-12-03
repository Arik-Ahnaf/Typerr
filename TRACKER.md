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
