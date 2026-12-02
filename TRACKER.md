# Tracker

> **Agents: do not read this file unless it is truly necessary.** It is a write-mostly history log. Open it only to investigate a regression, understand why a past change was made, or answer a question about project history, and then search for what you need (`grep -n "keyword" TRACKER.md`) instead of reading it top to bottom.
>
> **Writing:** after each major implementation (feature, significant fix, refactor, dependency or infrastructure change), append one entry at the **end** of this file. Take the timestamp from `date '+%Y-%m-%d %H:%M %Z'`. Never edit or reorder past entries.
>
> History before this file (to 2026-11-24) is in [PLAN.md](PLAN.md), which is frozen.

<!-- Entry format. Keep the "Files" line short: main paths only. Omit "Limitations" when there are none.

## YYYY-MM-DD HH:MM TZ — Short title of what was implemented
- **What:** What changed and why, in one to three sentences.
- **Files:** Main files or modules touched.
- **Verified:** Checks actually run and their results, or "not verified".
- **Limitations:** Known gaps or follow-ups, if any.
-->

## 2026-12-02 18:36 UTC — Project documentation regenerated
- **What:** Rewrote AGENTS.md as a concise wiki (stack, code map, invariants, design references, links, document rules), rewrote BUILD.md and PACKAGING.md to be version-agnostic, and created TRACKER.md for the existing codebase. PLAN.md is now frozen history; UPDATING.md now points new verification notes here. The previous long-form AGENTS.md, with per-feature specs and Figma measurements, remains in git history at commit 8f6806c.
- **Files:** AGENTS.md, BUILD.md, PACKAGING.md, TRACKER.md, UPDATING.md
- **Verified:** Documentation only; build and packaging commands taken from the scripts and not run.
- **Limitations:** Minimum supported Windows version is undetermined. On main, Cargo.toml is still 2.1.0 while v2.2.0 is already published on GitHub.
