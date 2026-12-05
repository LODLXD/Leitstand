import { invoke } from "@tauri-apps/api/core";

export type Project = { id: number; name: string; color: string };
export type ProjectRow = Project & { today: number; week: number };

export type Overview = {
  projects: ProjectRow[];
  active: number | null;
  running: boolean;
  session: number;
  device: string | null;
  /** The timer stopped because the Mac slept (from, to in unix seconds). */
  slept: { project_id: number; from: number; to: number } | null;
  /** Project id per key P1..P6 */
  slots: (number | null)[];
  /** VS Code window per key A1..A4 */
  agents: (Agent | null)[];
  /** What Claude Code does in A1..A4, from its hooks */
  states: (AgentState | null)[];
  colors: Colors;
  /** Permission requests show on the device, Abbrechen denies them */
  approvals: boolean;
  pairing: Pairing;
};

/** Pairing with the device: only signed key presses count (docs/SECURITY.md). */
export type Pairing = {
  /** This Mac has a key */
  paired: boolean;
  /** The connected device says it has one */
  device_paired: boolean;
  /** Six digits while the device waits for Bestätigen + Abbrechen */
  code: string | null;
  /** The key is still being read from the keychain (macOS may ask first) */
  loading: boolean;
};

export type AgentState = "working" | "done" | "needs_me";
/** VS Code windows with the extension, Claude Code hooks in place. */
export type AssistStatus = { windows: number; hooks: boolean; approvals: boolean };

export type Agent = { n: number; app: string; title: string; workspace: string; assigned_at: number };
export type AppWindow = { app: string; app_name: string; title: string };
export type Colors = { agents: string[]; confirm: string; pause: string; cancel: string; model: string };
export type ProjectDetail = Project & { folders: string[]; slot: number | null; windows: AppWindow[] };
/** What the window shows after a long press on the device. */
export type Navigate = { kind: "main" } | { kind: "project"; id: number } | { kind: "new_project"; slot: number };

export type Entry = { id: number; project_id: number; start: number; end: number; running: boolean };
export type Calendar = { projects: Project[]; entries: Entry[] };

export type DeviceSettings = { display: number; leds: number; sound: boolean };

/** One version from a changelog, newest first (core/src/changelog.rs). */
export type Version = { version: string; date: string; sections: { title: string; items: string[] }[] };
/** Running app version and the changelogs built into it. */
export type Versions = { app: string; app_log: Version[]; firmware_log: Version[] };

// Errors from the Rust side arrive as plain strings, already in German
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : "Die App antwortet nicht.");
  }
}

export const api = {
  overview: () => call<Overview>("overview"),
  start: (id: number) => call<void>("start", { id }),
  stop: () => call<void>("stop"),
  addProject: (name: string, color: string, slot: number | null = null) => call<number>("add_project", { name, color, slot }),
  updateProject: (id: number, name: string, color: string) => call<void>("update_project", { id, name, color }),
  archiveProject: (id: number) => call<void>("archive_project", { id }),
  archivedProjects: () => call<Project[]>("archived_projects"),
  restoreProject: (id: number) => call<void>("restore_project", { id }),
  deleteProject: (id: number) => call<void>("delete_project", { id }),
  resumeAfterSleep: (keep: boolean) => call<void>("resume_after_sleep", { keep }),
  dismissSleep: () => call<void>("dismiss_sleep"),
  projectDetail: (id: number) => call<ProjectDetail>("project_detail", { id }),
  addFolder: (id: number, path: string) => call<void>("add_folder", { id, path }),
  removeFolder: (id: number, path: string) => call<void>("remove_folder", { id, path }),
  setSlot: (slot: number, project: number | null) => call<void>("set_slot", { slot, project }),
  clearAgent: (n: number) => call<void>("clear_agent", { n }),
  removeWindow: (project: number, app: string, title: string) => call<void>("remove_window", { project, app, title }),
  focusAgent: (n: number) => call<void>("focus_agent", { n }),
  setColors: (colors: Colors) => call<void>("set_colors", { colors }),
  assistStatus: () => call<AssistStatus>("assist_status"),
  setClaudeHooks: (on: boolean) => call<void>("set_claude_hooks", { on }),
  setApprovals: (on: boolean) => call<void>("set_approvals", { on }),
  startPairing: () => call<string>("start_pairing"),
  unpair: () => call<void>("unpair"),
  calendar: (from: number, to: number) => call<Calendar>("calendar", { from, to }),
  addEntry: (project: number, start: number, end: number) => call<number>("add_entry", { project, start, end }),
  updateEntry: (id: number, project: number, start: number, end: number) =>
    call<void>("update_entry", { id, project, start, end }),
  deleteEntry: (id: number) => call<void>("delete_entry", { id }),
  deviceSettings: () => call<DeviceSettings>("device_settings"),
  setDeviceSettings: (settings: DeviceSettings) => call<void>("set_device_settings", { settings }),
  dataFolder: () => call<string>("data_folder"),
  versions: () => call<Versions>("versions"),
};

const pad = (n: number) => String(n).padStart(2, "0");

export const clock = (s: number) => `${Math.floor(s / 3600)}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
// Same format as on the device: "4:15h"
export const hours = (s: number) => `${Math.floor(s / 3600)}:${pad(Math.floor((s % 3600) / 60))}h`;

/** Seconds of `entry` that fall into `from..to` (unix seconds). */
export const overlap = (e: Entry, from: number, to: number) => Math.max(0, Math.min(e.end, to) - Math.max(e.start, from));

/** Local midnight as unix seconds. The Mac runs in Europe/Berlin. */
export const dayStart = (d: Date) => Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 1000);
export const hhmm = (unix: number) => {
  const d = new Date(unix * 1000);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
};
/** "09:30" on the day starting at `day` → unix seconds. */
export const atTime = (day: number, value: string) => {
  const [h, m] = value.split(":").map(Number);
  const d = new Date(day * 1000);
  return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, m).getTime() / 1000);
};

export const COLORS = ["#22c55e", "#06b6d4", "#3b82f6", "#a855f7", "#ec4899", "#f97316", "#eab308", "#64748b"];
/** Spoken names for VoiceOver, same order as COLORS. */
export const COLOR_NAMES = ["Grün", "Türkis", "Blau", "Lila", "Pink", "Orange", "Gelb", "Grau"];
export const colorName = (c: string) => COLOR_NAMES[COLORS.indexOf(c)] ?? LED_NAMES[LED_COLORS.indexOf(c)] ?? "eigene Farbe";
/** Saturated colours for keys that only exist as LEDs (agents, bottom keys). */
export const LED_COLORS = ["#ff0000", "#ff5000", "#ffa000", "#00ff00", "#00d5ff", "#0000ff", "#8a2bff", "#ff2bd6", "#ffffff"];
export const LED_NAMES = ["Rot", "Orange", "Gelb", "Grün", "Eisblau", "Blau", "Violett", "Magenta", "Weiß"];
