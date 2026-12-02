# Build

Commands come from the repository's scripts and were last recorded passing on native Arch Linux x86_64 (see the tracker history). The development host is Arch Linux; the Windows build is cross-compiled from it.

## Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust toolchain | 1.98.1, pinned by `rust-toolchain.toml` (with rustfmt and clippy) | `sudo pacman -S --needed rustup`, then `rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy` |
| C compiler and base tools | Arch `base-devel` | `sudo pacman -S --needed base-devel` (compiles bundled SQLite; no system SQLite needed) |
| Graphics and windowing libraries | current Arch packages | `sudo pacman -S --needed libx11 libxcursor libxi libxrandr libxkbcommon libxkbcommon-x11 wayland libglvnd vulkan-icd-loader libxcb` |
| Windows cross-compile (optional) | cargo-xwin 0.23.1, MSVC target | see [Building for Windows](#building-for-windows) |
| Icon regeneration (optional) | librsvg, imagemagick | only after editing `assets/icons/typerr-logo.svg` |

Running the app needs a graphical session (X11, XWayland, or Wayland) and working graphics drivers. Linux file selection in the picture editor uses the desktop's `xdg-desktop-portal` backend, or `zenity` as a fallback. Footer links need `xdg-utils` and a browser. The first build needs network access or a populated Cargo cache.

## Setup

```sh
git clone https://github.com/Arik-Ahnaf/Typerr.git
cd Typerr
```

No environment variables are required to build or run. Fonts, icons, the word list, and theme colors are compiled into the binary. Editing `themes/*.json` requires a rebuild; editing `settings.json` only requires a restart.

## Run in Development

```sh
cargo run --locked
```

`cargo run` uses the repository's `settings.json` (working directory) unless a user settings file exists. Dev builds optimize the image codecs and tiny-skia so the picture editor stays responsive.

To keep manual testing away from your real data, point the data and config folders at a scratch directory:

```sh
XDG_DATA_HOME=/tmp/typerr-data XDG_CONFIG_HOME=/tmp/typerr-config cargo run --locked
```

To test XWayland specifically: `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./target/release/typerr`.

`./target/debug/typerr --version` prints `Typerr <version>` and exits without opening a window, database, or network connection.

### Runtime settings

`settings.json` is looked up in the user config folder (`$XDG_CONFIG_HOME/typerr/` or `~/.config/typerr/`, `%LOCALAPPDATA%\typerr\` on Windows), then the working directory, then beside the executable. Keys:

| Key | Values | Default |
|---|---|---|
| `font-size` | number, 8–48 | 16 |
| `theme` | `Dracula`, `Gruvbox`, `VSCode` (case-insensitive) | Dracula |
| `caret-style` | `Line`, `Block`, `Underline` (case-insensitive) | Line |
| `font-family`, `sound` | saved by Settings; no runtime effect yet | Google Sans Code, false |
| `name` | 1–16 characters; written by the first-launch prompt | none (prompt shows) |
| `course` | `mode` (`Words`/`Time`), `words` (10/25/50/100), `seconds` (15/30/60/120), `punctuation`, `numbers`; written automatically | Words, 50, 30, false, false |

The checked-in `settings.json` is the packaged default (packaging strips `name` and `course`). Score history and logs live in the user data folder; see [STORAGE.md](STORAGE.md).

## Checks

Run from the repository root. `CARGO_BUILD_JOBS=2` matches the packaging scripts and keeps memory use reasonable.

| Check | Command |
|---|---|
| Format | `cargo fmt --all -- --check` |
| Lint | `cargo clippy --locked --all-targets -- -D warnings` |
| Test | `cargo test --locked` |
| Windows lint (optional) | `cargo xwin clippy --locked --release --target x86_64-pc-windows-msvc --all-targets -- -D warnings` (also run by `packaging/build-windows.sh`) |

Use `cargo fmt --all` only when you intend to reformat. Tests use temporary or in-memory databases and never touch real history. Tests and builds do not verify GUI behavior; launch the app for that.

## Release Build

```sh
cargo build --locked --release
```

Output: `target/release/typerr`

## Building for Windows

Cross-compile from Arch with cargo-xwin, Clang, and LLD:

```sh
sudo pacman -S --needed clang lld llvm python
cargo install --locked --version 0.23.1 cargo-xwin
rustup target add --toolchain 1.98.1 x86_64-pc-windows-msvc
bash packaging/build-windows.sh
```

The script runs the native checks, Windows-target Clippy, and an MSVC release build with a static C runtime, then packages a ZIP (see [PACKAGING.md](PACKAGING.md)). The first run downloads the Microsoft SDK and CRT into `target/xwin/`; rerun after transient download failures. Embedding the executable icon needs `llvm-rc` on `PATH`, or its path in `LLVM_RC`. A checkout may also hold project-local tools under `target/windows-tools/`, which the scripts detect automatically.

Output: `target/x86_64-pc-windows-msvc/release/typerr.exe`

Cross-compiling does not verify native Windows behavior; test on Windows before claiming it works there.

## App Icons

`assets/icons/typerr-logo.svg` is the logo source. The checked-in `typerr-logo.rgba` (window icon) and `typerr-logo.ico` (Windows) need no tools during normal builds. After changing the SVG, regenerate both with `bash packaging/generate-icons.sh`.

## Troubleshooting

- Missing compiler or components: run `rustup show` and repeat the toolchain install.
- Lockfile mismatch: update `Cargo.lock` deliberately with the dependency change. Never delete it or drop `--locked`.
- Linker or library error: install the package that provides the named library.
- Display or renderer error: check the graphical session and graphics drivers.

For installers, bundles, and releases, see [PACKAGING.md](PACKAGING.md).
