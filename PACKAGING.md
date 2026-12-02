# Packaging

All packaging runs on native Arch Linux x86_64 with the toolchain from [BUILD.md](BUILD.md). In the paths below, `<version>` is the `version` in `Cargo.toml`.

## Formats

| Target | Format | Tool | Status |
|---|---|---|---|
| Arch Linux x86_64 | Portable archive `typerr-<version>-arch-linux-x86_64.tar.gz` | `packaging/build-arch.sh` | Working |
| Arch Linux x86_64 | Pacman package `typerr-<version>-1-x86_64.pkg.tar.zst` | `packaging/build-arch.sh` (makepkg) | Working |
| Windows x64 | Portable ZIP `typerr-<version>-windows-x86_64.zip` | `packaging/build-windows.sh` (cargo-xwin) | Working |
| Windows x64 | Per-user installer `typerr-<version>-setup.exe` | `packaging/build-windows-installer.sh` (NSIS) | Working |

Every script also updates `dist/SHA256SUMS`, keeping existing entries for the other platform. `dist/` and `target/` are generated and ignored by git.

## Before You Package

1. Bump `version` in `Cargo.toml`, then run `cargo build` so `Cargo.lock` picks it up. Every visible version label and package name derives from it.
2. Write `packaging/release-notes-v<version>.md` (earlier releases have one each).
3. Install packaging tools:
   ```sh
   sudo pacman -S --needed base-devel python desktop-file-utils file tar gzip zstd
   ```
   For Windows, set up cargo-xwin as in [BUILD.md](BUILD.md#building-for-windows). The installer needs `makensis` (native, through `MAKENSIS`, or project-local under `target/windows-tools/nsis/` run with Wine).
4. Remove any cross-target overrides from your Cargo config; the Arch script requires a native host build.
5. Set `TYPERR_RELEASE_TAG=v<version>` to make the scripts refuse a mismatched tag.

Each script runs format, strict Clippy, tests, and release builds itself (`CARGO_BUILD_JOBS` defaults to 2), so a separate release build is not needed.

## Package

```sh
export TYPERR_RELEASE_TAG=v<version>
bash packaging/build-arch.sh              # portable archive + pacman package
bash packaging/build-windows.sh           # Windows ZIP
bash packaging/build-windows-installer.sh # setup.exe, built from the ZIP payload
```

Outputs, in `dist/`:
- `typerr-<version>-arch-linux-x86_64.tar.gz`
- `typerr-<version>-1-x86_64.pkg.tar.zst`
- `typerr-<version>-windows-x86_64.zip`
- `typerr-<version>-setup.exe`
- `SHA256SUMS`

Staging files and build evidence go to `target/packaging/arch.*` and `target/packaging/windows.*`.

What the scripts guarantee:
- `packaging/export-settings.py` copies `settings.json` without `name` and `course`, so a builder's profile never ships. Never stage `scores.db`, its sidecar files, logs, or `avatar.png`.
- Notices: font OFL files, word-list provenance, Rust standard-library licenses, and every locked dependency's license are collected by `packaging/collect-notices.py`. Crates without a license file use supplements listed in `packaging/notices.json`; a new dependency without one fails packaging until reviewed. Typerr's own code has no declared license (`packaging/LICENSE-STATUS.txt`); do not assign one.
- The binary's `--version` output and architecture are checked against `Cargo.toml` before packaging.

Install layout: the pacman package puts the binary and default `settings.json` in `/usr/lib/typerr/` (settings is in pacman's backup list), links `/usr/bin/typerr`, and adds a desktop entry and hicolor icon. The Windows installer installs per user under Local AppData Programs with Start Menu and desktop shortcuts and an uninstaller; it keeps an existing `settings.json` on reinstall and uninstall. The shipped usage text is `packaging/README.md` (Arch) and `packaging/windows/README.md`.

## Signing

Nothing is signed. The Windows ZIP and installer are unsigned, and the pacman package is not GPG-signed. The updater relies on `SHA256SUMS` and GitHub's asset digests over HTTPS, not publisher signatures.

## Verify the Package

1. `cd dist && sha256sum --check SHA256SUMS`
2. Arch portable: `tar -xzf typerr-<version>-arch-linux-x86_64.tar.gz && ./typerr-<version>-arch-linux-x86_64/typerr`
3. Arch package, only in a disposable environment or with the user's approval: `sudo pacman -U dist/typerr-<version>-1-x86_64.pkg.tar.zst`, then run `typerr`.
4. Windows: extract the ZIP or run the installer on a real Windows machine, launch, and check the footer version. Cross-compilation and ZIP checks do not prove Windows runtime behavior.
5. Use scratch `XDG_DATA_HOME`/`LOCALAPPDATA` values so checks don't touch real score history. Record what was and was not verified in [TRACKER.md](TRACKER.md).

## Distribution

Releases are published as GitHub Releases on https://github.com/Arik-Ahnaf/Typerr/releases, and the in-app updater depends on their exact shape:

- Tag `v<version>` matching `Cargo.toml`, marked stable (not prerelease).
- Attach all four packages plus `SHA256SUMS`, with exactly the generated file names, to the same release. Upload every asset before the release becomes latest; the updater rejects incomplete releases.
- Never reuse or repoint the legacy `v1.0.0` release, which contains 0.1.0 packages.
- Use `packaging/release-notes-v<version>.md` as the release body.

Publishing a release triggers `.github/workflows/discord-release.yml`, which announces it on Discord. Producing packages does not authorize publishing them; agents tag, upload, or publish only when the user asks. See [UPDATING.md](UPDATING.md) for how installed copies consume releases.
