# Packaging

All packaging runs on native Arch Linux x86_64. The scripts read the version from `Cargo.toml` (2.3.0 at the time of writing; `<version>` below). They never install or publish anything.

## Formats

| Target | Format | Tool | Status |
|---|---|---|---|
| Arch Linux x86_64 | Portable archive `typerr-<version>-arch-linux-x86_64.tar.gz` | `packaging/build-arch.sh` | Working |
| Arch Linux x86_64 | Pacman package `typerr-<version>-1-x86_64.pkg.tar.zst` | `packaging/build-arch.sh` (makepkg) | Working |
| Windows x64 | Portable ZIP `typerr-<version>-windows-x86_64.zip` | `packaging/build-windows.sh` (cargo-xwin) | Working (cross-built; native runtime unverified) |
| Windows x64 | Per-user installer `typerr-<version>-setup.exe` | `packaging/build-windows-installer.sh` (NSIS) | Working (unsigned) |

All outputs go to `dist/` together with `dist/SHA256SUMS`. Staging and build evidence go to `target/packaging/`. Both directories are generated and gitignored.

## Before You Package

1. Make sure the checks in [BUILD.md](BUILD.md#checks) pass (the scripts rerun them).
2. Bump `version` in `Cargo.toml` and refresh `Cargo.lock` (`cargo build --locked` will fail until it matches; run `cargo update -p typerr` once).
3. Install the packaging tools:

   ```sh
   sudo pacman -S --needed base-devel python desktop-file-utils file tar gzip zstd
   ```

   For Windows, also complete the cargo-xwin setup in [BUILD.md](BUILD.md#building-for-windows-from-arch). The installer needs `makensis`; set `MAKENSIS`, or the script finds native `makensis` or project-local NSIS under `target/windows-tools/nsis/` and runs it with Wine.
4. Remove any cross-target overrides from Cargo config before the Arch build.
5. For a release, set `TYPERR_RELEASE_TAG=v<version>`; `build-arch.sh` and `build-windows.sh` fail if it does not match `Cargo.toml`.

## Package

```sh
bash packaging/build-arch.sh               # portable tar.gz + pacman package
bash packaging/build-windows.sh            # Windows ZIP
bash packaging/build-windows-installer.sh  # setup.exe from the ZIP payload (run after the ZIP)
```

Each package stages the checkout's `settings.json` through `packaging/export-settings.py`, which strips the builder's `name` and `course`. Never stage `avatar.png`, `scores.db` (or its sidecars), or logs.

Third-party notices are gathered by `packaging/collect-notices.py` from the locked dependency graph, with supplemental files from `packaging/notices/` (provenance in `packaging/notices.json`). A new dependency without a notice fails packaging until it is reviewed. Typerr declares no application licence; the packages record that fact without assigning one.

Package layout:
- Pacman: executable and `settings.json` in `/usr/lib/typerr/` (settings in pacman's backup list), `/usr/bin/typerr` symlink, desktop entry, hicolor icon, docs in `/usr/share/doc/typerr/`, notices in `/usr/share/licenses/typerr/`.
- Portable archive and ZIP: executable, `settings.json`, user README, and `notices/` in one folder.
- Installer: installs per user under Local AppData Programs with Start Menu and desktop shortcuts and an uninstaller; reinstall and uninstall keep an existing `settings.json`.

## Runtime Dependencies

Linux (declared in `packaging/arch/PKGBUILD`): `glibc`, `gcc-libs`, `libx11`, `libxcursor`, `libxi`, `libxrandr`, `libxkbcommon`, `libxkbcommon-x11`, `wayland`, `libglvnd`, `vulkan-icd-loader`, `libxcb`, `alsa-lib` (key press sound; PipeWire and PulseAudio work through their ALSA plugins). Optional: `polkit` with a graphical agent (in-app pacman upgrades), `xdg-desktop-portal` or `zenity` (profile picture chooser), `xdg-utils` (footer links). The portable archive bundles none of these.

Windows: the C runtime is linked statically; only system DLLs and graphics drivers are needed.

## Signing

Not signed. Neither the Windows executable/installer nor the Arch package is signed; signing is an open decision.

## Verify the Package

1. `cd dist && sha256sum --check SHA256SUMS`
2. Arch: extract the archive and run `./typerr-<version>-arch-linux-x86_64/typerr`, or install with `sudo pacman -U dist/typerr-<version>-1-x86_64.pkg.tar.zst` in a disposable environment (not the developer host) and run `typerr`.
3. Windows: on a real Windows machine, extract the whole ZIP and open `typerr.exe`, or run the installer; confirm the title shows the right version, then uninstall.
4. Archive and launch checks do not prove clean-machine installs, pacman upgrades, native Wayland, or native Windows behaviour; report exactly what was checked.

## Distribution

Releases are GitHub Releases on `Arik-Ahnaf/Typerr`, and the in-app updater depends on this contract:

- Tag `v<version>` matching `Cargo.toml` and the version inside every asset (`typerr --version` and the Windows PE resource come from Cargo).
- Attach all four assets and `SHA256SUMS` to the same stable (non-prerelease) release, with exactly the generated filenames. Upload every asset before marking the release latest; the updater rejects incomplete releases.
- Never reuse the historical v1.0.0 tag, which contains a 0.1.0 binary and must never be offered as an upgrade.
- Release notes live in `packaging/release-notes-v<version>.md`.
- Publishing a release triggers `.github/workflows/discord-release.yml`; pushes to `main` trigger `discord-push.yml` (secrets `DISCORD_WEBHOOK_URL` and `CHANGELOG_WEBHOOK_URL` are set in GitHub).

Agents publish only when the user asks.

Portable-update recovery: if an interrupted update leaves the executable missing, run the retained helper from `.typerr-update` with `--typerr-recover <install-folder> <install-folder>/.typerr-update` (absolute paths). Do not delete `.typerr-update` while an update or recovery is running.
