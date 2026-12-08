# Lyteboard product specification

## Authority and status

This document is the authoritative specification of the approved product direction
and v0.1.0 requirements. It describes the intended product, not a claim that every
requirement is implemented or accepted. [DEV_STATE.md](DEV_STATE.md) records actual
implementation, verification evidence, limitations and historical checkpoints.
Where historical behavior differs from this specification, the difference is work
to be delivered through the roadmap, not permission to describe it as complete.

The baseline below reflects the recorded LAN-8A/LAN-8B work and LAN-9A networking. Test results apply to
the versions and environments recorded in DEV_STATE; compilation, CI, simulated
checks, live compositor tests and physical-device acceptance are distinct evidence.

## Product and release scope

Lyteboard is a lightweight personal-use clipboard-sharing utility for ordinary,
non-technical users. Its defining characteristic is simplicity: connect a phone and
computer over their LAN using QR pairing, compare and approve the verification code,
then share content. Normal use should not require a terminal, manual IP entry or
knowledge of daemons, ports or cryptographic identities.

The official initial support target is Arch Linux/CachyOS with KDE Plasma, primarily
Wayland, and Android as the phone companion. This is the release target, not a claim
of complete acceptance across all versions or devices. Exact tested versions and
Android lifecycle restrictions must be documented for the release.

v0.1.0 is a personal-use-first public release through **GitHub Releases only**, with
occasional maintenance. Deliver one downloadable Linux installation package and a
signed Android APK. The Linux package format and installation details belong to
LAN-13; no additional package formats or distribution channels are promised here.
The existing repository [MIT License](../LICENSE) remains unchanged. Personal-use-first
is a product priority, not a restriction on rights granted by that license.

Preserve the existing Windows implementation and compilation/CI compatibility.
Windows native acceptance and distribution are deferred to a future release because
Smart App Control and signing requirements remain unresolved. Windows is not an
official v0.1.0 release platform.

## Core experience and privacy defaults

- Pair a phone and computer with a QR invitation, matching verification codes and
  explicit approval. Preserve an invitation-text fallback for troubleshooting.
- Manual clipboard sharing is the default. Share Unicode text and supported images;
  general file transfers are deferred until after v0.1.0.
- Offer automatic synchronization only by explicit opt-in and selected recipients.
  Automatic synchronization never creates offline queued transfers and must not
  transmit an old clipboard selection merely because a connection or watcher recovers.
- Notify the user of incoming transfers and provide an explicit manual copy action.
  Notifications are **content-free in v0.1.0**. Content previews are deferred until after v0.1.0.
- Automatic application of incoming content is a separate option, **disabled by
  default**. Receipt and automatic application must not create echo loops.
- Persistent history is optional and **disabled by default**. Explain storage and
  retention plainly; turning history off must not silently imply existing data was erased.
- Login startup is independent and **opt-in**. Explain when Lyteboard remains active
  without making background operation a prerequisite for manual sharing.
- Support Android Share integration and receiving within supported Android lifecycle
  restrictions. Do not promise unrestricted background clipboard access or receiving.

Existing supported payload limits remain the engineering baseline: up to 1 MiB of
UTF-8 text, 10 MiB of static PNG/JPEG/WebP, 8,192 pixels per axis, 16 million pixels
and 64 MiB decoded image output. Preserve original image bytes for transfer, history
and resending; compatible local clipboard representations may be converted separately.
Changes to limits require measured justification and explicit documentation.

## Offline delivery and desktop lifecycle

**Implemented in LAN-9B:** explicit manual transfers to offline trusted devices queue
for up to 24 hours and survive restarts. The queue must have:

- Encrypted persistent storage, protected keys and no plaintext fallback.
- Bounded capacity, expiration and user cancellation, with clear status when a
  transfer cannot be queued. The current queue holds up to 32 per-recipient records
  and 20 MiB of payload, with one persistent delivery in flight per profile.
- Expiration measured from the original queue admission; restarts must not renew it.
- Revocation that invalidates associated queued transfers. Forgetting a revocation
  must not revive those transfers or restore trust. The shared endpoint API requires
  durable queue cancellation before forgetting; a queue storage error retains the block.
