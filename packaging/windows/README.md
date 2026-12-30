# Typerr for Windows x64

Typerr is a native typing test inspired by Monkeytype.

## Install

- **Installer:** run `typerr-<version>-setup.exe`. It installs for your user only, adds Start Menu and desktop shortcuts, and registers an uninstaller. Reinstalling or uninstalling keeps your `settings.json`.
- **ZIP:** extract the whole ZIP and open `typerr.exe`. Keep `settings.json` and the `notices` folder next to it.

Both are unsigned, so Windows SmartScreen may warn you before the first launch. Fonts, themes and the word list are built in, and you don't need to install a separate runtime.

## Typing

Type to begin. Backspace removes one character; Tab starts a new test at any time.

- **Modes:** left-click Words or Time to switch. Right-click a mode to pick its amount: 10, 25, 50 or 100 words, or 15, 30, 60 or 120 seconds (defaults are 50 words and 30 seconds). The timer starts on your first keystroke.
- **Punctuation and numbers:** the two toggle buttons change the generated text and can be used together.
- Your mode, amounts and toggles are saved automatically and restored the next time you open Typerr.

When a test ends, Score shows WPM, raw WPM, accuracy, consistency, time and a performance graph. Corrected mistakes still count against accuracy. **Next** starts new text and **Retry** repeats the same text.

## Multiplayer

Click the antenna icon in the header to race 2 to 10 players over the internet. **Create** opens a lobby with a six-digit code to share, and **Join** takes a code from someone else. In the lobby, the host picks a timed race of up to 60 seconds or a race of 10 to 500 words, and everyone else sees the choice. The host's punctuation and number toggles apply to everyone too. Only the host can press **Start** to open the race page and **Play** to begin the race. Everyone else stays in the lobby until the race begins, and can leave with Escape. On the race page, the header shows who joins and what happens next. After a short countdown everyone types the same text, and time runs even before your first keystroke. Every race ends after one minute at most, and the results show how far everyone got. Tab does nothing during a race, and Escape or the leave icon in the header leaves the lobby.

When you finish, the results fill in as the others do. The host can press **Start** for another race once everyone is done, and **Exit lobby** leaves. **Disband** on the race page closes the lobby for everyone. Race results are shown once and aren't saved, so they don't count in your Dashboard.

Some invisible characters, such as the joiners inside some emoji, can't be used in a lobby. If your name has any, Typerr warns you first and leaves them out for that lobby only. Your saved name doesn't change.

While you are in a lobby, your name, average WPM, race progress and race results are sent to the Typerr race server and shown to the other players. Nothing is sent unless you create or join a lobby.

## Dashboard and profile

On first launch, enter a name (1–16 characters) and press Enter or Save. Click your name in the header to open Dashboard: lifetime stats, a title based on your average WPM, personal bests for every mode and amount, a 12-month activity calendar, an all-time WPM chart, and a history plot you can filter by date, mode, amount and options. Click the Typerr logo or press Tab to go back to typing.

To change your picture, hover over it on Dashboard and click the pencil, then choose a PNG or JPG. Drag to position it, zoom with the slider or mouse wheel, and choose Save. Discard, × or Escape keeps your current picture.

## Settings

Click the cog next to your name, or press Ctrl+, to open Settings. Choose font size (8–48), the font family for the typing text (Google Sans Code, JetBrains Mono, IBM Plex Mono or DM Mono), caret style (Line, Block or Underline) and theme (Dracula, Gruvbox or VSCode), and whether a key press sound plays while you type, then click Save. The sound setting applies right away; the others take effect the next time you start Typerr. Press Tab to leave Settings and start a new test; Shift+Tab moves between the fields.

You can also edit `settings.json` directly, using the keys `font-size`, `font-family`, `caret-style`, `theme` and `sound` (`true` or `false`). Typerr reads the first file it finds in this order: your user settings file (`%LOCALAPPDATA%\typerr\settings.json`), a `settings.json` in the folder you launch from, then the one next to `typerr.exe`. If the bundled file can't be written, your changes are saved to the user settings file. Invalid JSON is reported and never overwritten.

## Your data

Completed tests are saved automatically to `%LOCALAPPDATA%\Typerr\scores.db`. Abandoned tests aren't saved. SQLite is built in, so you don't need to install it. Close Typerr before copying the database as a backup. Save errors go to `scores-errors.log` in the same folder. Your profile picture is saved as `avatar.png` in `%LOCALAPPDATA%\typerr\`.

## Updates

When Typerr starts, it checks GitHub for a newer stable release. Everything except multiplayer works offline. If an update is available, the offer waits until you aren't in the middle of a test. Choose **Upgrade and restart** to install it, or **Later** to skip it until the next launch. Downloads are verified before any files change, and your settings and score history are kept. Close any other Typerr windows before upgrading. Update errors go to `updates-errors.log` next to the score database.

Updates replace files in place, so the application folder must be writable. If an update is interrupted, start Typerr again to recover it, and don't delete the `.typerr-update` folder while that happens.

## Licenses

Third-party licenses and notices are in the `notices` folder.

## Links

Source and releases: https://github.com/Arik-Ahnaf/Typerr · Discord: https://discord.gg/FYehF2KCw4
