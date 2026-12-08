# Lyteboard development handoff

Lyteboard is a LAN-only clipboard-sharing project with a shared Rust core, Tauri + React desktop GUI, and native Linux/Windows CLI and daemon. The Kotlin Android companion pairs with Linux and shares foreground clipboard content, text, and images. Linux is the primary release platform, with Android as its companion. Windows LAN-7A/7B/7C code is retained and compilation compatibility is maintained, but native acceptance and distribution are deferred to a future release because Smart App Control and signing requirements remain unresolved.

## Authoritative product direction and revised roadmap

[PRODUCT_SPEC.md](PRODUCT_SPEC.md) is the authoritative approved product specification.
This handoff records implementation and evidence. Its checkpoint sections below are
historical: later evidence supersedes earlier limitations, and the product spec defines
requirements across the roadmap. The repository MIT license is unchanged.

Official initial release scope is Arch Linux/CachyOS with KDE Plasma, primarily
Wayland, plus Android. v0.1.0 is personal-use-first, with occasional maintenance,
distributed only through GitHub Releases as one Linux installation package and a
signed Android APK. Those release artifacts are planned, not delivered by the existing
source installer or historical debug APKs. Windows code and compilation/CI compatibility
are preserved; native acceptance and distribution remain deferred for Smart App Control
and signing requirements.

| Stage | Revised scope | Current status |
| --- | --- | --- |
| LAN-8A | Reliability implementation and remaining acceptance checks | Implemented; isolated live KWin recovery passed; latest Android/UI/device checks remain open |
| LAN-8B | IPC bounds and delivery receipt hardening | Implemented with focused tests; see evidence below |
| LAN-9A | Automatic networking | Implemented with focused and one-host Linux evidence; physical acceptance pending |
| LAN-9B | Persistent offline delivery | Implemented with live Linux and Rust regression evidence; desktop GUI and physical Android acceptance pending |
| LAN-9C | Notifications, daemon lifecycle and optional update checking | Content-free notifications, Linux lifecycle, optional update checking and local diagnostics implemented with acceptance limits below |
| LAN-10A | Functional and code-quality audit | Planned |
| LAN-10B | Security and privacy audit | Planned; includes legacy protocol/identity compatibility review |
| LAN-11 | Performance and reliability | Planned; includes measured LAN runtime/persistence latency |
| LAN-12 | Approved UI redesign | Planned; final visual design requires explicit owner approval |
| LAN-13 | Linux/Android distribution and documentation | Planned; minimal user docs, detailed maintainer docs |
| LAN-14 | Final release acceptance | Planned; verify actual release artifacts on supported platforms |
| v0.1.0 | Personal-use-first public release through GitHub | Not released/accepted by this handoff |

Key differences between current behavior and the approved target:

- Manual sends to offline trusted devices now use the LAN-9B encrypted queue on
  Linux and in the foreground Android implementation. Android device acceptance
  and the compatibility limits are documented below.
- LAN-9C.2 now implements ownership-aware Linux close/Quit behavior. Saved automatic
  sending retains the tray even when paused; otherwise a GUI-owned daemon stops.
  External daemons remain independent. See the latest checkpoint for native evidence.
- Content-free native notifications and Copy exist; previews are deferred beyond v0.1.0.
  Auto-apply/history remain off by default.
- GitHub update notifications, detailed sensitive-content-free local logs, final smoky
  restrained UI styling and downloadable release packaging are planned, not accepted.

Android build recovery now confirms current Kotlin/UniFFI compilation, signed debug APKs,
lint and emulator LAN/offline-queue/maintenance checks using recovered cached tooling.
Physical Samsung acceptance remains pending; see the latest recovery checkpoint.
Windows CI #20's inherited-sidecar
fixture correction still needs native CI confirmation; the owner mismatch remains a
hypothesis. Native Windows acceptance/distribution is deferred, not silently passed.
Latest GUI recovery dialogs, physical Android recovery, a real login cycle and remaining
compositor failure modes retain the limitations recorded below. General file transfers,
broader platform support and distribution channels beyond GitHub Releases are deferred.

## Historical checkpoints and verification evidence

## LAN-1 checkpoint

- Phase 1 and 1.5 desktop and CLI behavior, daemon lifecycle, authenticated Unix IPC, and the 4 KiB control frame contract are intact. The Phase 2B in-process and cryptographic regression fixtures are preserved.
- `lyteboard_core::peer::lan` opens direct Tokio TCP connections with bounded length-prefixed frames. Listeners default to loopback and accept an explicit local address. A LAN QR contains a dial address and port, inviter Noise pin, expiring single-use invitation ID, and PSK. Both endpoints must compare the Noise transcript code and explicitly approve.
- Each data connection uses a fresh KK handshake and encrypted readiness. Both sides can send UTF-8 text up to 16 KiB and acknowledge it by transfer ID. Authentication, framing, and I/O errors drop the affected connection and Noise state. [LAN wire protocol](protocol.md), [Security](security.md)

## LAN-2A checkpoint

On Linux, `lyteboard_core::peer::storage::open_endpoint` opens a durable LAN endpoint from an absolute profile path. Call it on a blocking thread. It loads or provisions the existing two-seed identity through the session's unlocked, persistent Secret Service collection. Locked, unavailable, and missing credentials return errors. The profile stores only public identity metadata and a versioned trust snapshot in private files. Profile locking and synced atomic replacement protect updates. Pairing commits and revocations are saved before success is reported.

Trusted-device records retain the Noise pin, display name, revocation state, and a last-known address when available. The scanner records the QR dial hint and refreshes it after a successful outbound KK session. The responder has no advertised scanner listener address in the current protocol. A caller can supply a hint for an already trusted peer with `Endpoint::remember_address`. Address changes leave the authenticated pin intact.

## LAN-2B checkpoint

The Linux daemon owns the persistent peer profile, listener, pending approval, and authenticated sessions. LAN work runs on a separate worker from same-UID Unix IPC. Existing daemon lifecycle commands and the 4 KiB IPC limit still apply. The CLI can configure the listener, pair, display or compare codes, list or rename devices, send or view short test messages, and revoke a device. Successful sends wait for a matching encrypted acknowledgment. Revocation persists a tombstone and closes the affected sessions.

The first network command opens a new profile. Existing profiles load on startup. Lyteboard binds to `127.0.0.1:0` by default. `network listen IP:PORT` changes the active listener for that process. Set `LYTEBOARD_LISTEN_ADDR` before starting the daemon to retain a fixed port across restarts. Use an absolute `LYTEBOARD_PROFILE` and a separate private `XDG_RUNTIME_DIR` for each instance. Without the profile override, the daemon uses `$XDG_DATA_HOME/lyteboard` or `$HOME/.local/share/lyteboard`.

## LAN-3 checkpoint

The Linux daemon uses mDNS to advertise `_lyteboard._tcp.local.` with its listener IP and port, wire version, and public Noise key. Ads carry no device labels, trusted-device lists, private keys, or pairing secrets. The daemon advertises on the listener's interface and browses interfaces on that subnet. It treats every resolved address as an unverified hint and only dials on-link addresses for an active local pin. A peer becomes online after Noise KK and encrypted readiness. [mdns-sd documentation](https://docs.rs/mdns-sd/0.22.0/mdns_sd/)

One daemon scheduler reconnects paired peers with saved or discovered addresses. It permits four outbound handshakes at once, retries with jittered exponential delays between 0.5 and 60 seconds, and rotates address candidates after failures. If both peers dial at once, confirmed competing sockets converge on the connection initiated by the lower public key. Failed or unacknowledged messages are not resent automatically.

## LAN-4A checkpoint

The Linux CLI can read the current text clipboard, send one snapshot to selected paired devices, and copy received text into the local clipboard. On Wayland it uses `wl-paste` and `wl-copy` from `wl-clipboard` 2.3 or newer. KDE Plasma works with KWin's data-control support. On X11 it uses `xclip` and the `CLIPBOARD` selection. Explicit operations use the CLI's graphical session. Auto-apply uses the daemon's graphical environment, starts off, and resets at daemon restart.

LAN-4A used inline authenticated delivery and the 4 KiB IPC framing, with a 512-byte text limit superseded by LAN-4B. Empty, non-text, oversized, and invalid text are rejected with errors. The clipboard is only read for an explicit send. Applying a received message does not trigger any outbound action. A slow automatic writer coalesces pending writes to the latest text. Clipboard commands and helper errors do not log payloads.

## LAN-4B checkpoint

The Linux CLI shares up to 1 MiB of UTF-8 text and up to 10 MiB of static PNG, JPEG, or WebP. Clipboard sends choose a supported image target when present. At LAN-4B the copy command published the received MIME type and auto-apply supported text. See LAN-6E for current clipboard image formats.

