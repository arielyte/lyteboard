import { invoke } from "@tauri-apps/api/core";

export type DaemonStatus = {
  running: boolean;
  version: string;
  pid: number;
  uptimeSeconds: number;
};
export type DiscoveryState = "off" | "loopback" | "running" | "unavailable";
export type Listener = {
  address: string;
  discovery: DiscoveryState;
  loopback: boolean;
  automatic: boolean;
  problem: string | null;
};
export type Device = {
  id: string;
  name: string;
  address: string | null;
  state: "online" | "offline" | "connecting";
};
export type DevicesView = {
  listener: Listener;
  devices: Device[];
  offline_delivery: boolean;
};
export type NearbyDevice = { id: string; address: string; paired: boolean };
export type ReceivedItem = Pick<HistoryEntry, "peer" | "media" | "size"> & {
  id: string;
};
export type Delivery = { id: string; error: string | null; queued: boolean };
export type Outgoing = { id: string; peer: string; state: string };
export type HistoryLimits = { entries: number; mib: number; days: number };
export type HistoryConfiguration = {
  enabled: boolean;
  limits: HistoryLimits;
  error: string | null;
};
export type HistoryEntry = {
  id: number;
  timestamp: number;
  media: "text" | "png" | "jpeg" | "webp";
  direction: "sent" | "received";
  peer: string;
  size: number;
};
export type HistoryPage = { entries: HistoryEntry[]; more: boolean };
export type Preview =
  { kind: "text"; text: string } | { kind: "image"; data: string };
export type ClipboardPreferences = {
  notification_previews: boolean;
  paused: boolean;
  send: boolean;
  apply: boolean;
  peers: string[];
  send_active: boolean;
  apply_active: boolean;
  send_error: string | null;
  apply_error: string | null;
};
export type DesktopPreferences = {
  startDaemon: boolean;
  closeToTray: boolean;
  minimizeToTray: boolean;
};
export type DesktopNotice = { message: string; error: boolean };
export type DesktopConfiguration = {
  managedLifecycle: boolean;
  preferences: DesktopPreferences;
  trayAvailable: boolean;
  startsAtLogin: boolean;
  error: string | null;
  lastNotice: DesktopNotice | null;
};
export type Invitation = {
  text: string;
  expiresAt: number;
  size: number;
  modules: string;
};
export type PairState =
  | { state: "idle" | "connecting" | "approving" | "paired" }
  | { state: "compare"; code: string }
  | { state: "failed"; error: string };

export const discoveryLabels: Record<DiscoveryState, string> = {
  off: "Off",
  loopback: "Paused on loopback",
  running: "On",
  unavailable: "Unavailable",
};

export type SupportChoices = {
  updates: boolean;
  diagnostics: boolean;
  last_check: number | null;
};
export const api = {
  support: () => invoke<SupportChoices>("support_settings"),
  saveSupport: (updates: boolean, diagnostics: boolean) =>
    invoke<SupportChoices>("save_support", { updates, diagnostics }),
  checkUpdates: () => invoke<string | null>("check_updates", { manual: true }),
  openReleases: () => invoke<void>("open_releases"),
  openDiagnostics: () => invoke<void>("open_diagnostics"),
  clearDiagnostics: () => invoke<void>("clear_diagnostics"),
  quit: () => invoke<void>("quit_application"),
  setNotificationPreviews: (enabled: boolean) =>
    invoke<ClipboardPreferences>("set_notification_previews", { enabled }),
  outgoing: () => invoke<Outgoing[]>("outgoing_queue"),
  cancelOutgoing: (id: string) => invoke<void>("cancel_outgoing", { id }),
  automaticNetwork: () => invoke<void>("automatic_network"),
  revoked: () => invoke<Device[]>("revoked_devices"),
  forgetRevoked: (id: string) =>
    invoke<void>("forget_revoked", { id, confirmed: true }),
  desktopConfiguration: () =>
    invoke<DesktopConfiguration>("desktop_configuration"),
  setDesktopPreferences: (preferences: DesktopPreferences) =>
    invoke<DesktopConfiguration>("set_desktop_preferences", { preferences }),
  setLoginStartup: (enabled: boolean) =>
    invoke<DesktopConfiguration>("set_login_startup", { enabled }),
  startDaemon: () => invoke<void>("start_daemon"),
  stopDaemon: () => invoke<void>("stop_daemon"),
  selectTrayRecipients: (ids: string[]) =>
    invoke<void>("select_tray_recipients", { ids }),
  minimizeToTray: () => invoke<void>("minimize_to_tray"),
  daemon: () => invoke<DaemonStatus | null>("daemon_status"),
  devices: () => invoke<DevicesView>("devices_snapshot"),
  discover: () => invoke<NearbyDevice[]>("discover_devices"),
  setListener: (endpoint: string) =>
    invoke<Listener>("set_listener", { endpoint }),
  setDiscovery: (enabled: boolean) =>
    invoke<Listener>("set_discovery", { enabled }),
  rename: (id: string, name: string) =>
    invoke<void>("rename_device", { id, name }),
  setAddress: (id: string, endpoint: string) =>
    invoke<void>("set_device_address", { id, endpoint }),
  remove: (id: string) => invoke<void>("remove_device", { id }),
  send: (recipients: string[]) =>
    invoke<Delivery[]>("send_clipboard", { recipients }),
  invite: () => invoke<Invitation>("pair_invite"),
  importInvitation: (invitation: string) =>
    invoke<void>("pair_import", { invitation }),
  pairStatus: () => invoke<PairState>("pair_status"),
  confirmPair: (code: string) => invoke<void>("pair_confirm", { code }),
  cancelPair: () => invoke<void>("pair_cancel"),
  latestReceived: () => invoke<ReceivedItem | null>("latest_received"),
  copyReceived: (id: string) => invoke<void>("copy_received", { id }),
  clipboardPreferences: () =>
    invoke<ClipboardPreferences>("clipboard_preferences"),
  setClipboardPause: (paused: boolean) =>
    invoke<ClipboardPreferences>("set_clipboard_pause", { paused }),
  setClipboardSending: (enabled: boolean) =>
    invoke<ClipboardPreferences>("set_clipboard_sending", { enabled }),
  setClipboardApplication: (enabled: boolean) =>
    invoke<ClipboardPreferences>("set_clipboard_application", { enabled }),
  setClipboardRecipient: (id: string, enabled: boolean) =>
    invoke<ClipboardPreferences>("set_clipboard_recipient", { id, enabled }),
  historyConfiguration: () =>
    invoke<HistoryConfiguration>("history_configuration"),
  configureHistory: (enabled: boolean, limits: HistoryLimits) =>
    invoke<HistoryConfiguration>("configure_history", { enabled, limits }),
  historyPage: (before: number | null, query: string) =>
    invoke<HistoryPage>("history_page", { before, query }),
  historyPreview: (id: number) => invoke<Preview>("history_preview", { id }),
  restoreHistory: (id: number) => invoke<void>("restore_history", { id }),
  resendHistory: (id: number, devices: string[]) =>
    invoke<Delivery[]>("resend_history", { id, devices }),
  deleteHistory: (id: number) => invoke<void>("delete_history", { id }),
  clearHistory: () => invoke<void>("clear_history", { confirmed: true }),
};

export function errorMessage(error: unknown): string {
  return typeof error === "string"
    ? error
    : error instanceof Error
      ? error.message
      : "The operation failed. Try again.";
}
