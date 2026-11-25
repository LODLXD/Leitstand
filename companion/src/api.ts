import { invoke } from "@tauri-apps/api/core";

export type Project = { id: number; name: string; color: string };
export type ProjectRow = Project & { today: number; week: number };

export type Overview = {
  projects: ProjectRow[];
  active: number | null;
  running: boolean;
  session: number;
  model: string;
  device: string | null;
  /** The timer stopped because the Mac slept (from, to in unix seconds). */
  slept: { project_id: number; from: number; to: number } | null;
};

export type Action =
  | { kind: "open"; target: string; app: string }
  | { kind: "command"; command: string }
  | { kind: "toggle"; command: string }
  | { kind: "status"; command: string; every: number };

export type Button = { slot: number; label: string } & Action;
export type Preset = { name: string; hint: string; button: Button };
export type ProjectDetail = Project & { folders: string[]; buttons: Button[] };

export type Entry = { id: number; project_id: number; start: number; end: number; running: boolean };
export type Calendar = { projects: Project[]; entries: Entry[] };

export type DeviceSettings = { display: number; leds: number; sound: boolean };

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
  addProject: (name: string, color: string) => call<number>("add_project", { name, color }),
  updateProject: (id: number, name: string, color: string) => call<void>("update_project", { id, name, color }),
  archiveProject: (id: number) => call<void>("archive_project", { id }),
  archivedProjects: () => call<Project[]>("archived_projects"),
  restoreProject: (id: number) => call<void>("restore_project", { id }),
  resumeAfterSleep: (keep: boolean) => call<void>("resume_after_sleep", { keep }),
  dismissSleep: () => call<void>("dismiss_sleep"),
  projectDetail: (id: number) => call<ProjectDetail>("project_detail", { id }),
  addFolder: (id: number, path: string) => call<void>("add_folder", { id, path }),
  removeFolder: (id: number, path: string) => call<void>("remove_folder", { id, path }),
  setButton: (id: number, button: Button) => call<void>("set_button", { id, button }),
  clearButton: (id: number, slot: number) => call<void>("clear_button", { id, slot }),
  presets: () => call<Preset[]>("presets"),
  tryButton: (id: number, slot: number) => call<void>("try_button", { id, slot }),
  buttonOutput: (id: number, slot: number) => call<string | null>("button_output", { id, slot }),
  calendar: (from: number, to: number) => call<Calendar>("calendar", { from, to }),
  addEntry: (project: number, start: number, end: number) => call<number>("add_entry", { project, start, end }),
  updateEntry: (id: number, project: number, start: number, end: number) =>
    call<void>("update_entry", { id, project, start, end }),
  deleteEntry: (id: number) => call<void>("delete_entry", { id }),
  deviceSettings: () => call<DeviceSettings>("device_settings"),
  setDeviceSettings: (settings: DeviceSettings) => call<void>("set_device_settings", { settings }),
  models: () => call<string[]>("models"),
  setModel: (index: number) => call<void>("set_model", { index }),
  dataFolder: () => call<string>("data_folder"),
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
export const colorName = (c: string) => COLOR_NAMES[COLORS.indexOf(c)] ?? "eigene Farbe";
