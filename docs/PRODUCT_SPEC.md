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
  Notification content previews are configurable and **hidden by default**.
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

**Planned for LAN-9C:** closing the desktop window stops the daemon unless automatic
synchronization is enabled. A pending manual queue alone is not a reason to keep the
daemon running; unexpired pending work resumes on the next run. Explicit stop must
remain available. LAN-9C must specify and verify the interactions with paused sync,
automatic-application-only settings, tray hiding and in-progress transfers, while
preserving the approved close rule and honest receipt states. Current daemon-survives-
window-close behavior is not the approved target lifecycle.

The encrypted outgoing queue is distinct from optional history. Existing history is
unencrypted at rest; the queue's encryption must not be presented as encrypting
that history. Any history-policy changes require their own security/privacy review.

## Networking, updates and diagnostics

**LAN-9A:** configure the LAN listener and discovery automatically, avoiding routine
manual interface or port selection. Discovery remains an untrusted address hint;
authentication and current trust determine whether a connection is permitted.
Automatic configuration must avoid indiscriminate interface exposure. Define safe
interface selection and address-change handling, and explain restricted networks,
firewalls and discovery failures through guided troubleshooting. Keep advanced
listener/address controls available but hidden in Settings. Never weaken a firewall
automatically.

**LAN-9C:** offer optional GitHub update notifications, without automatic download or
installation. Clipboard sharing must continue to work without internet access. Update
checking is a separate optional internet interaction with GitHub, not a cloud transport
for clipboard content, account system or telemetry channel. Its consent/default,
frequency, failure behavior and minimal request data must be defined before acceptance;
no enabled-by-default update check is authorized by this specification.

Offer optional detailed local diagnostic logs excluding sensitive content. They must
not record clipboard/file payloads, previews, invitation secrets, comparison codes,
private keys or credentials. Define bounded retention, relevant metadata/redaction
and user controls before release. Logging must not silently enable uploads or telemetry.
Existing concise error reporting is not proof this detailed-log requirement is delivered.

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
| Sharing | Linux manual text/image sharing, opt-in automatic sending/application; Android foreground sharing and Share integration | Latest Android Kotlin/generated bindings/APK generation remain blocked; historical device successes do not accept current changes |
| Notifications | Incoming item feedback and manual copy exist in the interface | System notifications and configurable hidden-by-default notification previews belong to LAN-9C |
| History | Opt-in persisted history, restore/resend, retention; unencrypted at rest | Explain its privacy limits. The encrypted outgoing queue is independent of history |
| Offline delivery | LAN-9B encrypted 24-hour manual queue with cancellation, revocation handling and explicit uncertain receipts; live one-host Linux evidence | Desktop GUI and physical Android acceptance pending |
| Desktop lifecycle | Daemon currently survives GUI close; tray and opt-in login controls exist | LAN-9C revised close rule and lifecycle acceptance, including a real login cycle |
| Networking | LAN-9A Linux automatic physical/private LAN selection, scoped listener/discovery and advanced overrides; one-host live pairing/reconnect evidence | Ambiguous/unsupported topology needs explicit selection; physical phone/DHCP acceptance remains pending |
| Reliability/bounds | LAN-8A live isolated KWin recovery/fresh-delivery checks; LAN-8B diagnostic bounds and receipt regressions | Remaining compositor/UI/device checks; LAN-11 measured reliability/performance acceptance |
| Updates and detailed logs | No completed requirement acceptance recorded | LAN-9C optional GitHub notifications and sensitive-content-free detailed local diagnostics |
| Distribution | Local source-based Linux installer and historical debug APK builds exist | LAN-13 one Linux download and signed release APK on GitHub Releases; not yet delivered |
| Windows | Foundation, clipboard and desktop code retained; cross-compilation evidence exists | Native acceptance/distribution deferred; CI #20 fixture correction still needs native CI confirmation |

The Android Gradle/SDK limitations and Windows ACL-owner hypothesis remain unresolved
as detailed in DEV_STATE. Do not mark compilation as device verification, a fixture
correction as a native CI pass, or historical APK builds as generation of the latest APK.

## Roadmap and release gates

| Stage | Scope and status |
| --- | --- |
| LAN-8A | Existing reliability implementation and remaining acceptance checks; retain recorded live KWin evidence |
| LAN-8B | IPC bounds and delivery receipt hardening; implemented with focused regression evidence, not blanket release acceptance |
| LAN-9A | Implemented: automatic Linux networking with focused and one-host live evidence; remaining physical acceptance in DEV_STATE |
| LAN-9B | Implemented: encrypted persistent offline delivery, with live Linux evidence and remaining acceptance in DEV_STATE |
| LAN-9C | Planned: notifications, revised daemon lifecycle, optional update checking and optional local diagnostics |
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