- Delivery states that distinguish pending, confirmed delivery, failure, expiration,
  cancellation and uncertainty. Only an authenticated acceptance acknowledgment
  permits a confirmed-delivery claim.

Unexpired eligible pending transfers resume when Lyteboard next runs, subject to
current trust and supported Android lifecycle restrictions. Resume is not a promise
of internet delivery, waking a stopped application or bypassing Android restrictions.
A lost acknowledgment may mean the receiver already accepted content. An attempt
committed to dispatch becomes uncertain if authentication yields no matching receipt.
Lyteboard does not retry these attempts automatically or guarantee exactly-once
delivery. Automatic clipboard synchronization stays outside the persistent queue.
See [DEV_STATE.md](DEV_STATE.md#lan-9b-persistent-offline-delivery) for platform
limitations and remaining acceptance checks.

**Implemented on Linux in LAN-9C.2:** opening the desktop starts or connects to the
daemon. Closing stops only the daemon launched by that GUI session when saved
automatic sending is disabled. Pending offline work and automatic-application-only
settings do not retain it. Saved sending enabled, including while paused or while
monitoring is unavailable, retains the window in the tray. Without a usable tray the
window stays visible with an explanation. Disabling sending after a background close
exits the GUI and stops its own daemon on the existing tray refresh (up to 15 seconds,
or immediately on a menu refresh). Explicit Quit stops its own daemon regardless of
saved sending; CLI/service daemons and replacements are preserved. The deliberately
named Stop daemon action remains available to stop a separately managed daemon.

Ownership is a random launch token checked by the daemon over authenticated local
IPC, rather than a PID or executable-name guess. Startup and close share a serialized
action gate. Ownership is conservative and session-local: a daemon left after a GUI
crash is preserved on reattachment until explicit Stop. Native tests cover close/reopen,
queue resume, external preservation and real Plasma tray Copy; real login/logout and
physical-peer dispatch interruption acceptance remain distinct limitations in DEV_STATE.
Unexpired queued work resumes next run; interrupted dispatch keeps uncertainty/no
replay semantics. Login startup stays opt-in. Windows retains its previous lifecycle.

The encrypted outgoing queue is distinct from optional history. Existing history is
unencrypted at rest; the queue's encryption must not be presented as encrypting
that history. Any history-policy changes require their own security/privacy review.

## Notification preview compatibility

**Content previews are deferred until after v0.1.0.** Linux and Android notifications
remain content-free, with their working Copy actions. The ineffective preview controls
are hidden from ordinary Settings. Previously serialized preferences remain readable
for compatibility but cannot enable content exposure. The conservative privacy policy
and its tests are retained. No protocol revision is introduced for previews.

The current strict peer protocol has no capability negotiation or optional authenticated
sensitivity metadata channel. Extending Ready/Begin or adding unknown records would
disconnect existing receivers. All current transfers therefore remain preview-ineligible,
including older peers, offline and history deliveries. Missing or malformed provenance
must fail closed in any future extension, and sender classification is not proof that
content contains no secrets. Preview policy tests use synthetic classification; they do
not establish supported content previews between devices.

## Networking, updates and diagnostics

**LAN-9A:** configure the LAN listener and discovery automatically, avoiding routine
manual interface or port selection. Discovery remains an untrusted address hint;
authentication and current trust determine whether a connection is permitted.
Automatic configuration must avoid indiscriminate interface exposure. Define safe
interface selection and address-change handling, and explain restricted networks,
firewalls and discovery failures through guided troubleshooting. Keep advanced
listener/address controls available but hidden in Settings. Never weaken a firewall
automatically.

**LAN-9C.3 implemented in source:** optional stable GitHub Releases checking is off
by default. Linux and Android Settings provide consent, manual Check for updates and
an official GitHub Releases link. Automatic attempts are admitted at most once per
24 hours, persisted before HTTP even when the attempt fails; a manual request is an
explicit exception and works without automatic opt-in. Checks run asynchronously while
the application is running (Android in the foreground), with no daemon dependency.
Clipboard sharing works without internet. Nothing downloads or installs executable
updates. Requests use the fixed official `arielyte/lyteboard` releases/latest endpoint,
a generic User-Agent and no identifiers, clipboard/trust data or diagnostics. GitHub
necessarily sees the source IP and ordinary HTTPS request metadata.

Stable tags are compared using SemVer precedence, excluding drafts/prereleases and
ignoring build metadata. Responses are limited to 64 KiB, HTTPS redirects are disabled,
and connection/read/total deadlines bound adapter work. Linux uses curl (runtime
dependency) with personal curl configuration disabled and a 12-second outer timeout;
Android uses native HTTPS timeouts and a read deadline. Failures, missing releases,
rate limits and malformed data report concise guidance without affecting sharing.
Linux offers native/in-app availability feedback; Android currently uses in-app feedback.
Android Kotlin/UniFFI compilation and debug APK/lint verification passed in the build recovery checkpoint; physical-device update/UI acceptance remains outstanding.

Optional detailed local diagnostics are also off by default. The implemented diagnostic
store accepts fixed timestamped event categories only: application/daemon startup,
maintenance/update outcomes, accepted incoming content and shutdown. No payloads,
previews, raw frames, invitations, pairing codes, keys, device identities or free-form
error/response strings enter this store. Existing concise stderr reporting remains
separate. Settings exposes opt-in, Open logs on Linux, View logs on Android and Clear.
Logs use private directories/files (0700/0600), atomic bounded replacement, at most
256 events/64 KiB, and seven-day age cleanup on subsequent access/writes. Disabled
logging creates no new events and existing logs remain subject to retention; applications
that are stopped cannot perform cleanup until next access. An atomic replacement may
transiently require an additional bounded temporary file. Clearing is not secure erase.
There is no reporting, upload, analytics or telemetry mechanism. Verification evidence
and remaining acceptance limits are in the latest DEV_STATE checkpoint.

## Security and engineering invariants

Preserve authenticated encrypted LAN communication, explicit pairing approval,
platform-protected credentials, durable trust and persistent revocation. Deliberate
revoked-device recovery removes the block only; it does not restore trust and requires
fresh pairing. Do not expire revocations automatically or bypass private-storage checks.

No cloud infrastructure, accounts, telemetry, invasive Android permissions or automatic
firewall weakening. Explain the limits of sensitive-clipboard indicators; do not claim
universal password detection. Keep current manual-sharing and opt-in privacy defaults.
Protect the local IPC trust boundary and bounded control/bulk framing. Queue storage,
notifications, logs and updates must preserve these boundaries rather than expose
sensitive content through a secondary path.

Balance responsiveness with resource consumption. Prefer measurements and targeted
fixes over speculative optimization or architectural rewrites. Runtime/persistence
latency measurement belongs to LAN-11; legacy protocol and cryptographic identity
compatibility review belongs to LAN-10B. Existing hardening does not replace those audits.

## Approved visual direction

The target is a minimalist, clean, restrained utility with a compact desktop window.
Use black, white and grey with a subtle accent, inspired by smoky black glass-like
Konsole surfaces. Transparency and compositor blur are optional, with a legible opaque
fallback. Recent incoming and outgoing transfers dominate the home screen; advanced
functionality belongs in Settings. Use subtle transitions and a shared Linux/Android
visual identity with platform-native layouts.

These are design requirements, not a description of the current interface. **The final
visual design requires explicit owner approval during LAN-12.** Do not treat this
specification as approval of a particular mockup or redesign existing screens early.
During LAN-12, relevant installed UI/UX design skills, including frontend-design,
ui-ux-pro-max and impeccable where available, are permitted. Inspect the actual local
Konsole theme then and follow the owner's Konsole-inspired monochrome glass direction.
Obtain owner approval of the design direction before implementing that redesign.

## Implementation baseline and acceptance gaps

| Area | Recorded implementation/evidence | Remaining target or acceptance |
| --- | --- | --- |
| Pairing and trust | Encrypted LAN pairing, explicit code approvals, persistent revocation and LAN-8A confirmed tombstone recovery | Latest recovery dialogs and physical Android recovery acceptance remain pending |
| Sharing | Linux manual text/image sharing, opt-in automatic sending/application; Android foreground sharing and Share integration | Current Kotlin/UniFFI/debug APK verification and emulator LAN/Share checks passed; physical-device acceptance remains pending |
| Notifications | Content-free native Linux notifications/ID-bound Copy; Android native wiring and bounded volatile inbox | Previews deferred beyond v0.1.0; Android compiles/packages, but physical notification/Copy acceptance remains pending |
| History | Opt-in persisted history, restore/resend, retention; unencrypted at rest | Explain its privacy limits. The encrypted outgoing queue is independent of history |
| Offline delivery | LAN-9B encrypted 24-hour manual queue with cancellation, revocation handling and explicit uncertain receipts; live one-host Linux evidence | Android emulator queue persistence/cancellation/reconnect passed; desktop GUI and physical Android acceptance pending |
| Desktop lifecycle | LAN-9C.2 Linux ownership-aware startup/close/Quit, synchronization-dependent background operation, tray Copy and opt-in login controls; native KWin/Plasma evidence | Real login/logout and physical-peer dispatch interruption acceptance remain open; Windows behavior retained |
| Networking | LAN-9A Linux automatic physical/private LAN selection, scoped listener/discovery and advanced overrides; one-host live pairing/reconnect evidence | Ambiguous/unsupported topology needs explicit selection; physical phone/DHCP acceptance remains pending |
| Reliability/bounds | LAN-8A live isolated KWin recovery/fresh-delivery checks; LAN-8B diagnostic bounds and receipt regressions | Remaining compositor/UI/device checks; LAN-11 measured reliability/performance acceptance |
| Updates and detailed logs | LAN-9C.3 default-off update checks and bounded typed local diagnostics; deterministic Rust and Linux lifecycle evidence | Kotlin/APK and emulator maintenance-store checks passed; physical Android and live internet/UI acceptance remain distinct |
| Distribution | Local source-based Linux installer and current same-key debug Android APK exist | LAN-13 one Linux download and signed release APK on GitHub Releases; not yet delivered |
| Windows | Foundation, clipboard and desktop code retained; cross-compilation evidence exists | Native acceptance/distribution deferred; CI #20 fixture correction still needs native CI confirmation |

Android build recovery reused the complete historical workspace-local toolchain/cache
and restored the original signing key without replacement. Current Kotlin compilation,
UniFFI generation, debug APKs, lint (zero errors/eight warnings), and emulator LAN/queue/
maintenance checks passed. Physical Samsung acceptance and its installed certificate
comparison remain pending because no physical device was connected. The Windows
ACL-owner hypothesis and native CI confirmation remain unresolved. Compilation and
emulator results do not establish physical-device acceptance or release signing.

## Roadmap and release gates

| Stage | Scope and status |
| --- | --- |
| LAN-8A | Existing reliability implementation and remaining acceptance checks; retain recorded live KWin evidence |
| LAN-8B | IPC bounds and delivery receipt hardening; implemented with focused regression evidence, not blanket release acceptance |
| LAN-9A | Implemented: automatic Linux networking with focused and one-host live evidence; remaining physical acceptance in DEV_STATE |
| LAN-9B | Implemented: encrypted persistent offline delivery, with live Linux evidence and remaining acceptance in DEV_STATE |
| LAN-9C | Content-free notifications, Linux lifecycle, optional updates and local diagnostics implemented in source with recorded platform/acceptance limits |
| LAN-10A | Planned: functional and code-quality audit against this specification |
| LAN-10B | Planned: security and privacy audit, including legacy protocol/identity compatibility |
| LAN-11 | Planned: measured performance and reliability, including runtime/persistence latency |
| LAN-12 | Planned: UI redesign with explicit owner approval of the final visual design |
| LAN-13 | Planned: Linux/Android distribution and documentation |
| LAN-14 | Planned: final release acceptance of built artifacts on the supported platforms |
| v0.1.0 | Personal-use-first public release through GitHub Releases after the preceding requirements and release gates are met |

Provide minimal user documentation: install/uninstall, pair, send/copy, optional
background behavior, privacy defaults and common troubleshooting. Provide detailed
maintainer documentation covering architecture, protocol/security boundaries, builds,
signing, tests, release procedures, known limitations and recovery. Documentation must
match the released artifacts and distinguish supported behavior from planned work.

Deferred beyond v0.1.0: Windows distribution/native acceptance, general file transfers,
broader platform support and additional distribution channels. These are not implied
commitments to a later release date.
