import { invoke } from "@tauri-apps/api/core";

export type ProjectRow = { id: number; name: string; color: string; today: number; week: number };

export type Overview = {
  projects: ProjectRow[];
  active: number | null;
  running: boolean;
  session: number;
  model: string;
  device: string | null;
};

// Errors from the Rust side arrive as plain strings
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
};

export const clock = (s: number) =>
  `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;

export const hours = (s: number) => `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")} h`;
