# Typerr v2.2.0

## What's new

### Dashboard overhaul

- The Dashboard body is now a native scrollable, matching the 700 × 589 Figma design. Profile, summary cards, bests, and charts scroll together while the branding, greeting, Settings cog, and Home target stay fixed.
- The two placeholder chart images have been replaced with native Canvas charts using Typerr's own palette and Google Sans Code.
- The **activity calendar** shows the last twelve calendar months of completed tests by UTC day, with Monday-first weeks, month labels, four intensity levels, and hover tooltips showing date and test count.
- The **all-time WPM histogram** now has adaptive twelve-bin counts and hover range/count tooltips. The All-time WPM heading was removed to give the chart more vertical breathing room (card height 106 → 122 px).
- Summary card statistics are vertically centred within their 100 px card.

### Discord release notifications

- Added a Discord webhook notification step for new releases.

## Fixes

- Corrected Dashboard statistics alignment and chart spacing.
- Fixed header alignment at large window sizes so scaled typing controls share the correct preset row with the branding and account elements.

## Downloads

| File | Platform |
|---|---|
| `typerr-2.2.0-arch-linux-x86_64.tar.gz` | Arch Linux — portable archive |
| `typerr-2.2.0-1-x86_64.pkg.tar.zst` | Arch Linux — pacman package |
| `typerr-2.2.0-windows-x86_64.zip` | Windows x64 — portable ZIP |
| `typerr-2.2.0-setup.exe` | Windows x64 — per-user installer |

Verify downloads with `SHA256SUMS`.