Bulk records travel in independently encrypted Noise sessions with a random ID per recipient, 32 KiB chunks, authenticated credits, SHA-256 verification, and an authenticated acknowledgment after validation and acceptance. Image validation checks the declared format, container length or end marker, decoder output, and dimensions. Images are limited to 8,192 pixels on either axis, 16 million pixels total, and 64 MiB decoded output. [Image decoder documentation](https://docs.rs/image/0.25.10/image/codecs/)

The daemon allows two incomplete inbound transfers, two outgoing batches that share their payloads across selected recipients, one validation task, and two authenticated local bulk streams. Local binary streams use a 20-second deadline after the bounded control request. Peer transfers use a 10-second progress timeout and a 60-second total deadline. The existing receive buffer holds at most 16 messages or 20 MiB in memory. Partial data is discarded when a transfer fails. IPC control frames remain limited to 4 KiB. [Wire protocol](protocol.md)

## LAN-4C checkpoint

The Linux daemon can save validated incoming clipboard text and images and outgoing content after an authenticated delivery acknowledgment. Each entry records a Unix timestamp in seconds, MIME type, byte count, direction, and the remote device's public Noise ID. A send to multiple devices saves one entry for each acknowledgment. Restoring an item writes the local clipboard. Resending uses the regular encrypted delivery path and requires current trust. Neither feature watches the clipboard.

History is off by default. Set `LYTEBOARD_HISTORY=on` in the daemon's environment before starting it. Existing daemons need a restart to pick up changes. Optional configuration uses the following positive integers.

| Variable | Default | Supported range |
| --- | --- | --- |
| `LYTEBOARD_HISTORY_ENTRIES` | 100 entries | 1–10,000 |
| `LYTEBOARD_HISTORY_MIB` | 100 MiB | 1–1,024 MiB |
| `LYTEBOARD_HISTORY_DAYS` | 7 days | 1–3,650 days |

The database lives at `history/history.sqlite3` under the daemon profile. The history directory is mode `0700` and the database and lock are `0600`. The daemon validates ownership and file types, uses a dedicated SQLite worker, and commits each record and its retention changes together. Oldest entries are removed first. Expiration runs at startup, on history access and insertion, and about once per minute while enabled. The database size limit includes SQLite pages after commit. A temporary rollback journal can use additional space. An item too large for the configured quota is delivered but omitted from history. Disabling history closes access and pauses cleanup without erasing previous entries.

**SQLite history is unencrypted at rest**, including clipboard bytes and metadata. Private permissions restrict access by other users. Processes running as the same user, administrators, unlocked disks, and backups can expose the database. Deletion and clearing do not guarantee erasure from snapshots, backups, or underlying media. Disk encryption can protect files when its volume is locked. History storage errors leave pairing and clipboard transfer available. `history status` reports an unavailable store, and a stalled or failed write can leave an item absent from history. The daemon leaves damaged databases in place. [SQLite journal and deletion settings](https://www.sqlite.org/pragma.html)

The history list contains metadata only and returns at most 16 entries per page. Restoring uses the existing bounded Unix bulk stream. Resending reads one bounded payload in the daemon and uses the existing transfer queue. All IPC control frames remain limited to 4 KiB.

### History demonstration

Run these commands on an already paired Linux device. Replace `"$peer_id"` with a current device ID from `lyteboard devices list`. Use IDs from `history list` in place of `1` and `2` if the profile already contains history.

```bash
lyteboard daemon stop
LYTEBOARD_HISTORY=on lyteboard daemon start
lyteboard history status
lyteboard send "$peer_id" 'History demonstration'
wl-copy --type image/png --sensitive < sample.png
lyteboard clipboard send "$peer_id"
lyteboard history list
lyteboard history restore 2
wl-paste --no-newline --type image/png | cmp - sample.png
lyteboard history resend 1 "$peer_id"
lyteboard history delete 1
# Voluntarily remove all entries in this demonstration profile.
lyteboard history clear --yes
```

If `history list` shows a next-page ID, pass it to `lyteboard history list --before ID`. On X11 use `xclip -selection clipboard -in -target image/png -silent < sample.png` to seed the test image and `xclip -selection clipboard -out -target image/png | cmp - sample.png` to verify restoration.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
cargo test --locked -p lyteboard-daemon --bin lyteboardd history::
cargo test --locked -p lyteboard-protocol history_metadata_and_max_recipient_request_fit_control_frames
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/history_cli.py
cargo test --locked --workspace
```

The history harness passed using three daemon profiles, real restarts, Unix IPC, Noise, and TCP with simulated clipboard adapters. It verified opt-in behavior, text and image restoration, multi-recipient metadata, resend and revocation, deletion and clearing, pagination, and transfers with an unavailable history database. The Rust tests passed for count, byte and age retention, permissions, corrupt storage, and the 4 KiB control-frame contract. All 78 workspace tests passed, along with the existing simulated clipboard and LAN CLI harnesses, focused Clippy with warnings denied, formatting, and `git diff --check`.

## LAN-4D checkpoint

Linux clipboard sending is manual by default. `clipboard sync` enables automatic sending of new clipboard text and static PNG, JPEG, or WebP to selected trusted devices. `clipboard auto` independently controls automatic application of received text and images. Both settings and the recipient list reset when the daemon restarts. Stopping the sender preserves its selections until restart. Removing the last recipient stops monitoring.

Wayland monitoring uses `ext-data-control` or `wlr-data-control` through `wl-clipboard-rs`. Current KDE Plasma supports background monitoring through KWin. Lyteboard reads the specific offer that generated the event and skips the initial selection. X11 uses XFixes `CLIPBOARD` owner events through `x11rb` and uses `xclip` to read and write selections. Both backends block for events with no periodic clipboard reads. Manual clipboard commands still use `wl-clipboard` 2.3+ on Wayland and `xclip` on X11. If monitoring is unavailable, the daemon and the manual clipboard commands remain usable wherever the manual adapter has access. [Wayland watcher](https://docs.rs/wl-clipboard-rs/0.9.5/wl_clipboard_rs/watch/struct.Watcher.html), [XFixes selection notifications](https://docs.rs/x11rb/0.14.0/x11rb/protocol/xfixes/trait.ConnectionExt.html)

The sender coalesces bursts with a 200 ms quiet period, ignores repeated content, and skips recent Lyteboard clipboard writes using a bounded fingerprint cache. Receive-side application, `clipboard copy`, and `history restore` suppress echoes. A recipient must have had a confirmed Noise session when the change was observed. Busy and offline peers miss that update, and expired updates are dropped. Reconnection never triggers a clipboard read or a resend. Transfers already in progress can finish when automatic sending is turned off. Revocation closes the affected session. Existing bulk limits, encryption, acknowledgments, and optional history still apply. IPC control frames remain limited to 4 KiB.

Offers advertising the KDE `x-kde-passwordManagerHint` target are skipped for automatic sending, including Wayland selections created with `wl-copy --sensitive`. **Password detection is not guaranteed.** Some applications and bridges omit the hint. Automatic sending should be turned off if the session is used to copy unmarked secrets. X11 reports selection-owner events, so a clipboard owner that mutates content without publishing another selection can go undetected. The bounded echo cache can temporarily suppress a deliberate recopy of the same content. Automatic sending is best-effort and can omit rapidly replaced content. Native Xorg remains unverified.

### Automatic clipboard demonstration

Start both daemons inside their graphical sessions and pair them. Enable automatic application on the receiver and then copy a test value on the sender.

```bash
# Receiver
lyteboard clipboard auto on

# Sender
lyteboard devices list
read -r -p 'Paired recipient ID: ' peer_id
lyteboard clipboard sync add "$peer_id"
lyteboard clipboard sync on
lyteboard clipboard sync status
printf 'Automatic clipboard test ✓' | wl-copy --type 'text/plain;charset=utf-8'
```

On the receiver, compare the copied text. Then send the image from the sender and compare its hash on each device.

```bash
# Receiver
wl-paste --no-newline --type text | cmp - <(printf 'Automatic clipboard test ✓')

# Sender
wl-copy --type image/png < sample.png
sha256sum sample.png

# Receiver
wl-paste --no-newline --type image/png | sha256sum

# Sender controls
lyteboard clipboard sync off
lyteboard clipboard sync remove "$peer_id"

# Receiver control
lyteboard clipboard auto off
```

On X11, seed the test value with `printf 'Automatic clipboard test ✓' | xclip -selection clipboard -in -target UTF8_STRING -silent` and the image with `xclip -selection clipboard -in -target image/png -silent < sample.png`. Read it back with `xclip -selection clipboard -out -target image/png | sha256sum`. To demonstrate filtering on Wayland, seed a disposable value with `printf 'Sensitive test' | wl-copy --sensitive` while automatic sending is enabled.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
cargo test --locked -p lyteboard-core --lib clipboard::
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::sync::
cargo test --locked -p lyteboard-protocol network_payloads_fit_existing_frames_and_debug_is_redacted
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_sync_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_sync_cli.py --x11
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_sync_cli.py --simulated
cargo test --locked --workspace
```

The graphical harness passed with three real nested KWin Wayland sessions and with two devices switched to real nested Xwayland selections. These tests exercised live change notifications, text and PNG transfers, three-device echo prevention, repeat suppression, sensitive Wayland offers, offline and revoked peers, daemon restart, and display loss. They used synthetic clipboard data in isolated sessions. The simulated mode verified manual fallback with fake clipboard utilities when monitoring could not start. All 81 workspace tests passed, along with the existing simulated clipboard and history harnesses, focused Clippy with warnings denied, formatting, and `git diff --check`.

## LAN-5A checkpoint

The Linux Tauri window uses the same authenticated Unix IPC client as the CLI. Its Devices view shows the daemon and each peer’s connection state. Users can send the clipboard to one online peer or a selection, with per-peer errors and success based on authenticated delivery acknowledgments. Clipboard bytes remain in Rust. The daemon keeps running when the window closes.

Pair device supports a locally rendered QR, optional invitation text, paste import, and explicit comparison-code confirmation. Invitation data lives in the open pairing dialog and is cleared on expiry, pairing, or dismissal. Avoid sharing the invitation with unintended devices. The GUI does not write it to the clipboard. If copying the revealed text manually, first pause automatic clipboard sending. [Tauri command capabilities](https://v2.tauri.app/security/capabilities/)

Discover shows live mDNS address hints. The GUI can save a discovered address for a paired device, or accept a manual IP and port from Manage. Settings exposes the daemon listener and discovery toggle, alongside System, Light, and Dark appearance. Device removal requires confirmation and revokes trust. Listener and discovery changes follow the daemon’s existing per-process lifetime. The History page points to the CLI. Full history management, image previews, camera-based QR import, automatic synchronization settings, tray support, and startup integration remain pending.

From the repository root on Linux, build and open the window in the graphical session that runs the daemon.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
npm --prefix apps/desktop run lint
npm --prefix apps/desktop run format:check
npm --prefix apps/desktop run build
npm --prefix apps/desktop run tauri build -- --no-bundle --ci -- --locked
cargo test --locked -p lyteboard-desktop -p lyteboard-core -p lyteboard-daemon -p lyteboard-protocol
target/debug/lyteboard daemon start
target/release/lyteboard-desktop
```

For a peer on another computer, enter this device’s on-link IP and port under **Settings → Local network** before generating an invitation. Pair and compare the verification codes on both devices. In Devices, use **Send** beside a peer or select multiple online peers. If the daemon is offline, start it from the same graphical session and refresh.

The native test uses `tauri-driver`, `WebKitWebDriver`, nested KWin, GNOME Keyring, and the built CLI and daemon executables. The optional `zbarimg` tool decodes the displayed QR. With `--lan-ip`, it checks actual on-host multicast discovery on the selected on-link interface. Use `--driver` and `--webkit-driver` for binaries outside `PATH`.

```bash
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py
read -r -p 'Local interface IPv4 address: ' lan_ip
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py --lan-ip "$lan_ip"
```

The locked Tauri release build, TypeScript, lint, formatting, desktop Clippy, and all 81 affected Rust tests passed. The native WebKit window passed against three isolated daemons in KWin Wayland. Verification covered offline recovery, both themes, QR decoding and cancellation, invitation import and comparison, text and PNG sends, transfer errors, actual on-host mDNS, listener and peer address changes, renaming and revocation, and daemon survival after window close. Verification used one Linux host.

## LAN-5B checkpoint

History shows real sent and received entries, local timestamps, content types, and device names where the peer is still paired. It pages through 16 entries at a time, searches saved text, and supports restore, resend, delete, and confirmed clear. Search matches literal substrings, folds ASCII case, and matches other characters exactly. Disabled history and unavailable storage have separate states. History refreshes on navigation or with **Refresh history**.

Visible previews load on demand through the authenticated Unix bulk stream. Text previews contain at most 160 characters. PNG, JPEG, and WebP previews are decoded under the transfer validator’s existing limits, resized to at most 128 pixels per axis, and returned as PNGs. The desktop receives thumbnails in memory without a filesystem grant. Restore and resend use the full saved payload. IPC control frames remain capped at 4 KiB.

The daemon saves explicit clipboard, history retention, discovery, and listener preferences in the profile’s private `preferences.json` using atomic replacement. Automatic sending, automatic application, and persistent history default off. Turning off history preserves the database, and lowering active retention can remove entries immediately. Automatic sending only resumes for still-trusted selected recipients and skips the clipboard already present at startup. An unavailable graphical session leaves the saved preference visible with an inactive status. The appearance preference belongs to the desktop. An explicit `LYTEBOARD_LISTEN_ADDR` environment setting takes precedence at startup. History and discovery environment values are fallbacks until saved settings exist.

Settings explains end-to-end encryption, LAN-only communication, unencrypted local history, and the possibility of sharing unmarked sensitive clipboard content. The CLI updates the same daemon preferences.

```sh
lyteboard history enable
lyteboard history retention --entries 100 --mib 100 --days 7
lyteboard history list --search 'example'
lyteboard history disable
lyteboard clipboard sync status
lyteboard clipboard auto status
```

Verification from the repository root, with the graphical test prerequisites listed under LAN-5A:

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
npm --prefix apps/desktop run format:check
npm --prefix apps/desktop run lint
npm --prefix apps/desktop run typecheck
npm --prefix apps/desktop run build
npm --prefix apps/desktop run tauri build -- --no-bundle --ci -- --locked
cargo test --locked -p lyteboard-core -p lyteboard-protocol -p lyteboard-daemon -p lyteboard-cli -p lyteboard-desktop
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/history_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_sync_cli.py
```

All 84 affected Rust tests passed, along with Clippy, frontend formatting, lint, typecheck, the frontend build, and the locked Tauri release build. The native WebKit harness passed in isolated KWin Wayland sessions against three real daemons, including text and image restoration, thumbnails, search, pagination, resend, delete, clear confirmation, disabled history, corrupt storage, and preference recovery after an offline restart. The history, clipboard, LAN, and real KWin synchronization CLI harnesses also passed.

Full history items remain available for copying or resending. The GUI shows previews only. History search covers text payloads and does not index images. Stored passwords and other sensitive clipboard content can be readable by same-user processes and backups. System tray and automatic daemon startup remain deferred.

## LAN-5C checkpoint

The desktop can start and stop the daemon from Settings. The offline view also offers **Start daemon**. Both desktop and CLI start the installed sibling `lyteboardd` through the same launcher. A private launcher lock serializes concurrent starts, and the daemon retains its own socket lock and same-user authentication. Startup errors identify missing binaries or readiness failures. A locked Secret Service leaves the daemon reachable and shows the keyring error in the LAN controls.

The native KDE StatusNotifier tray can open Lyteboard, send the clipboard to the selection on the Devices screen, pause or resume both automatic clipboard directions, show connection status, quit the GUI, or explicitly stop the daemon and quit. Pausing preserves recipient and direction preferences across daemon restarts. The Settings screen can resume synchronization if the tray becomes unavailable. A second GUI launch activates the existing window for that runtime profile. Closing or quitting the GUI leaves the daemon running. [StatusNotifier tray library](https://docs.rs/ksni/0.3.7/ksni/)

**Start daemon when Lyteboard opens**, **Open Lyteboard at login**, **Close to tray**, and **Minimize to tray** are opt-in. Desktop preferences live in the private Lyteboard configuration directory. Login startup uses a user XDG autostart desktop entry. The app installs no system services. In sessions without a usable tray, the window closes normally. Native minimize-to-tray follows GTK iconification notifications where supplied. KDE Wayland exposes an explicit **Minimize to tray** toolbar button when enabled, since compositor minimize notifications may be unavailable to the client.

The foreground device view refreshes on focus and at five-second intervals while focused and visible. Desktop actions emit local events for immediate refresh, and pairing status is polled only while the pairing window is active. The tray refreshes its status when the menu is used and otherwise checks every 15 seconds. Hidden GUI views suspend foreground polling.

### Install and remove on Linux

Use the [local Linux installation guide](linux-install.md) and the LAN-6F installer below. It supersedes the manual binary-copy instructions from this checkpoint.

### Verification

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
cargo build --locked --release -p lyteboard-cli -p lyteboard-daemon
npm --prefix apps/desktop run format:check
npm --prefix apps/desktop run lint
npm --prefix apps/desktop run typecheck
npm --prefix apps/desktop run tauri build -- --no-bundle --ci -- --locked
desktop-file-validate contrib/desktop/io.github.arielyte.lyteboard.desktop
cargo test --locked -p lyteboard-core -p lyteboard-protocol -p lyteboard-daemon -p lyteboard-cli -p lyteboard-desktop
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_tray.py
```

Use the WebDriver prerequisites from LAN-5A. The tray harness also needs Python GObject bindings and an active Plasma tray host on the current session bus. It controls the real tray menu over D-Bus, while the test window and clipboard use isolated KWin sessions. The GUI harness also tests the session-without-tray fallback. The login toggle creates and removes the native entry. Verification does not require logging out of the current desktop session.

Both native harnesses passed. Verification covered starting, stopping and reopening the GUI and daemon, four concurrent start requests, missing binaries, a locked keyring, live peer status, existing pairing, history, settings and transfers, the desktop launcher, and all tray actions. The login entry was created and removed in a temporary configuration. A full login cycle remains unverified. Frontend formatting, lint, typecheck, build, the locked Tauri build, desktop-file validation, Clippy, all 85 affected Rust tests, and the LAN and history CLI harnesses passed.

## LAN-6A checkpoint

`apps/android` is a native Compose app for arm64-v8a on API 26 and later. Gradle cross-compiles the workspace bridge with NDK 28.2.13676358 and generates Kotlin bindings from the resulting library's UniFFI metadata. The single typed call, `coreInfo()`, returns the Rust core version and the existing LAN peer wire version. The Android target excludes Linux Unix IPC, Secret Service, and clipboard backends. Pairing, networking, clipboard access, and background services remain outside this Android checkpoint.

The CachyOS development host initially had JDK 27 and Rust 1.99.1 for Linux. The SDK, NDK, Gradle, ADB, and Rust Android target were absent. Verification used a temporary JDK 21 and Android SDK, the checked-in Gradle wrapper, and the per-user `aarch64-linux-android` Rust target. See the setup guide for exact installation, APK, and ADB commands. [Android development guide](../apps/android/README.md)

```sh
cargo check --locked -p lyteboard-android --target aarch64-linux-android
cargo tree --locked -p lyteboard-android --target aarch64-linux-android
apps/android/gradlew -p apps/android :app:assembleDebug :app:lintDebug
cargo fmt --all -- --check
cargo clippy --locked -p lyteboard-android -p lyteboard-protocol --all-targets --features lyteboard-android/bindgen -- -D warnings
cargo test --locked --workspace
git diff --check
```

The arm64 Rust check and focused Clippy passed. The Android dependency tree excluded Secret Service, Wayland clipboard, and X11. All 85 Linux workspace tests passed with the real filesystem and loopback access needed by the existing IPC tests.

The debug APK built and passed `zipalign -c -P 16 4`. The packaged Rust and JNA ELF segments also use 16 KiB alignment. Android lint reported zero errors and eight warnings covering dependency updates, the arm64-only target, launcher icon, and backup configuration. A standalone Kotlin/JVM test loaded the host build of the same UniFFI bridge. On an Android 16 Google APIs emulator, ADB forced the arm64-v8a APK and reported `primaryCpuAbi=arm64-v8a`. The launched Compose screen displayed `Rust core 0.1.0` and `LAN protocol 1` through the ARM translation layer. No physical Android device was connected.

## LAN-6B checkpoint

Android imports existing Linux invitations and requires both devices to approve the displayed verification code. The UniFFI bridge uses the shared Rust pairing, Noise KK, TCP, payload validation, and bulk sender and receiver. Android initiates sessions and both peers can send through them. The Compose test screen supports multiple paired devices, numeric IP and port entry, text sending, system file-picker image sending, received text preview, explicit saving, and revocation. Transfers retain the shared 1 MiB UTF-8 and 10 MiB PNG, JPEG, or WebP limits. The app keeps the latest received item in memory.

The private identity is sealed with a non-exportable Android Keystore AES-GCM key. The Rust credential adapter passes seed buffers only through private JNI calls for storage. UniFFI exposes public IDs and operations. The versioned trust snapshot and revocation tombstones use the existing atomic storage implementation. Both files are under Android's app-private no-backup directory. Missing or unusable keys fail profile open and require restoring the original profile or explicitly resetting the app data.

The Android activity closes sessions and cancels pairing and discovery when it stops. While visible, the app reconnects with a delay capped at 30 seconds. It accepts Android NSD results for previously trusted pins as hints and requires the destination to be on a local interface subnet. An authenticated connection updates the saved address. There is no Android listener or advertisement, so Linux can send after Android connects. Android clipboard access, background services, Android-to-Android pairing, and scoped IPv6 link-local addresses remain outside this checkpoint. [Android setup and manual Linux commands](../apps/android/README.md)

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
apps/android/gradlew -p apps/android :app:assembleDebug :app:assembleDebugAndroidTest :app:lintDebug
PYTHONDONTWRITEBYTECODE=1 python3 apps/android/tests/lan_emulator.py emulator-5562
cargo clippy --locked -p lyteboard-android --target aarch64-linux-android -- -D warnings
cargo test --locked --workspace
git diff --check
```

The test used an Android 16 Google APIs emulator running the arm64-v8a APK through Android's ARM native bridge and two separate Linux daemons. Linux listeners used host loopback and the harness mapped the invitation IP to the emulator's `10.0.2.2` host alias. The host-side clipboard adapter was file-backed for byte comparisons. The LAN-6C checkpoint records the later physical Samsung result.

The emulator test passed pairing with both Linux peers, bidirectional chunked Unicode and PNG/JPEG/WebP with integrity checks, a manual listener-port change, identity and trust across process restarts, foreground disconnect and reconnect, and persistent revocation. The app and instrumentation APKs assembled successfully. The app APK passed 16 KiB ZIP alignment and Android lint reported zero errors and seven advisory warnings. All 85 Rust workspace tests passed, along with focused Clippy, formatting, and diff checks.

## LAN-6C checkpoint

Android has Devices, History, and Settings screens using the desktop palette and Noto Sans. Pairing starts with a native CameraX QR scan or a pasted Linux invitation. Both devices still compare and approve the Noise transcript code. On Android, **Send clipboard**, **Write text**, **Choose image**, and the system **Share → Lyteboard** action open a recipient picker. Transfers to multiple recipients use individually authenticated sessions and report confirmed deliveries. Received text and images support preview, copy, save, and resend. Text remains limited to 1 MiB and PNG, JPEG, and WebP to 10 MiB.

Local history is opt-in and stored in private SQLite outside Android backup. It records successful sent and received content. Defaults are 100 entries, 100 MiB of payload data, and 7 days. Retention is configurable, and the app supports single-item deletion and confirmed clearing. Saved history is unencrypted at rest. Turning history off pauses recording. Android clipboard reads are foreground and user-initiated, and the app cancels sends and closes sessions when the activity stops.

Android 14 and later subscribe to changes in resolved NSD services during foreground discovery. Earlier releases use Android's one-shot resolver as services appear. Resolved addresses wake reconnect attempts for trusted devices. Local Wi-Fi or Ethernet address changes invalidate sessions and stale discovery hints. Manual addresses are available in Settings. Rust still checks the paired Noise pin on every connection and retains the same LAN wire format and Keystore-protected identity.

The user verified physical Samsung-to-Linux pairing and text sharing over Wi-Fi. The initial timeout cleared when UFW allowed the actual Linux TCP listener port. Use `lyteboard network status`, confirm the listener is on a LAN IP, and limit the UFW rule to the actual port and local subnet. Check Wi-Fi client isolation if both devices still cannot connect. [Android pairing, firewall commands, and test instructions](../apps/android/README.md)

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
apps/android/gradlew -p apps/android :app:assembleDebug :app:assembleDebugAndroidTest :app:lintDebug
PYTHONDONTWRITEBYTECODE=1 python3 apps/android/tests/lan_emulator.py emulator-5562
cargo clippy --locked -p lyteboard-android --target aarch64-linux-android -- -D warnings
cargo test --locked --workspace
cargo fmt --all -- --check
git diff --check
```

The Android 16 emulator resolved a locally registered Android NSD advertisement. The cross-platform harness verified reconnecting to a trusted Linux daemon on a changed port using a new hint, foreground shutdown and reconnect, and persistent revocation. It also verified bidirectional Unicode and PNG/JPEG/WebP with integrity checks, an Android text share intent, and copying received text to the Android clipboard and sharing it to two Linux devices. Focused Android tests covered QR decoding and history storage, including age, item count, byte retention, reopening, and deletion. Android build, lint, and 16 KiB APK alignment passed. Lint reported zero errors and 13 advisory warnings. All 85 Rust workspace tests passed, along with arm64 Clippy, formatting, and diff checks.

The emulator's injected camera feed produced a black or cropped preview across live scan attempts. Synthetic frame decoding and manual invitation pairing passed. End-to-end camera pairing and Android NSD on physical Wi-Fi remain unverified for this APK. The physical Samsung pairing and text result above predates these interface changes.

### Linux automatic JPEG application investigation

**Closed after physical verification.** With automatic application enabled, the user sent three different JPEGs from Samsung Android to CachyOS KDE Wayland. Preparing the paste command before each send yielded `1623693`, `79307`, and `1573118` bytes. The original failure did not recur under this controlled procedure. No implementation defect was demonstrated. The Linux clipboard implementation stays intact, and the JPEG/WebP regression tests and MIME-only observer are retained.

On the physical Samsung transfer, `wl-paste --list-types` showed `image/jpeg` and `x-kde-passwordManagerHint` after automatic application. The separate `wl-paste --type image/jpeg` call promptly reported `Clipboard content is not available as requested type "image/jpeg"` and left an empty file. The user ran `cargo run -q -p lyteboard-cli -- clipboard copy` and then retrieved a valid 573×761 JPEG with the same two targets advertised. This verifies the Android transfer, Linux reception and retention, and manual restore for that image.

Automatic application uses the daemon's graphical environment and a serial worker that can coalesce queued writes. Manual application runs in the CLI's graphical environment and reads the retained entry over local IPC. Both call the same Linux writer with `wl-copy --type image/jpeg --sensitive`. The sensitivity target is expected on both paths. At inspection the live daemon used the same Wayland socket and system `wl-copy` as the terminal, reported automatic application on with no recorded writer error, and had automatic sending off. Lyteboard's Wayland watcher skips offers with the sensitivity target before requesting their data.

Ordinary automatic and manual application of a synthetic 573×761 JPEG passed in isolated KWin and in isolated Plasma with Klipper, including runs with Lyteboard automatic sending enabled on the receiver. A deliberately undrained Wayland data request made the next reader time out for both the automatic and manual owners despite both MIME types still being listed. The reported physical failure returned promptly with a different error. In wl-clipboard 2.3.0, that error means the paste process saw an offer and found no matching JPEG MIME type, before issuing any data request. Replacing a JPEG selection with a text offer between the two commands reproduced the exact error and exit status 1 in isolated KWin. The reason the physical paste process saw a different offer remains unknown. [wl-paste 2.3.0 offer selection](https://github.com/bugaevc/wl-clipboard/blob/v2.3.0/src/wl-paste.c#L1654)

During the live retest, the physical Plasma session published two consecutive offers with JPEG and the sensitivity marker. A text offer with no JPEG followed about seven seconds after the second offer. This confirms a selection change in the live session. The way to control for copying commands is to enter the paste command in the terminal before the phone sends and execute it without copying anything in between.

Start a MIME-only capture in the Linux graphical session before sending the test image. It reports timestamped selection changes and a fixed set of format flags. It requests zero clipboard payloads and does not report the source process.

```bash
cargo build --locked -p lyteboard-core --example clipboard_offers
timeout 30s target/debug/examples/clipboard_offers
```

Run these in a second terminal while the failure is present. They report status, MIME types, process state, and a byte count without printing clipboard contents.

```bash
lyteboard clipboard auto
timeout 4s wl-paste --list-types
ps -C wl-copy,cat -o pid,ppid,stat,wchan:24,comm
timeout 4s wl-paste --type image/jpeg | wc -c
printf 'wl-paste status %s\n' "${PIPESTATUS[0]}"
```

A paste status of 124 indicates a timeout. A status of 1 with the quoted MIME error points to the offer visible to that paste process. Run manual restore after the capture. The clipboard harness checks automatic JPEG and WebP application immediately and after a delay, and compares the bytes with manual restore.

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin --x11
```

## LAN-6D checkpoint

On Linux, **Settings → Automatically apply received content** controls the daemon preference for both text and images. It is off on a new profile. The GUI shows the latest received item with its sender, type, size, and **Copy received content** action. The displayed item ID selects the same payload even when a newer transfer arrives. If it has been evicted or the daemon has restarted, the action reports that it is unavailable. The desktop refreshes on focus and every five seconds while visible. Update and restart the desktop and daemon together to enable the new IPC operations.

Incoming items use the daemon's existing in-memory buffer of at most 16 items and 20 MiB combined. The GUI gets metadata through the 4 KiB IPC control frame and copies through the existing bounded bulk channel. The payload stays out of the webview. Lyteboard writes durable history only when it is enabled. Explicit clipboard copies and automatic application publish content to the system clipboard, which the compositor or another clipboard manager can handle independently.

Android's debug configuration uses a stable per-user keystore path. Developers can select an existing standard debug key with the private `lyteboardDebugKeystore` Gradle property to preserve an installed app's identity during upgrades. The setup guide records signing, the actual TCP listener port required by UFW, and why the paste test command must be prepared before receiving an image. [Android guide](../apps/android/README.md)

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
cargo test --locked -p lyteboard-daemon -p lyteboard-core -p lyteboard-protocol -p lyteboard-desktop
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin
npm --prefix apps/desktop run lint
npm --prefix apps/desktop run format:check
npm --prefix apps/desktop run tauri build -- --no-bundle --ci -- --locked
cargo build --locked --release -p lyteboard-daemon
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py
apps/android/gradlew -p apps/android :app:assembleDebug :app:assembleDebugAndroidTest :app:lintDebug
git diff --check
```

All 86 affected Rust tests passed, along with focused Clippy, formatting, and diff checks. The KWin CLI harness exercised the 4 KiB metadata response and copied the original item by ID after a newer arrival. The full native Tauri suite verified incoming feedback, manual copy, and the automatic application toggle with history disabled, including the absence of a history database. Frontend lint, formatting, typecheck, and the release Tauri build passed. Android debug and instrumentation APKs assembled. Android lint completed with zero errors and 13 advisory warnings. Two separately packaged debug APKs had matching signing certificate fingerprints across different Android user homes when pointed at the same existing local debug key.

## LAN-6E checkpoint

On the physical Samsung-to-CachyOS KDE Wayland test, automatic and manual application published a JPEG that `wl-paste` retrieved in full at 79,307 bytes. The user's applications rejected direct JPEG paste. Publishing the same image as PNG allowed the user to paste it into ChatGPT.

On Linux, automatic application, **Copy received content**, CLI clipboard copy, and history restore now publish `image/png` for incoming images. The existing Rust `image` decoders convert JPEG and WebP. Validated PNG bytes pass through. Noise transfers, the receive buffer, saved history entries, and history resend retain the original MIME and bytes. The daemon uses the existing 8,192-pixel axis limit, 16 million pixels, and 64 MiB decoded-image limit, with one validation or conversion in progress and a 10 MiB PNG output limit. Conversion failure leaves the clipboard alone and is reported by manual copy or automatic application status.

The existing Wayland sensitivity hint remains enabled. The daemon remembers the actual PNG fingerprint before publication for echo suppression, including on X11. Native Xorg is outside the graphical regression runs.

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
cargo test --locked -p lyteboard-core --lib bulk::
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin --qt-paste
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin --x11 --qt-paste
git diff --check
```

All 87 workspace tests and focused Clippy passed. The simulated clipboard harness and the KWin Wayland and XWayland runs passed. The optional PyQt6 check pasted PNG, JPEG-derived PNG, and WebP-derived PNG into an image-capable Qt rich-text editor and checked the inserted image dimensions. The harness also verified byte-for-byte original JPEG and WebP history and resending, history restore as PNG, and suppression of an XWayland echo. A separate synthetic oversized conversion produced an explicit error on both automatic and manual application and preserved the previous clipboard and retained JPEG. The user subsequently confirmed physical LAN-6E acceptance: Samsung images received on CachyOS KDE Wayland can be copied and pasted directly into ChatGPT.

## LAN-6F checkpoint

LAN-6E passed user-reported physical acceptance: images received from Samsung Android on CachyOS KDE Wayland can now be copied and pasted directly into ChatGPT. No clipboard, protocol, or Android changes were needed for LAN-6F.

The Linux release is installed for the current user under `~/.local/lib/lyteboard/bin`, with shell symlinks in `~/.local/bin`. Its frontend is embedded. The installed GUI and CLI start the installed sibling daemon through the existing authenticated IPC lifecycle and single-instance locks. Normal application use does not require the repository, a terminal, or development tools.

`scripts/install-linux.py` builds all three release binaries, stages them, installs the existing icon and an absolute-path desktop entry, and refreshes available desktop/KDE caches. The GTK program name matches the desktop entry ID, so KDE can associate windows with the launcher without introducing a session-wide GTK singleton that would break separate development profiles. The first GUI installation enables **Start daemon when Lyteboard opens**. Upgrades preserve later explicit settings. Login autostart remains independently opt-in. Closing the window leaves the daemon running. No system service is installed or enabled.

Upgrade closes this installed GUI, stops the current daemon through authenticated IPC, waits for process exit, replaces binaries while holding the existing runtime locks, and restarts components that were running. An active optional standard systemd user service is managed through `systemctl --user`, with PID and executable checks. Other active runtime profiles using the installed binaries must be stopped first. Uninstall removes installed artifacts and managed login autostart, while retaining credentials, identity, trusted devices, history, and preferences. [Installation guide](linux-install.md)

### Exact installation, upgrade, and removal

Run install/upgrade from the repository in the normal graphical login session, without sudo:

```sh
# First installation, or upgrade (builds native releases).
python3 scripts/install-linux.py install
# Reuse native release artifacts already built from this revision.
python3 scripts/install-linux.py install --skip-build
# A new CLI-only installation, without a GUI launcher.
python3 scripts/install-linux.py install --cli-only
# Removal from any directory; user data is preserved.
python3 "$HOME/.local/lib/lyteboard/install-linux.py" uninstall
```

Search **Lyteboard** in KDE's launcher, then add it to Favorites or pin it to the task manager. If the shell cannot find `lyteboard`, add `~/.local/bin` to its PATH as described in the guide. GUI launch uses an absolute path.

### Focused verification

```sh
cargo build --locked --release -p lyteboard-daemon -p lyteboard-cli
npm --prefix apps/desktop run tauri build -- --no-bundle --ci -- --locked
PYTHONDONTWRITEBYTECODE=1 python3 scripts/test_install_linux.py
cargo test --locked -p lyteboard-desktop desktop_preferences::
cargo clippy --locked -p lyteboard-desktop --bin lyteboard-desktop -- -D warnings
cargo fmt --all -- --check
desktop-file-validate contrib/desktop/io.github.arielyte.lyteboard.desktop
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/desktop_gui.py \
  --lifecycle-only --binary "$HOME/.local/lib/lyteboard/bin/lyteboard-desktop" \
  --driver /tmp/lyteboard-lan6d-drivers/bin/tauri-driver \
  --webkit-driver /tmp/lyteboard-lan6d-drivers/usr/bin/WebKitWebDriver
git diff --check
```

The three installer tests passed: real release installation, authenticated daemon upgrades, duplicate starts, CLI-only install, another active profile blocking replacement, missing artifacts, managed login-entry updates, preference preservation, and repeated data-preserving uninstall. Systemd profile/executable checks were simulated; no user service was installed or enabled. The focused desktop-preference Rust test, Clippy, formatting, desktop validation, frontend typecheck/Vite production build, and native release build passed. Sandbox restrictions initially prevented private-path/socket tests; they passed outside the sandbox.

**Actual KDE Wayland verification:** the installed desktop entry opened the release with `/usr/bin:/bin` as PATH and `/tmp` as the working directory. Starting from an offline daemon brought up the installed release daemon and authenticated IPC. Closing the native KDE window left `ping` successful. Reopening worked. Live upgrades changed both installed GUI and daemon PIDs, removed the old processes, and preserved five existing profile/settings files byte-for-byte. Repeated launches retained a single GUI and daemon. KDE reported `desktopFileName=io.github.arielyte.lyteboard`; the launcher and icon are registered. The installed CLI was already on the user's PATH. Login autostart remained off.

The focused native WebDriver run also passed start/stop/restart, concurrent daemon starts, saved GUI startup preference, login opt-in toggling, and close/reopen behavior using the installed GUI in an isolated nested KWin session. The normal installed GUI remained open in the primary session, verifying independent runtime profiles. Isolated portal/accessibility services emitted advisory warnings without test failures.

Limitations: installation is per-user and local, without distribution packages. Finish active transfers before upgrade; daemon restart discards ephemeral received items while persistent data survives. If interrupted during binary replacement, rerun installation before opening the GUI. Login/logout startup and a real active systemd-service upgrade were not exercised. Earlier manual binary copies must be moved aside before creating the managed shell symlinks. The installer leaves small lock files/empty directories after removal. Full unrelated regressions were not repeated.

## LAN-7A checkpoint — Windows platform foundation

LAN-6F remains complete. Linux is locally installed and operational, and the user has verified physical Linux/Android interoperability. LAN-7A adds native Windows daemon, CLI, and Tauri entry points using the same Rust LAN worker, TCP/Noise sessions, explicit pairing approvals, persistent trust/revocation, mDNS discovery/reconnection, bounded transfers, and SQLite history. The LAN wire protocol is unchanged.

### Windows implementation and security boundaries

- `crates/windows` contains the Windows FFI behind safe APIs. Other application crates retain their existing unsafe-code prohibition. `ipc::local` selects Unix sockets or Tokio byte-mode named pipes; bounded framing, decoding, request validation, client operations, daemon handlers, worker queues, and timeouts are shared. The 4 KiB control-frame limit, 32-client cap, two local bulk slots, and 20-second bulk deadline remain. Windows local binary streams end with one zero byte after the announced bounded payload; Unix keeps its half-close. Windows bulk downloads preserve the original validated media and bytes.
- The daemon runs as the launching user, without a Windows service or administrator privileges. CLI/GUI lifecycle launches the sibling `lyteboardd.exe` directly with `CREATE_NO_WINDOW`, serializes launches, and checks readiness through authenticated IPC. Authenticated shutdown releases the listener and daemon lock before acknowledging. Console Ctrl+C is supported when a console exists; IPC shutdown also works without a console.
- Runtime, profile, preferences, and history use the current user's LocalAppData Known Folder, normally `%LOCALAPPDATA%\Lyteboard`, with `runtime`, `profile`, and `settings` subdirectories. `LYTEBOARD_RUNTIME_DIR` and `LYTEBOARD_PROFILE` provide absolute local development/test overrides. Network/UNC paths, parent traversal, reparse points, non-private final objects, and hardlinked data/lock files are rejected. Directory handles deny delete-sharing and hold ancestors stable while persistent stores are open. Atomic replacement flushes a private temporary file and uses `MoveFileExW` with replacement and write-through flags. SQLite sidecars inherit the private history directory ACL; history remains opt-in and **unencrypted at rest**.
- Each created directory/file has an explicit user-SID owner and protected DACL granting full access only to that user; directories propagate this grant to children. Existing final objects are checked by handle for owner, every access grant, type, and links. Final directories also require a protected DACL and both child-inheritance flags, so a parent cannot broaden access later and SQLite sidecars inherit only the user grant. Secure exclusive file locks enforce daemon, launcher, profile, history, preferences, and GUI instances. Windows GUI duplicates exit; bringing an existing window forward is deferred. Lock failures fail closed on Windows.
- Pipe names include the user SID and a hash of the canonical runtime directory. Creation supplies an explicit user-only security descriptor, `FILE_FLAG_FIRST_PIPE_INSTANCE` for the initial instance, and `PIPE_REJECT_REMOTE_CLIENTS` on every instance. A replacement listening instance exists before dispatching a client, retaining ownership of the pipe name. Both ends validate the kernel-reported peer PID's process-token user SID against the current user before exchanging requests. Client opens use identification-only security QoS to prevent the server from impersonating them. Other users, unknown peers, and pipe-name squatting fail closed. Processes already running as the same user remain in the local trust boundary. [Microsoft named-pipe security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights), [remote-client rejection](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createnamedpipew)
- Identity seeds are encrypted by current-user DPAPI with UI forbidden and saved only as `identity.dpapi` in the private profile. Plaintext and decrypted buffers are zeroized. No machine-wide protection or plaintext fallback exists. Missing credentials on an existing profile, corrupt ciphertext, and DPAPI failures return errors without generating replacement keys. Public identity metadata and trust retain their existing formats and identity binding. [Microsoft DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)
- Windows clipboard operations deliberately return an unavailable error. Tray behavior and login startup are unavailable. Clipboard conversion/monitoring, GTK, Secret Service, Unix filesystem calls, and Unix signal handlers stay behind platform boundaries. No firewall changes, cloud infrastructure, installer, or packaging were introduced.

### Native Windows commands (PowerShell, normal user)

Use Rust/MSVC with the Windows SDK and C++ build tools, Node/npm, and WebView2 for the desktop. These are development build dependencies, not an elevation requirement for running Lyteboard. From the repository root:

```powershell
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
npm --prefix apps/desktop ci
npm --prefix apps/desktop run tauri build -- --debug --no-bundle --ci -- --locked
.\target\debug\lyteboard.exe daemon start
.\target\debug\lyteboard.exe ping
.\target\debug\lyteboard.exe status
.\target\debug\lyteboard.exe version
.\target\debug\lyteboard.exe network status
.\target\debug\lyteboard.exe daemon stop
.\target\debug\lyteboard-desktop.exe
```

CLI `--version` and daemon `--version` report their local build versions; CLI `version` queries the running daemon. The GUI can start/stop the daemon, configure the listener/discovery, pair/manage devices, and inspect/manage history. Clipboard sends/copies/restores are deferred. Closing the GUI leaves the daemon running. The listener still defaults to `127.0.0.1:0`; configure the device's actual on-link address for physical pairing. Windows firewall policy can block LAN TCP or mDNS: this milestone never adds rules automatically.

### Verification and current evidence

**Passed locally on Linux:**

```sh
cargo build --locked -p lyteboard-cli -p lyteboard-daemon
cargo test --locked -p lyteboard-core -p lyteboard-daemon -p lyteboard-protocol -p lyteboard-desktop
cargo clippy --locked -p lyteboard-core -p lyteboard-daemon -p lyteboard-cli -p lyteboard-desktop --all-targets -- -D warnings
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/lan_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py
cargo check --locked --target aarch64-linux-android -p lyteboard-core -p lyteboard-android
cargo fmt --all -- --check
git diff --check
```

All 87 affected Rust tests passed. The LAN harness passed pairing, authenticated delivery, trust persistence, changed-address reconnection, wrong-pin rejection, revocation, and shutdown. The simulated Wayland/X11 clipboard harness passed bulk limits, images, interrupted/excess IPC streams, manual/automatic application, and related history behavior. Socket/private-path tests required running outside the filesystem/network sandbox. Android's Rust core and UniFFI bridge type-checked for the existing ARM64 Android target; Android APK/hardware and graphical Linux acceptance were not repeated.

**Windows compilation checks passed on Linux**, using the installed Rust `x86_64-pc-windows-gnu` target and temporary MinGW headers/runtime/binutils plus a Clang compiler wrapper under `/tmp/lyteboard-lan7-cross`:

```sh
PATH="/tmp/lyteboard-lan7-cross/bin:/tmp/lyteboard-lan7-cross/usr/bin:$PATH" \
  cargo check --locked --target x86_64-pc-windows-gnu --all-targets \
  -p lyteboard-core -p lyteboard-cli -p lyteboard-daemon -p lyteboard-desktop -p lyteboard-windows
PATH="/tmp/lyteboard-lan7-cross/bin:/tmp/lyteboard-lan7-cross/usr/bin:$PATH" \
  cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets \
  -p lyteboard-core -p lyteboard-cli -p lyteboard-daemon -p lyteboard-desktop -p lyteboard-windows -- -D warnings
```

The Windows workspace also passed the same Clippy check with `--workspace --all-targets`, including the Android host crate. These compile/type-check application and test sources, including Windows FFI and bundled SQLite; they do **not** execute Windows code or establish a native MSVC build result. No Windows device is connected and no Windows runtime/Wine is available locally.

The existing `windows-2025` CI matrix now exercises the real Windows entry points through its workspace Clippy/tests/build and embedded-frontend desktop build, then runs `python apps/daemon/tests/windows_cli.py`. New Windows-only Rust tests cover DPAPI round-trip/tamper failure; user-only versus NULL DACLs; hardlinks/path traversal; named-pipe first-instance and peer-SID checks; durable identity and missing/corrupt credential rejection; live daemon lifecycle, duplicate starts, malformed/oversized frames, stalled clients, shutdown and restart. The Python harness covers concurrent sibling-daemon launchers, two-daemon Noise pairing and bidirectional text, binary-pipe bulk upload, exact persisted history bytes, identity/trust across restart, clipboard unavailability, and revocation. Native invocation:

```powershell
cargo test --locked --workspace
cargo build --locked --workspace
python apps/daemon/tests/windows_cli.py
```

**Native Windows runtime verification is pending.** The added CI checks have not been executed from this uncommitted workspace. Actual different-account access denial, remote SMB pipe rejection, Windows desktop rendering/lifecycle, physical Windows/Linux/Android transfers, multicast discovery, and behavior under real Windows firewall policy still require Windows acceptance. ACL/security checks type-check but have not run here. Device identity recovery requires the original Windows user's DPAPI credentials/profile; copying ciphertext alone is not a portable identity backup. Existing same-user processes, administrators, and compromised sessions are outside the local protection boundary. No commit or push was performed.

## Manual two-daemon demonstration

Run from the repository root on Linux. The demonstration uses GNOME Keyring in a disposable D-Bus session. Choose free loopback ports if either example port is occupied.

```bash
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
dbus-run-session -- bash
lan_demo_dir=$(mktemp -d /tmp/lyteboard-manual.XXXXXXXX)
mkdir -m 700 "$lan_demo_dir"/{run,data,config,alpha,beta}
printf %s disposable-lyteboard-demo-password | env -u GNOME_KEYRING_CONTROL \
  XDG_RUNTIME_DIR="$lan_demo_dir/run" XDG_DATA_HOME="$lan_demo_dir/data" \
  XDG_CONFIG_HOME="$lan_demo_dir/config" gnome-keyring-daemon --unlock \
  --components=secrets --control-directory="$lan_demo_dir/run/keyring" >/dev/null

a() {
  XDG_RUNTIME_DIR="$lan_demo_dir/alpha" LYTEBOARD_PROFILE="$lan_demo_dir/alpha-profile" \
    LYTEBOARD_DEVICE_NAME=Alpha LYTEBOARD_LISTEN_ADDR=127.0.0.1:47851 target/debug/lyteboard "$@"
}
b() {
  XDG_RUNTIME_DIR="$lan_demo_dir/beta" LYTEBOARD_PROFILE="$lan_demo_dir/beta-profile" \
    LYTEBOARD_DEVICE_NAME=Beta LYTEBOARD_LISTEN_ADDR=127.0.0.1:47852 target/debug/lyteboard "$@"
}

a daemon start
b daemon start
a status
a network listen 127.0.0.1:47851
b network status
a pair invite | b pair accept
a pair status
b pair status
```

Repeat the status checks until both display a verification code. Compare the complete codes, then enter the matching code at each prompt. `pair invite --qr` renders a new invitation with `qrencode` installed, and `pair accept` accepts the pasted payload on stdin.

```sh
a pair confirm
b pair confirm
a pair status
b pair status
a devices list
b devices list
```

Once both say `Paired`, send messages, restart both daemons, then revoke Beta:

```sh
alpha_id=$(b devices list | cut -f1)
beta_id=$(a devices list | cut -f1)
b send "$alpha_id" 'Hello from Beta'
a received
a send "$beta_id" 'Reply from Alpha'
b received
a devices rename "$beta_id" 'Beta laptop'

a daemon stop
b daemon stop
a daemon start
b daemon start
a devices list
b send "$alpha_id" 'After restart'

a devices remove "$beta_id"
a network status
b send "$alpha_id" 'Revoked message'  # Expected to fail.
a daemon stop
b daemon stop
exit
```

## Manual discovery and reconnection

Use these checks before revoking either device in the demonstration above. From the same shell, choose a local non-loopback interface. Use each device's own address when running on separate hosts.

```bash
read -r -p 'Local LAN IPv4 address: ' lan_ip
a network listen "$lan_ip:47851"
b network listen "$lan_ip:47852"
a network discovery on
b network discovery on
a network discover
b network discover
a devices list
b devices list
```

To exercise changed-address reconnection and shutdown over actual multicast, run the process harness below. With a single LAN IP it changes the listener's port. With a second IP on the same subnet it also changes the listener's IP.

```bash
python3 apps/daemon/tests/lan_cli.py --multicast "$lan_ip"
read -r -p 'Second local LAN IPv4 address on the same subnet: ' moved_ip
python3 apps/daemon/tests/lan_cli.py --multicast "$lan_ip" --move-to "$moved_ip"
```

To use a manual fallback for an existing pin, disable discovery and save the peer's current IP and port. This example uses Alpha's loopback listener from the two-daemon setup.

```bash
b network discovery off
b network discover
a daemon stop
a daemon start
b devices address "$alpha_id" 127.0.0.1:47851
b devices list
b send "$alpha_id" 'Manual fallback'
```

For a restart-persistent discovery opt-out, set `LYTEBOARD_DISCOVERY=off` in the daemon's environment. The CLI toggle applies to the running daemon. Loopback listeners leave multicast paused.

## Manual clipboard demonstration

Start each daemon from its graphical session and pair the devices using the steps above. Use separate graphical sessions to compare selections independently. On the sending device, enter a peer ID shown by `devices list` and seed a short synthetic value:

```bash
lyteboard daemon start
lyteboard devices list
read -r -p 'Paired device ID: ' peer_id
printf 'Lyteboard test ✓\n' | wl-copy --type 'text/plain;charset=utf-8' --sensitive
lyteboard clipboard send "$peer_id"
```

On the receiver, check the default and copy the newest received text. On Wayland, compare its bytes without printing the clipboard:

```bash
lyteboard clipboard auto
lyteboard clipboard copy
wl-paste --no-newline --type text | cmp - <(printf 'Lyteboard test ✓\n')
lyteboard clipboard auto on
```

Send a different value from the first device and compare again on the receiver. Use `lyteboard clipboard auto off` to disable automatic writes, or `lyteboard clipboard copy --index 2` to copy the second-newest message when available. For multiple recipients, use `lyteboard clipboard send "$peer_id" "$other_peer_id"`, with each ID from `devices list`. The CLI reports how many devices acknowledged the text.

For an X11 session, replace the Wayland seed and check with:

```bash
printf 'Lyteboard test ✓\n' | xclip -selection clipboard -in -target UTF8_STRING -silent
xclip -selection clipboard -out -target UTF8_STRING | cmp - <(printf 'Lyteboard test ✓\n')
```

### Larger text and images

After pairing, send larger text from standard input without passing it as a shell argument:

```bash
python3 -c 'import sys; sys.stdout.write("Lyteboard ✓\n" * 30000)' | lyteboard send "$peer_id" --stdin
```

For an image, put a synthetic PNG on the clipboard, send it to a paired device, and restore it on the receiver:

```bash
# Sender, with sample.png a local test image
wl-copy --type image/png --sensitive < sample.png
lyteboard clipboard send "$peer_id"

# Receiver
lyteboard received
lyteboard clipboard copy
wl-paste --no-newline --type image/png | sha256sum
```

On X11 substitute `xclip -selection clipboard -in -target image/png -silent < sample.png` and `xclip -selection clipboard -out -target image/png | sha256sum`. For PNG input, compare the receiver's hash with `sha256sum sample.png` on the sender. For JPEG or WebP, use the matching MIME type on the sender and read `image/png` on the Linux receiver. The PNG hash differs because the local clipboard view has a different encoding.

## Verification

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
python3 apps/daemon/tests/lan_cli.py
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::
```

- **Simulated discovery:** Rust tests feed synthetic resolved/removed records to the cache and cover malformed, self, loopback, broadcast, and off-link advertisements. They also check retry bounds and deterministic duplicate-session selection.
- **Real TCP, multicast disabled:** the process harness verifies manual fallback after an IP change, rejects an address serving a different Noise identity, and tests persistent trust, revocation, and shutdown.
- **Actual multicast:** the same harness exercises on-host multicast across real LAN interfaces. It checks discovery before pairing, withdrawal on disable and shutdown, and automatic reconnection after a listener address change with the same saved identity. Separate physical hosts were not used.

Clipboard-focused verification from the repository root after building the CLI and daemon:

```sh
cargo test --locked -p lyteboard-core --lib bulk::
cargo test --locked -p lyteboard-core --test lan_tcp bulk
cargo test --locked -p lyteboard-core --lib clipboard::
cargo test --locked -p lyteboard-protocol network_payloads
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/clipboard_cli.py --kwin --x11
cargo test --locked --workspace
```

- **Simulated clipboard adapters:** the process harness uses real daemon IPC, Noise, and TCP. It checks exact 1 MiB Unicode and 10 MiB PNG boundaries, oversized text and images, interrupted and excessive IPC streams, image integrity, multiple recipients, and loop prevention.
- **Real graphical selections:** independent virtual KWin Wayland sessions and nested Xwayland displays round-tripped PNG, JPEG, and WebP byte for byte using synthetic clipboard data. This exercised actual clipboard MIME discovery and reads and writes, isolated from the primary desktop selection. Native Xorg remains unverified.
- **LAN-4B results:** all 74 workspace tests passed. The focused TCP tests rejected a tampered chunk and discarded an interrupted transfer before reconnection. The simulated and real clipboard harnesses passed, as did the separate two-daemon CLI harness with mDNS disabled. Formatting, focused Clippy with warnings denied, and `git diff --check` passed.

## Remaining work

Daemon integration and service advertisement are shared by Linux and Windows; Windows runtime and physical interoperability acceptance remain pending (see LAN-7A). Binding to a new local IP after DHCP or interface changes still requires changing the listener or restarting the daemon with the updated `LYTEBOARD_LISTEN_ADDR`. Multicast can be blocked by the LAN. Use the paired device’s manual address for a current on-link fallback. Scoped IPv6 link-local addresses are outside the current wire format. Connection status follows confirmed TCP sessions and can lag a silent link failure until keepalive detects it. Image MIME availability depends on the source application and clipboard owner. Animated images and file lists are outside the supported formats. Bulk transfers need LAN-4B at both endpoints. The desktop clipboard manager can retain a copy independently. Restart the daemon from the graphical session if automatic clipboard access fails.

## LAN-7B — native Windows clipboard (runtime acceptance pending)

The Windows adapter now supports manual clipboard send/copy, automatic application,
and selected-recipient synchronization through the existing shared daemon/CLI/GUI
paths. Privacy defaults are unchanged: sending, application and history remain
opt-in. Tray, login startup and packaging are still outside this milestone.

`crates/windows/src/clipboard.rs` owns the Win32 FFI, HGLOBAL lifetime and hidden
message-only windows. `crates/core/src/clipboard_windows.rs` adapts it to the shared
clipboard interface. Reads/writes run on blocking workers. OpenClipboard contention
retries every 10 ms for at most 500 ms, then returns a retryable error without
emptying the existing clipboard. Native delayed rendering by another application
can still block GetClipboardData; it has no application-enforced cancellation.

Text uses CF_UNICODETEXT with strict UTF-16 decoding and the existing UTF-8 byte
limit, supporting Hebrew, emoji and multiline content. Images accept registered
PNG, JFIF/JPEG and WebP formats plus bounded uncompressed 24/32-bit DIB and standard
32-bit bitfield V4/V5 layouts. Unsupported palettes, compression, masks and embedded
V5 profiles are rejected. PNG/JPEG/WebP publication creates PNG and top-down BGRA
DIBV5 with alpha masks for application compatibility. Local conversion does not
replace the original payload: network transfer, history and resend retain original
encoded bytes. Existing image validation, dimensions, decoded size and encoded
payload limits apply; local PNG conversion may fail if it exceeds the PNG limit.

AddClipboardFormatListener/WM_CLIPBOARDUPDATE supplies native change events with
coalesced sequence numbers, without clipboard polling. Startup skips the baseline;
reads reject replaced selections. The shared sender still enforces trusted selected
recipients, quiet period, event age, echo fingerprints and duplicate suppression;
reconnection does not replay stale clipboard content.

Automatic reads skip ExcludeClipboardContentFromMonitorProcessing and zero-valued
CanIncludeInClipboardHistory/CanUploadToCloudClipboard markers. Publications set
all three exclusion markers before content. These indicators are advisory and do
not guarantee secret detection or prevent other same-session applications reading
content. See Microsoft’s [clipboard formats documentation](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats).
Clipboard access requires the user's interactive Windows desktop; service/session
isolation, RDP clipboard redirection, real application paste and display/session
loss still need native acceptance. A failed native listener reports inactive sync;
explicit enable retries it. Clipboard publication is not atomic across formats:
a failure after EmptyClipboard can leave partial marked content.

### Focused verification

- Linux: six bulk tests (including new DIB/alpha roundtrip and hostile/truncated
  headers), three Linux clipboard tests, and two shared synchronization tests passed.
- Windows GNU cross-checks cover core, Windows FFI, daemon, CLI and desktop;
  all-target Clippy passed with warnings denied. Android ARM64 core/bridge checks
  passed. Linux core/daemon all-target Clippy, formatting and diff checks passed.
- No Windows host or Wine is available here. Compilation is not native runtime
  verification. The existing Windows CLI harness now expects native copy success.
- Two opt-in tests replace the real Windows clipboard. Run only in a disposable
  interactive desktop, serially:

```powershell
cargo test --locked -p lyteboard-core native_unicode_notifications_privacy_and_images -- --ignored --test-threads=1
cargo test --locked -p lyteboard-windows locked_clipboard_has_bounded_retry_and_recovers -- --ignored --test-threads=1
python apps/daemon/tests/windows_cli.py
```

These cover native Unicode, notifications, exclusion handling, image publication,
and bounded lock contention. Physical Windows/Linux/Android clipboard transfers,
selected-recipient auto sync, actual application paste and multi-device echo
acceptance remain pending. Linux/Android production clipboard behavior is unchanged.

### Deferred engineering backlog (not implemented in LAN-7B)

Independent audit verification found no confirmed issue requiring Windows development
to halt. Keep these separate from native clipboard implementation:

- Explicit revoked-device recovery and tombstone management.
- Bounded Wayland watcher recovery.
- Windows TCP keepalive and stale-session detection.
- Measurement of LAN worker blocking and persistence latency.
- Serialized IPC diagnostic bounds.
- Queued and in-flight delivery regression coverage during connection convergence.
- Legacy protocol and identity compatibility review.
- Shared cross-platform behavioral regression tests.

The previous LAN-7A note describing an uncommitted workspace predates commit
`2d64491e8fd01b2979a1c2255f21b5e28a0e9a40`; this phase started from that clean commit.


## LAN-7C — Windows desktop integration (native acceptance pending)

The shared Tauri frontend now uses the Windows clipboard adapter for GUI send and
history restore as well as incoming-item copy. Pairing, device rename/address/removal,
listener/discovery, received metadata, selected-recipient automatic synchronization,
history previews/resend/delete and settings continue through the shared authenticated
IPC commands. No separate frontend or daemon protocol was introduced. Existing
foreground/focus refresh reconnects to a restarted daemon; failures do not require
restarting the GUI.

The native Windows notification-area menu uses Tauri's tray API, with Open, send
to the Devices selection, pause/resume automatic synchronization, daemon/session
status, last-action feedback, Quit GUI, and Stop daemon and quit. Left click opens
the window. Action handlers and snapshots are shared with the Linux tray through
`tray_common.rs`; Linux retains its StatusNotifier backend. Tray creation/update
errors leave/show the window and report actionable feedback. Explorer restart,
icon overflow and taskbar behavior need native acceptance.

Start daemon when Lyteboard opens, close to tray and minimize to tray are persisted,
independent opt-ins. Native minimize events and the existing toolbar action respect
the minimize preference. Without an available tray, hiding fails and normal window
close stays available. Closing/quitting the GUI leaves the daemon running unless
Stop daemon is explicitly selected. The existing private GUI lock prevents duplicate
windows per runtime profile; a duplicate Windows launch exits without foreground
activation of the existing window. The authenticated launcher/daemon locks continue
to serialize concurrent daemon starts. No single-instance protection was weakened.

Open Lyteboard at login independently registers the quoted current executable under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Lyteboard`.
It requires no administrator access, does not start the daemon unless that separate
preference is enabled, and never edits HKLM or creates a service/task. Paths with
spaces/Unicode are quoted; unsupported/control-containing or over-260-character
commands are rejected. Registration changes refuse an existing different command.
Moving the executable can therefore require removing the old user Run entry before
registering the new path. Windows Startup Apps policy can disable a registered entry;
the GUI reports registration, not a guarantee that Windows will execute it.
See [Microsoft Run key documentation](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)
and [Tauri tray API](https://v2.tauri.app/learn/system-tray/).

Startup errors retain sibling-executable/readiness diagnostics; tray errors also
appear in the window and menu. Windows pairing/delivery failures retain their cause
and suggest checking the current LAN listener, same-network reachability and private
network firewall permission. No firewall rule is created or changed. Clipboard
errors identify interactive-session access and retry; LAN-7B contention handling
and clipboard limits remain unchanged. All privacy defaults remain off/opt-in.
The deferred backlog above is untouched. Packaging/installers remain deferred.

### Verification evidence

- Passed locally: Windows GNU all-target Clippy (warnings denied) for desktop and
  Windows FFI, including new registry and desktop-preference test sources. Resource
  compilation used the installed LLVM tool, not a stub:

```sh
RC_x86_64_pc_windows_gnu=/usr/bin/llvm-windres cargo clippy --locked --target x86_64-pc-windows-gnu -p lyteboard-desktop -p lyteboard-windows --all-targets -- -D warnings
```

- Passed: Linux desktop/Windows-boundary all-target Clippy, frontend typecheck,
  lint, formatting and Vite production build; seven shared network regressions,
  six bulk/image regressions, and the Linux desktop preference/login-entry test.
  That private-path test initially failed under sandbox UID remapping and passed
  unchanged outside it. Android ARM64 core/bridge checks, Rust formatting and diff
  checks also passed.
- Compilation does not establish native behavior. No Windows device or Wine is
  available here. The Windows CI matrix already runs workspace tests, Clippy,
  embedded-frontend compilation and the Windows daemon harness; no CI run was
  triggered or verified for this uncommitted work. New Windows tests use isolated
  HKCU test registration and temporary private preferences, never the real Run entry.
- Native MSVC build, GUI rendering, tray and login behavior remain unverified.
  Linux GUI/physical Android acceptance was not repeated; no frontend behavior or
  Android production paths were changed.

### Native Windows acceptance (normal user, disposable interactive desktop)

Build with MSVC/Windows SDK, WebView2 and Node installed; keep the GUI, CLI and daemon
from the same build in the same directory. Clipboard tests replace clipboard data.

```powershell
cargo test --locked -p lyteboard-desktop -p lyteboard-windows
cargo clippy --locked -p lyteboard-desktop -p lyteboard-windows --all-targets -- -D warnings
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
npm --prefix apps/desktop ci
npm --prefix apps/desktop run tauri build -- --debug --no-bundle --ci -- --locked
python apps/daemon/tests/windows_cli.py
cargo test --locked -p lyteboard-core native_unicode_notifications_privacy_and_images -- --ignored --test-threads=1
cargo test --locked -p lyteboard-windows locked_clipboard_has_bounded_retry_and_recovers -- --ignored --test-threads=1
Start-Process .\target\debug\lyteboard-desktop.exe
.\target\debug\lyteboard.exe status
```

Manual acceptance checklist:

- New preferences: daemon auto-start, login startup and clipboard/history automation
  are off. Start/stop daemon from Settings, refresh/focus, restart externally and
  verify GUI reconnection. Try missing sibling daemon and inspect the error.
- Launch GUI twice: one window/process per runtime profile. Concurrent CLI/GUI
  daemon starts retain one daemon. Separate explicit runtime profiles stay isolated.
- Tray: open by left click/menu; status changes after daemon stop/restart and peer
  connection. Select peers in Devices, send via tray and check delivery/error notice.
  Pause/resume preserves recipients/directions. Test close/minimize opt-ins, restore,
  Quit GUI (CLI ping still succeeds), and Stop daemon and quit (CLI ping fails).
- Toggle login registration independently of daemon auto-start. Inspect
  `Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name Lyteboard`
  when enabled; disable and verify only that value is removed. Test a path with
  spaces/Unicode, then an actual sign-out/sign-in with both daemon preferences.
- Pair with Linux/Android using the actual LAN listener and matching verification
  codes. Test cancel/expiry, rename/address/removal, discovery and manual fallback.
  With firewall access blocked, verify useful failure feedback; change permissions
  only deliberately outside Lyteboard, then retry.
- Send/receive Hebrew, emoji, multiline text and PNG/JPEG/WebP through GUI and tray.
  Test incoming-item copy, opt-in automatic application, selected-recipient sync,
  echo suppression, history preview/restore/resend and original-byte retention.
  Test contention retries, locked/unavailable session and startup without peers.


## LAN-8A — Linux and Android reliability hardening

Linux is the primary release platform and Android its companion. Windows code is
preserved; native Windows acceptance and distribution are deferred pending resolution
of Smart App Control/signing requirements. This phase adds no Windows-specific
features or distribution packaging. Prior independent audit verification established
that revocation itself works, while explicit recovery and Wayland watcher lifecycle
needed targeted hardening; the unrelated backlog stays deferred.

### Explicit revocation recovery

`Endpoint::revoked_devices` exposes tombstones separately from active trust.
`Endpoint::forget_revoked` durably removes only a revoked record, rejects active or
unknown identities, invalidates any remaining channel reservations, cancels previously
published local invitations and never creates
trust. The existing general `Endpoint::forget` semantics are unchanged. Nothing
expires tombstones automatically. The 32 active/128 total record limits are unchanged;
forgetting a tombstone deliberately frees one total-record slot.

CLI commands:

```sh
lyteboard devices revoked
lyteboard devices forget-revoked DEVICE_ID --yes
```

The required `--yes` acknowledges removal of the revocation. Linux GUI Devices →
Revoked devices lists the labels and full IDs, explains the consequences and requires
an explicit second confirmation. Android Settings → Manage device connections shows
revoked records even when no paired devices remain and offers a confirmation dialog.
The typed Android API and local daemon command also require a confirmation flag.
Fresh pairing still requires a new single-use invitation, comparison of matching
verification codes and explicit approval on both endpoints. If the other endpoint
still has a binding, revoke/forget that binding there deliberately as well before
pairing again. Recovery never reconnects or silently trusts the forgotten identity.

The LAN protocol and cryptography are unchanged. Local IPC gained additive paginated
Revoked/ForgetRevoked controls, reusing the existing four-entry Devices reply and
4 KiB bound; update GUI, CLI and daemon together. The Android typed Snapshot gains a
separate revokedDevices list; regenerate bindings with the Rust bridge when building
its application.

### Bounded Wayland recovery

Per-offer pipe creation/empty/no-MIME errors skip that offer, publish an ignore event
and continue monitoring. This prevents a pending older selection being transmitted
when a newer offer cannot be read. Compositor/connection failures terminate that
subscription and trigger at most three Linux restart attempts with 250/500/1000 ms
backoffs. Each new monitor suppresses its initial selection. Each subscription has a
fresh automatic-send permission token and duplicate cache; tokens from failed watchers
are permanently invalidated, so old queued clipboard changes cannot become valid
when monitoring recovers. Existing transfer acknowledgments, recipient selection,
sensitive-offer suppression and no-replay-on-reconnect semantics remain intact.

During recovery the sender reports inactive, with its last error. After exhaustion
it reports that monitoring stopped and asks the user to check the graphical session
and explicitly enable sync again. Saved direction/recipient preferences are retained.
Turning sync off aborts the supervisor and drops the monitor, canceling active event
waits. Windows retains its previous no-automatic-restart policy.

Initialization admission now uses a non-waiting semaphore acquisition. A timed-out
or canceled initializer retains the sole permit until its thread actually exits;
retries fail promptly rather than queueing or spawning more workers. Cancellation
is recorded before/after library construction and uses the native cancel handle as
soon as it exists. **The upstream synchronous constructor cannot be forcibly canceled**:
a hung compositor can leave one quarantined initialization thread until that call
returns. Its permit is deliberately not released early. Compositor restoration or
an explicit daemon restart may still be needed in that case; there is no unbounded
replacement-thread strategy. Caller startup timeout and daemon shutdown remain bounded.

### Focused evidence and limits

Passed:

- Eight persistent-storage tests, including a new 128-tombstone capacity/free/reload
  test and rejection of recovery on active/unknown records. Private-storage tests
  ran outside sandbox ancestor-owner remapping, without weakening storage checks.
- A real loopback TCP regression proves old-session invalidation, authentication
  rejection after forgetting, and successful fresh pairing only after matching
  approvals on both endpoints. No physical network/devices were used.
- Five Linux clipboard tests and three shared sync tests, including simulated
  offer-error classification, stalled-initializer cancellation/permit retention,
  and invalidation of old automatic jobs across recovery generations.
- Thirteen existing protocol/framing/wire tests; focused all-target Clippy for core,
  daemon, CLI, desktop and Android bridge; frontend typecheck/lint/format and Vite
  production build; Android ARM64 Rust core/bridge checks; Windows GNU compilation
  of desktop, daemon and CLI (using LLVM windres); Rust formatting/diff checks.

Wayland lifecycle tests are simulated; live compositor disconnect/restart, actual
post-recovery automatic delivery and physical Android pairing/recovery acceptance
were not run. The Android Kotlin compile attempt could not start: the default Gradle
cache was not writable in the sandbox, and retrying with a writable temporary cache
required downloading uncached Gradle 8.14.8, which failed with socket EPERM. Kotlin/UI
compilation, generated-binding integration, APK and physical-device acceptance remain
pending; the Rust Android bridge type-check is not a substitute. No CI or native
Windows acceptance is claimed.

Native follow-up (with the existing graphical/Android build prerequisites): verify
canceling both recovery dialogs changes nothing; revoke, restart, forget, restart,
then pair with a fresh invitation on Linux/Android. Restart the compositor during
selected-recipient sync: no baseline/old clipboard content should be transmitted,
new changes should send after recovery, sync-off should cancel retries, and prolonged
failure should become inactive with a clear status. Confirm sensitive offers still
remain local. Build Android with `apps/android/gradlew -p apps/android :app:compileDebugKotlin`
(or the existing assembleDebug flow that regenerates bindings) in a provisioned SDK/JDK
environment before releasing this change.

## LAN-8A stabilization and CI investigation

Preserved the existing LAN-8A working tree at `b2e233d9c4b7ab8ff4233e2a43e310298933ec6e`.
Windows distribution/native acceptance stays deferred; this investigation adds no
Windows features and changes no ACL acceptance rule.

### Windows CI #20

Retrieved the actual [run #20](https://github.com/arielyte/lyteboard/actions/runs/48050636802)
and Windows job 147423141254 logs through the GitHub connector. At 2026-12-08
11:36:08 UTC, `tests::private_storage_rejects_broad_dacl_hardlinks_and_path_escape`
failed at `crates/windows/src/lib.rs:472:48`, opening the `std::fs::write`-created
`sqlite-sidecar`. Explicit private-directory creation had already succeeded. Ubuntu
completed successfully; Windows tests failed, and its later build/native harness
steps were skipped. That run predates the uncommitted LAN-8A work.

The fixture uses default-token ownership for an ordinarily created child, unlike
production `Security::new`/CreateFileW, which explicitly sets the current user SID
and protected user-only DACL. An elevated token can default new child owners to
Administrators even while inheriting a user-only DACL. Inheritance supplies access
rules, not a guarantee of current-user ownership. **The historical logs do not dump
owner/ACL details, so that particular runner owner mismatch remains a hypothesis,
not native proof.** It is not evidence that broad ACLs should be accepted.

The smallest fixture correction explicitly sets only the inherited sidecar's owner
to the current user, modeling supported normal-user SQLite creation. Its inherited
DACL is untouched and must still pass the original validator. The test logs the
original validation result before owner assignment. Production owner rejection now
has a distinct diagnostic; validation remains strict about owner, grants, masks,
protected directory inheritance, reparse points and hardlinks. Broad/NULL DACL,
path-escape and hardlink rejection tests remain enabled. Elevated applications whose
third-party-created files default to another owner still fail closed; this change
does not claim broader production support for elevated execution.

Windows GNU all-target Clippy passed for the boundary crate. There is no local
Windows runtime. The next native CI run must verify the original-sidecar diagnostic
(owner mismatch versus some other validation failure), successful inherited-DACL
validation after explicit fixture ownership, and all subsequent negative checks.
If that assertion still fails, the DACL/inheritance hypothesis needs further native
inspection; compilation cannot resolve it. Run on Windows without skipping tests:

```powershell
whoami /user
cargo test --locked -p lyteboard-windows tests::private_storage_rejects_broad_dacl_hardlinks_and_path_escape -- --exact --nocapture
cargo test --locked -p lyteboard-windows
```

No CI rerun was triggered and no post-fix native pass is claimed.

### Live Linux verification

Built only the CLI and daemon needed by the acceptance harness. Added
`apps/daemon/tests/lan8a_stabilization.py`, reusing disposable keyring/profile and
nested KWin helpers. It uses synthetic content and never changes the primary desktop
clipboard. It pauses the sender daemon, queues an old clipboard change, restarts only
its isolated compositor at the same socket, seeds a replacement baseline, and resumes
the daemon. It checks that neither stale value arrives, then checks actual encrypted
delivery of a fresh clipboard change. It samples watcher thread counts twenty times
and requires at most one; the semaphore/lifecycle unit tests provide the separate
structural bound. This is real KWin/TCP/IPC verification on one Linux host, not a
physical-device result or an exhaustive proof over all compositor failure modes.

The harness completed successfully (exit 0), including cleanup.
The same harness checks revoked-record listing, refusal without `--yes`, preservation
of the tombstone after that refusal, confirmed forgetting, absence of restored active
trust, and persistence across daemon restart. GUI/Android dialog confirmation still
requires manual acceptance; CLI/backend verification does not establish native UI
interaction. The first harness attempts exposed restart-readiness and duplicate-pidfd
cleanup defects in the test helper; those were corrected without changing production
watcher behavior.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/lan8a_stabilization.py
```

### Android toolchain attempt and remaining acceptance

Located JDK 21 at
`/home/ariel/.config/craft-anything/engines/jdk/jdk-21.0.12.1+1`; the local
`/opt/android-sdk` contains platform-tools only. The expected Gradle wrapper cache
is absent. Attempted both Kotlin compilation and APK generation with that JDK and
a writable temporary Gradle cache:

```sh
JAVA_HOME=/home/ariel/.config/craft-anything/engines/jdk/jdk-21.0.12.1+1 \
GRADLE_USER_HOME=/tmp/lyteboard-lan8a-gradle \
apps/android/gradlew -p apps/android :app:compileDebugKotlin :app:assembleDebug --offline
```

The wrapper still needs uncached Gradle 8.14.8 before Gradle's offline flag applies;
its download failed with socket EPERM. No Kotlin compilation or new APK was produced.
No production setting was changed to accommodate the sandbox. Run the command in a
provisioned JDK/SDK/NDK environment with its existing populated cache; the Android
build must regenerate the UniFFI Snapshot/forgetRevoked bindings from this Rust tree.

Manual UI acceptance remains: Linux Devices → Revoked devices and Android Settings →
Manage device connections; cancel forgetting and verify the record remains, confirm
forgetting and verify no active trust, restart, then pair using a new invitation and
matching approvals. Test recovery exhaustion (leave isolated compositor down),
sync-off during retries, sensitive clipboard offers after recovery, and a deliberately
stalled compositor constructor. The existing single quarantined-constructor limitation
remains documented; no test here claims forced cancellation inside the upstream
synchronous constructor. No physical Android or native Windows acceptance is claimed.

## LAN-8B — IPC diagnostic bounds and receipt regressions

Preserved LAN-8A, including its successful isolated live KWin recovery evidence.
Linux remains primary, Android its companion, and Windows distribution remains
deferred. Runtime latency measurement belongs to the performance phase; legacy
protocol/identity review belongs to the security phase. Neither was implemented.

ClipboardPreferences send/apply diagnostics and the corresponding ClipboardAuto /
ClipboardSync status diagnostics are capped at serialization to **512 JSON bytes per
string, including quotes**. The prefix calculation accounts for quote/backslash,
short control escapes, six-byte control escapes and UTF-8 Unicode. Truncation respects
character boundaries and reserves space for an explicit `...` marker; values within
the budget are unchanged. Stored preferences and recipient IDs are not truncated.
With 32 full hex recipient IDs, all worst-width booleans, both full-budget diagnostics
and the versioned response envelope, the preferences response measures **3,364 bytes**.
The existing 4,096-byte control-frame limit and LAN wire protocol are unchanged.

All daemon control response sends now preflight the serialized response. If some
other response still exceeds the bound, the daemon returns the existing generic
FrameTooLarge IPC error before writing any original frame bytes. It does not send
an oversized frame, silently discard the reply, log its private contents or expose
the original oversized diagnostic through the fallback. Transport/write failures
remain transport errors. The serializer bounds affect output only and retain the
existing JSON field shape; clients can show a visibly truncated diagnostic.

A deterministic session regression covers both public-key orderings with an already
acknowledged delivery, one sent/in-flight Pending::Ack and a queued job on the losing
channel. Convergence explicitly fails the pending receipts, signals cancellation,
leaves the winner mailbox empty, and preserves the completed receipt. Matching late
ACK updates cannot turn failed receipts into Delivered; late displaced-task completion
cannot remove the winner. A newly registered connection also has no queued replay.
These are session/queue state-machine tests, not physical network timing tests.
No concrete delivery implementation defect was found; only regression coverage was
added to sessions.rs. In-flight failure still means delivery was unconfirmed: a peer
may have received content before its ACK was lost, so automatic replay remains unsafe.

Focused checks passed:

- Three new diagnostic tests cover maximum preferences, exact serialized thresholds,
  overflow markers, quotes, backslashes, control characters, Hebrew and emoji.
- All prior protocol unit/wire regressions passed (15 tests before the final added
  maximum-size fixture; the three diagnostic tests were rerun together afterward).
- Three session tests, two async response framing tests (including exact 4,096 and
  4,097-byte cases), and three LAN-8A synchronization regressions passed.
- Linux all-target Clippy for protocol/core/daemon/CLI/desktop, Windows GNU all-target
  Clippy for daemon/CLI/desktop, and Android ARM64 Rust core/bridge checks passed.
  Rust formatting and diff checks passed. No frontend source changed or unnecessary
  frontend/native build was run. Windows compilation is not native acceptance;
  Android Rust checks are not Kotlin/APK verification. Existing native/Android and
  signing limitations remain as recorded above; no CI run was triggered.

Focused reproduction commands:

```sh
cargo test --locked -p lyteboard-protocol diagnostic_bounds_tests
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::sessions::
cargo test --locked -p lyteboard-daemon --bin lyteboardd response_bounds
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::sync::
```


## LAN-9A — automatic Linux LAN networking

PRODUCT_SPEC.md remains authoritative. New Linux profiles without an environment or
saved listener override automatically select one active physical LAN interface.
Selection requires a Linux sysfs device-backed interface, excludes point-to-point and
known loopback/container/bridge/VMware/VPN/mobile-interface names, and accepts only
RFC1918 IPv4 or IPv6 ULA addresses. IPv4 is preferred within an interface. Multiple
eligible physical interfaces or multiple preferred-family addresses on one interface
are deliberately ambiguous: the daemon remains loopback-only and explains how to
choose an explicit address under Settings → Advanced networking. There is no guessed
route preference or wildcard binding. Unknown virtual NICs with no sysfs device are
excluded even when named like Ethernet. Guest VM NIC classification, unusual physical
interface names, public-address-only LANs and scoped link-local IPv6 need manual
configuration or further platform acceptance; name/metadata filtering is not a universal
VPN detector, and Lyteboard does not alter OS routing.

The listener prefers TCP port 47851 on the selected address, falling back to an OS
assigned port on that same address only if the preferred port is occupied. Other bind
failures fall back to loopback with a user-facing problem. Pairing invitation data uses
the bound endpoint; automatic mode refuses to issue a loopback QR when no suitable LAN
is available. Existing explicit code verification/approvals, credential persistence,
revocation, payload/resource limits and clipboard privacy defaults remain unchanged.

Topology is rechecked on the existing scheduler every five seconds. Address/interface
changes cancel old invitations/pairing, close the old listener and explicitly fail
unconfirmed deliveries. New hints/advertisements are scoped to the selected address;
automatic outgoing candidate validation is restricted to its subnet. The existing
mDNS hint cache and bounded trusted-pin reconnect scheduler are reused, with no new
network daemon or probing mechanism. Previously accepted handshakes cannot join the
new listener generation, and the eight-handshake admission pool is shared across
listener replacement. No pending payload is replayed on a new network.

A Wi-Fi interruption shorter than the refresh interval, including a same-IP network
switch, can instead be detected by existing Linux TCP keepalive/transfer deadlines;
there is no SSID watcher or claim of instantaneous detection. Physical DHCP renewal,
Wi-Fi handoff and prolonged interruption remain manual acceptance items.

Manual saved listeners and LYTEBOARD_LISTEN_ADDR retain precedence. Settings hides
listener/discovery editing in Advanced networking and offers Use automatic networking.
CLI `lyteboard network automatic` clears the saved listener override; an environment
override must be removed before restarting instead. User-disabled discovery stays off.
The GUI shows the selected mode/problem and same-LAN/firewall/guest-isolation guidance.
Pairing/delivery errors retain troubleshooting guidance, and an endpoint change resets
the open pairing dialog so it cannot keep displaying an old QR. No firewall rule is
created or changed. The local IPC Status reply gains automatic/problem fields and a
ListenAutomatic command; update daemon/CLI/GUI together. Problem diagnostics use the
LAN-8B serialized bound. Windows retains its previous listener behavior; automatic
selection is Linux-only and Windows compilation compatibility is maintained.

### Verification

Passed fourteen focused daemon networking regressions, including physical/loopback/
virtual selection fixtures, multi-interface and multi-address ambiguity, recomputed
DHCP/loss decisions, worker containment for unsuitable topology, preferred-port
collision/fallback, stable port availability, wildcard bind rejection, QR endpoint
matching, network-transition receipt failures/no replay, discovery validation and
LAN-8A/LAN-8B synchronization/convergence coverage. Socket cases needed normal host
access rather than the sandbox's EPERM. Topology fixtures simulate interfaces; they
do not change the host's real addresses or disconnect its Wi-Fi.

The new `automatic_network_cli.py` harness passed with two disposable profiles and an
isolated keyring on the host's real physical Wi-Fi interface. Both selected its LAN
address, the second handled the occupied preferred port without switching interfaces,
QR invitations paired with matching approvals, text delivery succeeded, and mDNS
trusted reconnection/delivery passed after daemon restart. Manual loopback override
and return to automatic mode passed. This is on-host live TCP/multicast verification,
not physical Android interoperability. The test creates only disposable network
profiles; it never uses the user's clipboard or changes firewall settings.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/automatic_network_cli.py
```

Linux all-target Clippy, Windows GNU all-target Clippy, Android ARM64 Rust checks,
frontend typecheck/lint/format and production build, sixteen protocol unit/wire
regressions and the two LAN-8B response-boundary tests passed. No Windows native
runtime or CI rerun is claimed. Existing Windows CI fixture-confirmation and Android
Kotlin/APK-generation limitations remain open. Graphical frontend interaction and
physical phone pairing with automatic setup have not been accepted by these checks.

Manual follow-up: start with a fresh profile on one Wi-Fi connection, open pairing,
scan on Android, compare and approve both codes, and share text/images. Verify that
additional virtual interfaces do not change the listener. With two physical LANs,
verify loopback containment and the explanation before choosing an explicit address.
During a controlled DHCP/Wi-Fi change, check `lyteboard network status` after five
seconds, confirm old QR rejection and explicit failed receipt states, then generate a
fresh QR and test trusted discovery/reconnection. Test a blocked listener port, guest
Wi-Fi isolation, no usable interface, discovery disabled and a saved/environment
override. Do not disable the host firewall or broaden its rules automatically.

### LAN-12 design instruction (future phase only)

Relevant installed UI/UX design skills, including frontend-design, ui-ux-pro-max and
impeccable where available, are permitted during LAN-12. Inspect the actual local
Konsole theme in that phase. Follow PRODUCT_SPEC.md and the owner's Konsole-inspired
monochrome glass aesthetic, and obtain owner approval of the design direction before
implementation. No visual redesign was performed in LAN-9A; advanced controls were
only placed behind the existing Settings flow. Offline queues, new transfer features,
performance rewrites and legacy cryptographic review remain outside this phase.

## LAN-9B persistent offline delivery

An explicit manual text or image send to a trusted offline device creates a
per-recipient receipt with a stable random transfer ID. The same ID is used by the
existing authenticated bulk transport. Linux exposes receipts in Devices →
Outgoing transfers, and through `lyteboard clipboard queue` and
`lyteboard clipboard cancel TRANSFER_ID`. Android uses Settings → Outgoing
transfers and can resume only while the companion is open. Automatic sync and
live-only sends bypass the queue. History remains optional and separate; history
resends are live-only because saved entries lack clipboard privacy provenance.

### Storage and delivery

- The queue uses private per-profile files and a sidecar lock. XChaCha20-Poly1305
  authenticates and encrypts payload and metadata, with a fresh nonce per write
  and the record name bound as associated data. HKDF-SHA256 derives a separate
  key from the existing protected identity, backed by Secret Service on Linux
  and an Android Keystore-protected credential on Android. There is no plaintext
  fallback. Unavailable credentials, corrupt records and uncertain writes fail
  closed. Corrupt records are retained for diagnosis, and queue errors contain no
  payloads or keys.
- Synced atomic replacement protects a record across crashes. The profile admits
  up to 32 records and 20 MiB of queued payload, with one persistent send in
  flight. Existing payload/image limits apply. Records expire 24 hours after
  admission, including after restart. The next queue scan also expires records
  dated later than the current clock. Terminal records drop the payload and
  older terminal receipts can be evicted under count pressure. Cancellation
  applies to waiting items. Startup reconciles saved records against durable
  trust, including if the previous process exited mid-revocation. Explicit
  tombstone recovery never resumes a cancelled transfer.
- A matching authenticated ACK confirms delivery. A matching authenticated
  rejection reports Failed. Dispatch commits Sending before emitting the first
  payload frame. A crash, displacement, interruption or missing ACK from that
  point leaves Uncertain, with no automatic replay. There is a conservative
  uncertainty window even if the first frame never left. Waiting entries can
  resume after reconnect, and current trust and expiration are checked at
  dispatch. No wire change, receiver persistence, receiver upgrade, or
  exactly-once guarantee is required. Update the local daemon, CLI and GUI
  together for the new IPC operations. Windows retains live-only delivery.
- Linux checks the Wayland privacy marker on the offer used for the clipboard
  read. Legacy/X11 clipboard sources without a verified offer remain live-only.
  Android honors available Clipboard/Share sensitivity flags. Sources that omit
  privacy flags cannot be identified as sensitive by Lyteboard. The queue does
  not hide record counts or approximate encrypted sizes from an observer with
  directory access. Deletion provides neither secure erase nor rollback
  protection against restoration of older local backups. An authorized
  process with access to the unlocked identity can derive the queue key.
  Persistence runs on existing execution paths; latency measurement is
  deferred to LAN-11.

### Verification and remaining acceptance

#### Final continuation verification — 2026-12-08

Reviewed the preserved uncommitted LAN-9B implementation and final Android, desktop,
daemon and IPC edits. No peer wire format or receiver upgrade was introduced.
Two corrections were required:

- Shared `Endpoint::forget_revoked` and `Endpoint::forget` now require durable queue
  cleanup before removing a persistent binding. Application wrappers already gated
  revoked-device recovery, but direct core callers could previously bypass cleanup
  and re-pair with old queued records still present. Cleanup failure keeps the
  tombstone, poisons queue access, and cannot restore eligibility after restart.
  A regression exercises both successful cleanup and a blocked atomic replacement,
  then reopens the profile and verifies no dispatch is possible.
- Android offline ACK/rejection handling no longer completes a foreground send
  waiting on the same session. Persistent receipts and confirmed outgoing history
  still update independently. A host Rust regression verifies that an offline ACK
  preserves the waiting foreground status until its own completion.

Verified final production changes with:

- `cargo test --locked -p lyteboard-core -p lyteboard-protocol -p lyteboard-daemon
  -p lyteboard-android`: **111 passed**, zero failures (35 core unit, 25 core LAN/
  pairing integration, 20 daemon unit, 13 daemon IPC integration, 17 protocol,
  one mobile unit). Subsequently added a clock-rollback/read-failure queue regression;
  `cargo test --locked -p lyteboard-core outbox`: **6 passed**, zero failures.
  This covers 112 distinct tests across these runs. Initial sandbox tests were blocked
  by socket EPERM and synthetic ownership; host reruns passed without weakening checks.
- Rebuilt daemon/CLI after the core correction. All four live harnesses passed:
  `offline_delivery_cli.py`, `lan_cli.py`, `automatic_network_cli.py`, and
  `lan8a_stabilization.py`. These reconfirmed the offline queue and LAN-8A/8B/9A
  regressions with disposable profiles, isolated keyrings, real TCP and nested KWin.
- Linux workspace all-target Clippy, Windows GNU workspace all-target Clippy, and
  Android ARM64 all-target Rust Clippy passed with `--locked` and `-D warnings`.
  Linux Clippy was rerun after the additional queue test.
- Desktop `npm run lint`, `npm run format:check`, and `npm run build` passed;
  build includes both TypeScript checks. `cargo fmt --all -- --check` and
  `git diff --check` passed.

Static Kotlin-to-UniFFI review checked `sendManual`'s nullable receipt result and
`onlineOnly` Boolean, `cancelOutgoing`, Snapshot outgoing/error fields, generated
camel-case naming, and Gradle's binding-generation dependency. Clipboard and Share
sensitivity flags follow the content into online-only handling; history resends are
also online-only. **Static inspection is not Kotlin compilation verification.**
The known missing Gradle distribution and Android SDK platforms/build tools remain
blockers; identical blocked Gradle attempts were not repeated. No current APK build,
physical Android acceptance, desktop GUI interaction, native Windows execution or
Windows CI confirmation is claimed. Existing limits on clipboard privacy indicators,
Android foreground operation, local backup rollback and wall-clock trust still apply.
LAN-9B is ready for commit with these explicit platform acceptance limitations;
no commit/push was performed and LAN-9C was not started.

The evidence below describes the interrupted predecessor checkpoint; the dated final
continuation above supersedes its test counts and confirms the final production edits.

Five focused core tests passed for restart, cancellation, expiry, capacity,
tamper/wrong-key rejection, unavailable credentials, revocation reconciliation
and authenticated TCP interruption/lost ACK without replay. Fourteen daemon
network tests and seventeen protocol tests passed, including convergence, late
acknowledgment rejection, stale replay prevention and IPC bounds. Linux workspace
Clippy, Windows GNU cross-target Clippy, Android ARM64 Rust Clippy and desktop
frontend lint, format and production build passed.

The live Linux harness used three disposable profiles, an isolated keyring, real
authenticated TCP and two nested KWin clipboards. With history off, it confirmed a
partial online/offline send, restart and reconnect delivery, one received text
entry, PNG clipboard copy with matching bytes, waiting-item cancellation,
revocation, encrypted file contents and exclusion of marked sensitive and
automatic clipboard changes. The CLI LAN, physical-interface automatic discovery
and live KWin watcher recovery harnesses also passed on the same host. These
checks do not establish desktop GUI acceptance or communication with a physical
Android device.

```sh
cargo build --locked -p lyteboard-daemon -p lyteboard-cli
cargo test --locked -p lyteboard-core outbox
cargo test --locked -p lyteboard-daemon --bin lyteboardd network::
cargo test --locked -p lyteboard-protocol
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/offline_delivery_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/lan_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/automatic_network_cli.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/daemon/tests/lan8a_stabilization.py
apps/android/gradlew -p apps/android :app:compileDebugKotlin :app:assembleDebug
```

The Gradle attempt with `--offline` stopped before Kotlin or APK tasks. The
wrapper distribution was absent and its fetch was blocked by sandbox socket
restrictions. The local Android SDK also lacked the build platforms/tools. Native
Windows execution and CI were not run. On a supported Linux desktop and physical
Android device, pair with explicit verification, disable history in both apps,
then send text and an image in each direction with the recipient stopped. Restart
the sender, verify Queued, reopen the recipient and check Delivered and one inbox
entry per transfer. Exercise cancel and revoke before reconnecting. On Android,
verify excluded sensitive clipboard and Share offers, and confirm the foreground
restriction by leaving the sender stopped until ready to resume.

## LAN-9C.1 incoming notifications — development checkpoint

Receive-path Linux notifications added through native freedesktop `notify-send`, with
bounded action waiters and exact inbox-ID Copy targeting. Android acceptance events
now have a bounded history-independent in-memory inbox and drain API; Kotlin wiring
and verification are in progress. Wire sensitivity provenance is absent; actual
payload previews must remain hidden until that privacy gap is resolved. LAN-9B,
LAN-9C.2 lifecycle and LAN-9C.3 update checking are unchanged.

### LAN-9C.1 verification checkpoint — 2026-12-08

Implemented Linux receive-path notifications with native freedesktop actions via
`notify-send` (runtime dependency: libnotify tools). At most sixteen notification
waiters exist; each expires after 65 seconds, holds only an inbox ID, and resolves
Copy against the bounded in-memory inbox. Missing content gets a generic unavailable
notice. Clipboard writes use existing conversion and echo suppression. No payload
is passed to the notification service, process arguments or persistent storage.
The native service controls display, dismissal and action support.

Android adds POST_NOTIFICATIONS permission/request, a native channel, secret
lock-screen visibility and immutable activity PendingIntents. Copy opens the activity
before accessing the clipboard and uses a sequence plus per-process random token;
a stale notification cannot copy a new process's coincidentally matching sequence.
Native receive events drain separately from Snapshot polling and optional history.
The Rust inbox retains up to sixteen items/20 MiB in memory; revocation/recovery
removes matching entries. Process exit discards all content. Notifications expire in
60 seconds and use sixteen replaceable slots. Notification denial preserves in-app
copy. No background receiving/clipboard workaround was added.

Verified:
- Twenty daemon tests passed, including stable inbox targeting/eviction and sync
  suppression; two host Android Rust tests passed, including once-only event draining,
  multiple receives, bounded retention, correct earlier-item targeting and history off.
- `notifications_cli.py` passed against a disposable freedesktop D-Bus service and
  nested KWin: generation, generic private body, Copy of the first of two receives,
  no idle polling duplicates, history disabled and optional auto-apply. The initial
  test fixture omitted NotificationClosed; after adding that native dismissal event,
  action completion passed. No production assertion was weakened.
- Rebuilt daemon/CLI; `offline_delivery_cli.py` passed again with the notification hook.
- Linux workspace, Windows GNU workspace and Android ARM64 Rust all-target Clippy
  passed with warnings denied. Formatting and diff whitespace checks passed.
- A synthetic `notify-send` request succeeded against the host desktop service.
  Human observation of display/action interaction was not performed.

Android manifest, PendingIntent routing, runtime permission, Kotlin/UniFFI event API
and Copy handling were statically inspected. Kotlin compilation, APK generation and
physical-device notification acceptance remain blocked by the previously recorded
missing Gradle/SDK components. Static inspection is not compilation verification.

**LAN-9C.1 remains incomplete and is not ready for commit:** opt-in content preview
preferences have not been implemented. Current transport omits sender sensitivity
provenance; every received payload must therefore be treated as privacy-unknown and
kept out of previews. A complete preview implementation needs authenticated privacy
provenance with conservative handling of existing senders/queued payloads, plus UI
preferences and privacy tests. Also still needed: live expired-action feedback and
Android device acceptance. No protocol/queue format change, lifecycle revision,
update checking, UI redesign, commit or push was performed in this checkpoint.

### LAN-9C.1 privacy continuation — implementation checkpoint

Inspected the actual peer codec and session handshake: Ready is exactly `[version,6]`,
Begin is exactly six CBOR fields, the decoder rejects trailing data/unknown tags,
and neither Ready nor pairing has a capability negotiation field. Thus extending a
manifest/Ready or sending a new metadata record disconnects existing receivers.
Discovery is unauthenticated and cannot establish support. Sending a probe as clipboard
text would publish probe content and is unacceptable. No compatible provenance channel
was found. Per the owner's explicit fallback authorization, preserve the wire and treat
all current incoming content (including new/old senders, history and LAN-9B deliveries)
as unknown; previews remain hidden even when opted in. A future protocol change needs
an authenticated negotiated extension or separately versioned opt-in session path;
it must default old/missing/malformed provenance to unknown and bind classification
to transfer ID/digest. This requires owner review, not a broad redesign in this task.

Added default-off persisted notification preview settings to Linux daemon preferences
and desktop Settings, and Android companion preferences/Settings. Both explain why
current peers cannot show previews and that sender classification cannot prove absence
of secrets. The shared privacy renderer allows only explicit authenticated non-sensitive
classification, limits text to 160 UTF-8 bytes, and strips controls, bidi controls and
markup delimiters. This is policy infrastructure tested with synthetic classification;
no network path currently supplies the permitted classification. Images have no content
preview. No clipboard bytes are persisted for this preference.

Verification in progress: updated exact IPC preference-frame size to include the new
30-byte field while retaining the 4 KiB assertion. Added old/malformed preference and
wire-extension rejection tests, shared preview-policy tests, and native unavailable
notification action coverage. Kotlin/SDK build blockage is unchanged.

### LAN-9C.1 privacy continuation — final verification

The authorized conservative fallback and saved preferences are implemented. Actual
content previews remain blocked for owner review by the strict unnegotiated wire
format described above; no current peer is preview-eligible. This supersedes the
previous checkpoint's statement that preferences were unimplemented; it does not
claim that end-to-end content previews or Android Kotlin/device acceptance passed.
No sensitivity metadata, peer wire changes, clipboard queue format changes or receiver
upgrade requirement was introduced.

Final checks:
- Full affected Rust suites: **116 tests passed**, zero failures: 37 core unit,
  25 LAN/pairing integration, 21 daemon unit, 13 IPC integration, 18 protocol,
  two Android host Rust. Tests cover preview policy, old/malformed settings,
  default-off persistence, strict older wire behavior and LAN-9B invariants.
- Adding the preference lookup initially exposed a receive-path RefCell borrow panic
  in live tests. Moved notification creation outside the mutable inbox borrow; rebuilt
  daemon/CLI and reran both live harnesses successfully. Final daemon unit suite also
  passed again after this correction (21 tests).
- `notifications_cli.py` passed with preview preference initially off, enabled through
  authenticated local IPC, and still enabled after restart. Actual unknown-provenance
  clipboard text stayed hidden. Exact earlier-item Copy, no duplicate polling events,
  history-off operation, opt-in auto-apply and evicted-item unavailable feedback passed.
  The unavailable action left the clipboard unchanged. This checks native D-Bus and
  nested KWin, not human observation of the desktop notification or phone behavior.
- `offline_delivery_cli.py` passed after the correction, preserving encrypted queue,
  receipt, partial delivery, cancellation/revocation and sensitive/automatic exclusions.
- Linux workspace all-target Clippy and Android ARM64 all-target Clippy passed with
  warnings denied. Windows GNU workspace all-target Clippy passed with
  `RC_x86_64_pc_windows_gnu=/usr/bin/llvm-windres`; default probing failed because
  `x86_64-w64-mingw32-windres` is absent. No production change bypassed the resource
  compiler, and native Windows execution/CI is not claimed.
- Frontend lint, build (both TypeScript checks) and Prettier checks passed. Rust
  formatting and git diff whitespace checks passed. The IPC maximum preference reply
  now measures exactly 3,394 bytes, still below 4,096; the exact-size fixture was updated
  by the new field's 30 bytes without weakening the framing assertion.

Android preferences use existing SharedPreferences and are fed through the new
UniFFI `notificationPreview(sequence, enabled)` lookup; missing/stale sequences return
no preview. PendingIntent token/ID targeting and foreground clipboard restrictions
remain intact. Kotlin bindings/API integration and preference persistence were inspected
statically, not compiled or exercised on Android. The missing Gradle/SDK blocker was
not retried. No payload persistence was added for previews. No commit/push, lifecycle
changes, update checking or visual redesign was performed.

## LAN-9C.2 lifecycle — implementation checkpoint

Notification content previews deferred beyond v0.1.0 by owner instruction. Ordinary
Linux/Android Settings controls removed; serialized preferences and conservative tests
retained, notifications remain content-free and Copy is preserved.

Implementing Linux application ownership with random per-launch daemon tokens and a
conditional same-user IPC shutdown. Automatic close can only stop its matching launch;
CLI/service daemons and replacements are preserved. Startup is reserved on the existing
daemon-action semaphore before close events can race it. Closing uses saved automatic
send intent (paused send retains background; apply-only does not); explicit Quit ignores
that intent for owned shutdown. No tray means keep/show the window rather than strand
background operation. Tray polling rechecks disabled send after background close.
Token mismatch and current sync intent are evaluated by the receiving daemon; automatic
close never sends the existing unconditional Shutdown command. Verification in progress.

### LAN-9C.2 verification checkpoint

Native Tauri/KWin lifecycle harness passed with isolated keyring, profiles and compositor:
GUI-owned startup, real window Close stopping its daemon, reopen, duplicate launch
activation without replacing GUI/daemon, and external-daemon preservation. Real Plasma
tray checks passed enabled/paused close retention, Open, ID-bound Copy while hidden,
and explicit Quit preserving the separately launched daemon. A queued transfer survived
owned GUI close and subsequent restart, then delivered once when its peer reopened.
Closing during an incomplete local bulk upload aborted the connection and stopped
cleanly. Core interrupted authenticated TCP/lost-ACK queue tests retain uncertainty/no
replay coverage; this does not claim a physical peer interruption during daemon dispatch.

The native test initially lacked access to the non-dumpable compositor's environment;
the disposable compositor wrapper now publishes only its test-bus address. The first
tray Copy probe preceded the existing 15-second poll; using native AboutToShow triggers
the existing immediate refresh and the action passes. No runtime polling interval or
production security boundary was weakened. WebDriver executables are absent locally;
legacy walkthrough expectations were updated for mandatory startup/removed close option,
but those WebDriver walkthroughs were not rerun. The new native test requires neither.

### LAN-9C.2 final state and verification — 2026-12-08

Linux mandatory start/connect and ownership-aware close/Quit are implemented. The
existing launch lock, GUI single-instance activation, IPC authentication, preference
store, action semaphore, shutdown path and tray are reused. A 256-bit random launch
tag is provided only for GUI launches; CLI launch removes inherited tags. Conditional
shutdown compares the tag in the daemon, so a replacement cannot be stopped using an
old GUI's tag. This identifies ownership, not a new security boundary: same-user IPC
permission still applies. No PID/name matching, broad process killing or ownership
adoption of existing services is used. Explicit Stop daemon remains deliberate and
unconditional; ordinary Quit/close never uses it. Older external daemons need only
existing preference queries and are never sent the new conditional shutdown request.
Update local GUI/core/daemon together for GUI-owned startup and conditional shutdown.

Saved automatic **sending** intent decides background retention, including when paused
or a watcher has failed. Auto-apply alone and a pending queue do not. Absent/unreadable
preferences during conditional owned shutdown retain the GUI with recovery feedback;
explicit owned Quit can still stop it. Close without a tray leaves/shows the window.
Disabling sending while hidden after Close is handled by existing tray refresh (up to
15 seconds or immediate menu refresh), with a second daemon-side check before stopping.
Minimize-to-tray is an explicit window operation and does not apply the Close rule.
Startup reserves the semaphore before scheduling, so close waits for launch completion.
Shutdown errors keep the window visible and report retry guidance. Ownership is held
only for this GUI session: a GUI crash can leave a daemon that subsequent sessions
conservatively preserve until explicit Stop. Runtime receipt/payload handling is intact.

Verification against this work:
- **118 Rust tests passed** across core, protocol, daemon, Android host Rust and desktop;
  this includes managed login-entry opt-in/update tests, interruption/uncertainty/no
  replay tests, IPC framing and the new ownership/replacement/paused-sync regression.
  The ownership test was rerun with an added apply-only assertion and passed.
- `lifecycle_native.py` passed using actual Tauri windows, nested KWin and the host
  Plasma tray. Verified owned start/close/reopen, duplicate activation, external PID
  preservation, enabled and paused background close, tray Open/Copy/Quit, and disabling
  sending after hidden close. Pending queue data survived owned shutdown/reopen and
  delivered once on reconnect. Closing during an incomplete local bulk upload stopped
  cleanly and disconnected the stream. Core TCP interruption/lost ACK tests, rather
  than that partial-upload scenario, establish uncertain dispatch/no replay behavior.
- All live `offline_delivery_cli.py`, `notifications_cli.py`, `lan8a_stabilization.py`
  and `automatic_network_cli.py` regressions passed with disposable synthetic data.
  Notification privacy, ID-targeted Copy, history-off operation and automatic-application
  tests remain intact. No current user clipboard or existing daemon was stopped.
- Linux workspace all-target Clippy, Windows GNU workspace all-target Clippy (with
  `RC_x86_64_pc_windows_gnu=/usr/bin/llvm-windres`) and Android ARM64 Rust all-target
  Clippy passed with warnings denied. Frontend typecheck, lint, production build and
  formatting passed; Rust formatting and git diff whitespace checks passed.

Limitations: no real login/logout cycle, native Windows execution/CI or physical Android
acceptance was performed. WebDriver executables are absent, so adjusted historical
WebDriver walkthroughs were not rerun; the native lifecycle harness supplies the new
live evidence. A physical peer interrupted specifically during daemon queue dispatch
remains acceptance work; existing durable Sending recovery is covered by core tests.
Android Kotlin/APK compilation remains blocked by the recorded missing Gradle/SDK;
Android restrictions/Share behavior are unchanged apart from hiding the preview toggle,
which was statically inspected. Previously saved preview booleans remain compatible.
Notifications are content-free for v0.1.0; actual previews are deferred beyond it.
No update checker, general file transfer, redesign, commit or push was performed.

## LAN-9C.3 maintenance implementation checkpoint

Added shared default-off update consent/cooldown persistence and typed local diagnostic
store (256 events/64 KiB, seven-day cleanup on writes, private atomic files/lock). Added
strict stable release parsing with SemVer comparison and fixed official release URLs.
Linux Settings and asynchronous curl adapter are wired; Android Settings, native HTTPS
adapter and UniFFI storage/parser bridge are wired. Automatic checks claim the persisted
24-hour slot before networking, even on failure; manual checks are explicit requests.
No startup/sharing path awaits HTTP. Verification and adapter hardening are in progress;
Android Kotlin remains statically inspected only. LAN-9B/9C.2 work is preserved.


### LAN-9C.3 final implementation and verification — 2026-12-08

Implemented default-off update/diagnostic consent in Linux and Android Settings. Linux
uses installed curl (no updater framework, config disabled, fixed HTTPS endpoint,
redirects disabled, 64-KiB response limit, 5-second connect/10-second HTTP/12-second
outer deadline). Android uses HttpsURLConnection, 5-second connect/read timeouts,
a 10-second read/response deadline with remaining-time checks, no redirects and a
64-KiB read ceiling. Android API-26 compatibility review replaced readNBytes with an
explicit bounded loop. Platform DNS resolution remains controlled by the OS. Nothing
downloads/installs updates. GitHub receives IP/generic User-Agent; no app data is sent.
Manual checks explicitly permit an HTTP attempt even with automatic consent off.
Automatic attempts persist their 24-hour slot before HTTP, including errors/rate limits;
clock rollback conservatively suppresses automatic admission. Linux concurrency is one
HTTP check; Android serializes checks in the view model. Timers run hourly while the
GUI exists/Android is foreground, with Android also checking admission on foreground
entry. Startup and clipboard operations do not await HTTP. Newer stable availability
uses Linux native/in-app feedback and Android in-app feedback plus release-page actions.

The shared parser uses existing-lockfile SemVer support (the only added direct core
dependency), requires release fields, rejects malformed versions, excludes draft and
prerelease flags/tags, compares precedence without build metadata, and constructs only
official release URLs. Tests use mocked JSON/process outcomes, not a published release.

Detailed diagnostics are timestamped typed categories, never arbitrary strings. Linux
records GUI/daemon opening, periodic maintenance, update outcomes, incoming acceptance
and shutdown. Android records opening/maintenance, update outcomes and incoming acceptance.
Private settings/logs live in `$XDG_CONFIG_HOME/lyteboard/support` (HOME fallback) or
Android noBackupFilesDir/support. Store locking is nonblocking; diagnostics are best
effort and cannot stop sharing on storage/busy errors. Count eviction caps 256 events;
serialized files are limited to 64 KiB and expire entries older than seven days on
access/writes, including after disabling. Atomic writes can temporarily use one extra
bounded file. Disabling does not immediately erase retained entries. Clear is explicit;
Linux opens the folder and Android can view the bounded log in Settings. No uploader
exists. Damaged logs can be cleared without making support settings inaccessible.

Inspected existing logging: daemon startup emits PID; IPC worker/daemon startup errors
emit concise operational errors; Unix socket cleanup emits its path/OS error. No current
statement prints clipboard bytes, frames, keys, invitations or comparison codes. These
legacy stderr messages are not ingested into detailed diagnostics. Event enum serialization
prevents accidental UI errors, HTTP bodies or clipboard data entering the new store.

Verification:
- Full affected Rust run passed **122 tests**, including lifecycle/ownership and managed
  login-entry regressions. Subsequent support-focused reruns passed after retention
  hardening (four core tests selected by `support`, two desktop adapter tests).
- Deterministic tests cover SemVer/build precedence, stable selection, malformed/oversized
  responses, rate limits, missing releases, offline adapter errors, actual subprocess
  timeout handling, disabled admission, manual admission, restart consent/cooldown,
  clock rollback, log count/age eviction, private permissions and Clear.
- Native `lifecycle_native.py` passed against Tauri/KWin/Plasma, including GUI-owned close/
  reopen, external preservation, paused/background tray Copy/Quit, queue persistence/
  once-only resume and incomplete-upload shutdown. A mock curl executable recorded
  no invocations with automatic checking disabled. No live release/API request was
  needed or made by verification. This preserves the LAN-9B/9C.2 checkpoint evidence.
- Linux workspace, Windows GNU workspace (LLVM windres override) and Android ARM64
  all-target Clippy passed with warnings denied. Frontend typecheck/lint/build/Prettier,
  Rust formatting and diff whitespace checks passed. Windows support commands are
  inert and controls remain hidden; no Windows update/log functionality was enabled.

Remaining limits: Android Kotlin/APK compilation is still blocked by the existing
Gradle/SDK gaps. Kotlin HTTPS, consent/timer, log-view/clear and UniFFI names/unsigned
arguments were inspected statically only; Android device and UI/network-error acceptance
are not established by Rust compilation. Live GitHub availability and native update
notification interaction were not acceptance-tested; fixtures cover their deterministic
logic. The real login/logout and physical dispatch interruption gaps from LAN-9C.2
remain. No installer, protocol revision, general file transfer, redesign, commit or push.

Final small hardening: the saved last-check timestamp is nullable rather than using
zero as a sentinel, so an epoch-zero clock cannot trigger repeated automatic checks.
The cooldown/persistence regression now covers that case and passed. Support-focused
core tests and all three Clippy targets were rerun successfully afterward; frontend
checks and diff/format checks also passed. Maintenance Settings remain accessible on
Linux even if the sharing daemon is offline. No HTTP verification request was made.

## Android build recovery — environment checkpoint

Feature freeze respected. System Java is 27, no JAVA_HOME/ANDROID_HOME overrides,
/opt/android-sdk contains only platform-tools. Host ADB works but lists no devices.
A complete historical toolchain was located inside apps/android/build/tooling:
zulu21.54.201-ca-jdk21.0.13.1-linux_x64, SDK platform 36, build-tools 36.0.0,
NDK 28.2.13676358, Gradle caches, and android-home/debug.keystore. Reuse these;
no system JDK/SDK installation or dependency upgrade is necessary. Download probes
outside the sandbox succeeded; Gradle 8.14.8 and command-line-tools ZIP checksums match
repository pins. Extra downloaded JDK/tools remain uninstalled under /tmp. Signing
certificate comparison and the current Kotlin/build verification are in progress.
No device was installed/uninstalled and no signing key was generated or replaced.

### Android recovery compilation checkpoint

Reused the complete workspace-local historical toolchain and pinned Gradle 8.14.8 cache.
Host execution is required because sandbox Gradle cannot create its network lock helper.
Original debug key at apps/android/build/tooling/android-home/debug.keystore matches the
historical APK certificate (SHA-256 3b60e98b120d8a2934fe1352b3c9305296593f98e0db80f10805d5a4e5cfc42e).
Used the existing lyteboardDebugKeystore override; no key was generated or replaced.
Kotlin compilation found a JVM signature clash between the delegated notificationPreviews
setter and setNotificationPreviews. Renamed that internal method updateNotificationPreviews;
no behavior/settings format change. Current ARM64 release library and UniFFI bindings
regenerated; compileDebugKotlin, lintDebug, assembleDebug and assembleDebugAndroidTest
succeeded (78 tasks, 46 seconds). Lint: zero errors/eight warnings. Unit-test task is
NO-SOURCE, not a passing unit test suite. New APK certificate still matches the recovered
key; 16-KiB zipalign check passed. Disposable API-36 emulator boot/runtime verification
is in progress; physical device enumeration remains empty except that emulator.

### Android runtime recovery checkpoint

The cached API-36 x86_64 Google APIs image booted as a new disposable AVD on port 5584
with ARM64 native-bridge support. Physical devices remain absent. The existing emulator
LAN harness passed two-peer pairing, Unicode text, PNG/JPEG/WebP in both directions,
foreground clipboard, Share intent, history retention, connection/address recovery,
identity/trust persistence and revocation. Corrected two stale test assumptions: force
loopback explicitly before the emulator's 10.0.2.2 QR-hint substitution (LAN-9A now picks
a physical interface), and grant notification permission only on this disposable test
app before UI assertions. No production assertions/security rules were weakened.

A separate activity launch revealed real maintenance storage failure: generic desktop
ancestor validation cannot traverse Android /data parents. Added Android support-child
opening using the same Context.getNoBackupFilesDir trust boundary as existing peer storage:
fixed support child, mkdirat 0700, no-follow open and exact private-owner/mode validation.
No Linux storage checks were loosened. Added on-device instrumentation for maintenance
consent persistence, disabled-update admission and diagnostics write/view/clear, plus
Android persistent outbox/cancel/restart/delivery regression operations. Rebuild and
expanded emulator verification are in progress. The recovered keystore was copied
byte-for-byte to the previously absent ~/.android/debug.keystore with exclusive create
and mode 0600; building with a different ANDROID_USER_HOME and no override succeeded.

### Android recovery final evidence — 2026-12-08

Functional feature freeze remains in effect. Only demonstrated defects were corrected:
(1) the Kotlin delegated setter/method JVM signature clash; (2) Android maintenance
private-directory opening. The latter uses the same trusted Android Context no-backup
boundary as peer storage, with a fixed support child, no-follow opening and exact app
ownership/0700 directory checks. On the emulator, choices, diagnostics and lock files
were confirmed 0600. Linux ancestor-validation rules remain unchanged.

The final expanded emulator harness passed: NSD local advertisement resolution,
explicit two-peer verification/approval, bidirectional Unicode text and PNG/JPEG/WebP,
foreground copy/send, Android Share intent, opt-in history/retention, address-change
reconnection, identity/trust restart persistence and revocation. Added instrumentation
confirmed maintenance settings reopen/persistence, disabled automatic-update admission,
local diagnostic write/view/clear, and Android offline queue persistence across process
restart, cancellation, online-only rejection and exactly one accepted receipt on reconnect.
Pairing uses an emulator-specific loopback-to-10.0.2.2 invitation address hint; it does not
prove physical Wi-Fi topology, a real camera QR scan or physical-device discovery.
Emulator test state was reset only in the newly created disposable emulator-5584;
no owner/physical app data was modified. Tests contain no production functionality.

Final build: compileDebugKotlin, lintDebug, assembleDebug and assembleDebugAndroidTest
passed, including current ARM64 release Rust library and newly generated UniFFI bindings.
testDebugUnitTest was also invoked: NO-SOURCE, not an executed unit suite. Lint reports
**0 errors, 8 warnings**: arm64-only ChromeOS ABI advisory and seven KTX style suggestions.
No dependency versions, lint severities or assertions were weakened to obtain success.
Core support tests passed outside the sandbox's synthetic ownership view, Android ARM64
Clippy passed with warnings denied, and Rust formatting/git diff whitespace checks passed.
SDK XML-version warning is advisory with the recovered command-line tools; no toolchain
upgrade was needed. AGP 8.13 requires JDK 17 minimum; the documented cached JDK 21 works
with pinned Gradle 8.14.8, while system JDK 27 was not used. References:
[AGP compatibility](https://developer.android.com/build/releases/agp-8-13-0-release-notes),
[Gradle compatibility](https://docs.gradle.org/current/userguide/compatibility.html).

Reproducible commands from the repository root (host execution needed for Gradle locks):

```bash
android_tooling="$PWD/apps/android/build/tooling"
export JAVA_HOME="$android_tooling/zulu21.54.201-ca-jdk21.0.13.1-linux_x64"
export ANDROID_HOME="$android_tooling/sdk"
export GRADLE_USER_HOME="$android_tooling/gradle"
export PATH="$JAVA_HOME/bin:$ANDROID_HOME/platform-tools:$PATH"
apps/android/gradlew -p apps/android --offline --no-daemon \
  :app:compileDebugKotlin :app:testDebugUnitTest :app:lintDebug \
  :app:assembleDebug :app:assembleDebugAndroidTest
"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --print-certs \
  apps/android/app/build/outputs/apk/debug/app-debug.apk
"$ANDROID_HOME/build-tools/36.0.0/zipalign" -c -P 16 4 \
  apps/android/app/build/outputs/apk/debug/app-debug.apk
# Only against a disposable, empty emulator profile; never the owner's phone profile:
PYTHONDONTWRITEBYTECODE=1 python3 apps/android/tests/lan_emulator.py emulator-5584
```

Tooling requirements are unchanged: SDK 36/build-tools 36.0.0/NDK 28.2.13676358,
AGP 8.13.2/Kotlin 2.3.10/Gradle 8.14.8, Rust 1.99.1 with aarch64-linux-android,
UniFFI 0.32.2. Cached versions were reused; no SDK installation, dependency modernization
or system-JDK change occurred. The cached Gradle distribution was already complete.
Successful download probes under /tmp verified the pinned Gradle and command-line-tool
archive hashes; these extra archives/JDK were not installed or substituted for the cache.

Signing recovery: original key found at
apps/android/build/tooling/android-home/debug.keystore; certificate matches the historical
APK. Copied its exact bytes with exclusive creation to the absent
/home/ariel/.android/debug.keystore, mode 0600. No existing key was overwritten and no
new signing identity generated. Default signing (no override) succeeded even with a
different ANDROID_USER_HOME. Existing lyteboardDebugKeystore override is unchanged.
Current APK signature SHA-256:
`3b60e98b120d8a2934fe1352b3c9305296593f98e0db80f10805d5a4e5cfc42e`.
APK: apps/android/app/build/outputs/apk/debug/app-debug.apk
SHA-256: `3e6ab22b113838df32466a4c6c40375363f0e18c9bff6699ddc71764db884933`.
The instrumentation APK is separate under outputs/apk/androidTest/debug. Native ARM64
libraries and 16-KiB ZIP alignment were verified. This is a debug build, not LAN-13
release signing/distribution. Back up the recovered key privately outside build folders.

#### Physical Samsung acceptance — owner interaction still required

No authorized physical device was connected. ADB enumerated only the disposable emulator;
no APK was installed on, uninstalled from, or used to clear a physical application.
The currently installed Samsung certificate therefore has NOT been compared.

1. Connect/unlock the Samsung and approve its USB debugging prompt; confirm its specific
   serial in `adb devices -l`. Obtain the installed base APK using `adb -s SERIAL shell
   pm path app.lyteboard.android`, pull only that APK and compare its signing certificate.
   Use `adb -s SERIAL install -r app-debug.apk` only after the certificates match; never
   uninstall or clear data to work around a mismatch.
2. Launch the upgrade and inspect retained trusted devices/settings. Use a disposable
   Linux peer profile for new pairing/revocation tests. Verify automatic same-LAN setup,
   camera QR scanning and both displayed verification codes with explicit approvals.
3. Share synthetic Unicode text and PNG/JPEG/WebP both ways; compare saved image bytes.
   Exercise foreground clipboard and another app's Android Share sheet.
4. With history disabled, queue manual text/image while the recipient is stopped;
   restart the sender, reopen the recipient and verify one delivery. Test Cancel and
   online-only/sensitive exclusion with synthetic marked content. Do not promise Android
   background receipt or replay uncertain deliveries.
5. Accept/deny notification permission deliberately; verify content-free notifications
   and Copy targeting the first of two incoming items. Test stale actions after process
   exit and understand the unavailable-item message. These native actions remain physical
   acceptance work beyond emulator foreground Copy checks.
6. Revoke/forget/re-pair only the disposable test peer; preserve existing pairings. Inspect
   optional history without clearing the owner's retained entries. Verify update-check
   consent and diagnostic preference retention, view/clear diagnostic logs, and that
   disabled checks leave sharing usable offline. A manual internet check is optional.

Real Samsung lifecycle/camera/notification-action/Keystore behavior and live update
network/UI acceptance remain pending. Emulator results are not physical acceptance.
No new functionality, protocol change, redesign, commit or push was performed.
