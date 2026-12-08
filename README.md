# Lyteboard

Lyteboard is an open-source project for sharing text and images directly between devices on the same local network. The design uses authenticated QR pairing and Noise encryption and works without internet access. Linux supports clipboard synchronization. Android supports foreground clipboard sharing and the Android share sheet. Linux (Arch Linux/CachyOS with KDE Plasma, primarily Wayland) and Android are the initial release targets. Existing Windows code is retained, with native acceptance and distribution deferred.

The Linux desktop window and CLI use the same daemon to pair devices and share encrypted clipboard text and images. Paired devices reconnect using mDNS or a saved LAN address. The CLI also manages opt-in clipboard history and automatic synchronization. [Product specification](docs/PRODUCT_SPEC.md) · [Development state and verification](docs/DEV_STATE.md)

## Repository layout

| Path | Purpose |
| --- | --- |
| `apps/desktop/` | React and Vite frontend with a Tauri Rust shell in `src-tauri/` |
| `apps/cli/` | `lyteboard` command-line entry point |
| `apps/daemon/` | `lyteboardd` Linux daemon |
| `apps/android/` | Compose app and UniFFI bridge. [Android development guide](apps/android/README.md) |
| `crates/core/` | Shared Linux daemon client, device pairing, and encrypted peer sessions |
| `crates/protocol/` | Versioned IPC and peer protocol boundary |
| `contrib/systemd/` | Optional systemd user unit |
| `docs/` | Architecture, platform requirements, and tooling decisions |

## Install on Linux

Run `python3 scripts/install-linux.py install` from this repository in your graphical session. It builds release binaries and installs a searchable KDE launcher for your user. Use the same command to upgrade. See [installation, upgrade, and removal](docs/linux-install.md) for prerequisites, CLI-only installation, and exact paths.

## Build and run

Install [rustup](https://rustup.rs/) and [Node.js 24 LTS](https://nodejs.org/en/about/previous-releases). Rust is pinned in `rust-toolchain.toml`. The headless packages need only the Rust toolchain and a platform linker. Desktop development also needs Tauri's system dependencies, including GTK 3 and WebKitGTK 4.1 on Linux or the MSVC build tools and WebView2 on Windows. Use the package list for your distribution. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

From the repository root:

```sh
cargo build --locked
./target/debug/lyteboard daemon start
./target/debug/lyteboard status
./target/debug/lyteboard daemon stop
```

Run `./target/debug/lyteboardd` for foreground operation. See the [Linux daemon guide](docs/daemon.md) for CLI and GUI verification, the IPC trust boundary, and optional systemd installation.

With the desktop dependencies installed:

```sh
cargo build --locked --workspace
cd apps/desktop
npm ci
npm run tauri dev
```

Start the daemon from the same graphical session, then run the desktop window through Tauri. To build the native binary with the frontend embedded, run `npm run tauri build -- --no-bundle -- --locked` from `apps/desktop`. Cargo emits the release binary in the workspace's `target/release/` directory.

The current Android app compiles, passes lint with advisory warnings, and produces a debug APK signed with the recovered original key. Emulator LAN, offline-queue and maintenance-storage checks passed; physical Android acceptance remains pending. Reproducible cached-toolchain commands and evidence are recorded in the development state. See [Platform constraints](docs/platforms.md) for the documented configuration, [Contributing](CONTRIBUTING.md) for checks, and [Architecture](docs/architecture.md) for process boundaries.

[MIT License](LICENSE)
