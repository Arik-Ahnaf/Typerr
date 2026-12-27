# Build

## Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust toolchain (rustup) | 1.98.1 with `rustfmt` and `clippy` (pinned by `rust-toolchain.toml`) | `sudo pacman -S --needed base-devel rustup` |
| C compiler | from `base-devel` | builds bundled SQLite; no system SQLite package needed |
| ALSA headers | `alsa-lib` with `pkgconf` | `sudo pacman -S --needed alsa-lib pkgconf`; needed on Linux for the key press sound (other distributions: `libasound2-dev` or `alsa-lib-devel`) |

```sh
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
```

The development host is native Arch Linux x86_64. Running the app needs a graphical session (X11/XWayland or Wayland) and working graphics drivers; the runtime libraries are listed in [PACKAGING.md](PACKAGING.md#runtime-dependencies). First builds need network access or a populated Cargo cache.

## Setup

Run everything from the repository root:

```sh
git clone https://github.com/Arik-Ahnaf/Typerr.git typerr && cd typerr
```

No configuration is required. Fonts, icons, the word list, and theme colours are compiled in. An optional `settings.json` in the working directory sets startup options (see "Settings and profile" in [AGENTS.md](AGENTS.md#important-behaviors)); restart the app to apply edits. Editing `themes/*.json` requires a rebuild.

## Run in Development

```sh
cargo run --locked
```

`./target/debug/typerr --version` prints the version and exits without opening a window, database, or network connection.

To keep your real history and settings untouched during manual checks, launch with isolated data directories:

```sh
XDG_DATA_HOME=$(mktemp -d) XDG_CONFIG_HOME=$(mktemp -d) cargo run --locked
```

To test XWayland specifically: `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./target/release/typerr`.

Development builds optimize the `image`, codec, and tiny-skia crates (see `Cargo.toml`) so image loading and modal blur stay responsive.

## Checks

Use `--locked` on every cargo command; if the lockfile must change, change it deliberately with the dependency edit. `CARGO_BUILD_JOBS=2` matches the packaging scripts.

| Check | Command |
|---|---|
| Format | `cargo fmt --all -- --check` |
| Lint | `cargo clippy --locked --all-targets -- -D warnings` |
| Test | `cargo test --locked` |
| Debug build | `cargo build --locked` |

Tests use in-memory or temporary SQLite databases and fixture directories; they never touch real user data. Passing tests and builds do not verify native GUI behaviour.

## Multiplayer Server

`server/` needs Node.js 22 or newer. Run its commands from that folder:

| Task | Command |
|---|---|
| Install tools | `npm ci` |
| Type check | `npm run check` |
| Test | `npm test` |
| Run locally on port 8787, without a Cloudflare account | `npm run dev` |
| Deploy to Cloudflare (after `npx wrangler login`) | `npm run deploy` |

To race against yourself, keep `npm run dev` running and start the app twice from the repository root, each with its own data. The empty settings file matters: without one, both copies would share and change the repository's `settings.json`.

```sh
dir=$(mktemp -d) && mkdir $dir/typerr && echo '{}' > $dir/typerr/settings.json && XDG_DATA_HOME=$dir XDG_CONFIG_HOME=$dir TYPERR_SERVER=ws://localhost:8787 cargo run --locked
```

Leave out `TYPERR_SERVER` to use the deployed server.

`TYPERR_SERVER=ws://localhost:8787 cargo test --locked --test multiplayer_server -- --ignored` runs the app's connection against that server, or against the deployed one without `TYPERR_SERVER`.

## Release Build

```sh
cargo build --locked --release
```

Output: `target/release/typerr`

## Building for Windows (from Arch)

Windows x64 is cross-compiled with [cargo-xwin](https://github.com/rust-cross/cargo-xwin) to the MSVC target with a static C runtime:

```sh
sudo pacman -S --needed clang lld llvm python
cargo install --locked --version 0.23.1 cargo-xwin
rustup target add --toolchain 1.98.1 x86_64-pc-windows-msvc
bash packaging/build-windows.sh
```

The script runs the native checks, Windows-target Clippy, and the release cross-build, then packages the ZIP (see [PACKAGING.md](PACKAGING.md)). Output: `target/x86_64-pc-windows-msvc/release/typerr.exe`. The first run downloads the Microsoft SDK/CRT into `target/xwin/`; rerun after transient download failures. Project-local tools under `target/windows-tools/` are detected automatically when present. `llvm-rc` must be on `PATH` (or set `LLVM_RC`) to embed the icon and version resource. Cross-compilation does not verify Windows runtime behaviour.

## App Icon

`assets/icons/typerr-logo.svg` is the source. The checked-in `typerr-logo.rgba` and `typerr-logo.ico` need no image tools for normal builds. After changing the SVG, regenerate them with `bash packaging/generate-icons.sh` (needs `librsvg` and `imagemagick`).

## Troubleshooting

- Missing toolchain or components: run `rustup show` and repeat the install command above.
- Locked dependency mismatch: update the lockfile deliberately; never delete it or drop `--locked`.
- Linker or missing-library errors: install the package that provides the named library.
- Display or renderer errors: check the graphical session and drivers.

For installers, bundles, and releases, see [PACKAGING.md](PACKAGING.md).
