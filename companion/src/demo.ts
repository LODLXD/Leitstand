// Made-up data for running the window in a browser (`npm run dev`, then
// open with ?demo). Stands in for the Rust core by answering the same
// commands; used for the README screenshots. Never loaded in the app.

import type { Agent, Entry, Project } from "./api";

type Args = Record<string, unknown>;

const at = (daysAgo: number, h: number, m = 0) => {
  const d = new Date();
  return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate() - daysAgo, h, m).getTime() / 1000);
};
// The demo always plays at 15:42 today, so screenshots look the same at
// any hour; the clock still ticks from there.
const loaded = Date.now();
const now = () => at(0, 15, 42) + Math.floor((Date.now() - loaded) / 1000);

const archived: Project[] = [{ id: 5, name: "Buch schreiben", color: "#a855f7" }];
const projects: Project[] = [
  { id: 1, name: "Kliqtape Branding", color: "#22c55e" },
  { id: 2, name: "Libsignal", color: "#06b6d4" },
  { id: 3, name: "SQL Datenbank", color: "#f97316" },
  { id: 4, name: "Hetzner Server", color: "#ec4899" },
];

const slots = [1, 2, 3, 4, null, null];
const agents: (Agent | null)[] = [
  { n: 1, app: "com.microsoft.VSCode", title: "App.tsx \u2014 kliqtape-brand", workspace: "kliqtape-brand", assigned_at: at(0, 9, 0) },
  { n: 2, app: "com.microsoft.VSCode", title: "server.ts \u2014 hetzner-infra", workspace: "hetzner-infra", assigned_at: at(0, 11, 0) },
  null,
  null,
];
const colors = {
  agents: ["#00d5ff", "#8a2bff", "#ff2bd6", "#ff7a00"],
  confirm: "#00ff00",
  pause: "#ffa000",
  cancel: "#ff0000",
  model: "#0000ff",
};
const folders: Record<number, string[]> = { 1: ["/Users/demo/Developer/kliqtape-brand"] };

// Five months of plausible workdays, fixed so the screenshots stay the same
const entries: Entry[] = [];
let nextId = 1;
const plan: [number, number, number, number, number][] = [
  // project, from h, from m, to h, to m
  [1, 8, 45, 11, 30],
  [2, 12, 15, 14, 40],
  [3, 15, 0, 16, 20],
  [4, 16, 30, 17, 15],
];
for (let daysAgo = 150; daysAgo >= 1; daysAgo--) {
  const weekday = new Date(at(daysAgo, 12) * 1000).getDay();
  if (weekday === 0 || weekday === 6) continue;
  plan.forEach(([p, fh, fm, th, tm], i) => {
    if ((daysAgo + i) % 5 === 0) return; // not every project every day
    if (p === 3 && daysAgo > 90) return; // the database project started later
    const shift = ((daysAgo * 7 + i * 3) % 4) * 10;
    entries.push({ id: nextId++, project_id: p, start: at(daysAgo, fh, fm + shift), end: at(daysAgo, th, tm + shift), running: false });
  });
  // An archived project from earlier months, still in the statistics
  if (daysAgo > 70 && weekday !== 5) {
    entries.push({ id: nextId++, project_id: 5, start: at(daysAgo, 18, 0), end: at(daysAgo, 20, 15), running: false });
  }
}
// Today: a finished block and the running one
entries.push({ id: nextId++, project_id: 2, start: at(0, 8, 30), end: at(0, 10, 5), running: false });
entries.push({ id: nextId++, project_id: 1, start: at(0, 10, 20), end: at(0, 12, 35), running: false });
entries.push({ id: nextId++, project_id: 4, start: at(0, 13, 10), end: at(0, 13, 55), running: false });
const runningStart = now() - (1 * 3600 + 42 * 60 + 7);
entries.push({ id: nextId++, project_id: 1, start: runningStart, end: now(), running: true });

const seconds = (id: number, from: number, to: number) =>
  entries
    .filter((e) => e.project_id === id)
    .reduce((sum, e) => sum + Math.max(0, Math.min(e.running ? now() : e.end, to) - Math.max(e.start, from)), 0);

function overview() {
  const day = at(0, 0);
  const d = new Date();
  const week = at((d.getDay() + 6) % 7, 0);
  return {
    projects: projects.map((p) => ({ ...p, today: seconds(p.id, day, now()), week: seconds(p.id, week, now()) })),
    active: 1,
    running: true,
    session: now() - runningStart,
    device: "Firmware 0.8.0, Protokoll 3",
    // ?slept shows the question after a sleep
    slept: new URLSearchParams(location.search).has("slept") ? { project_id: 1, from: at(0, 12, 35), to: at(0, 13, 5) } : null,
    slots,
    agents,
    states: ["working", "needs_me", null, null],
    colors,
    approvals: true,
    pairing: { paired: true, device_paired: true, code: null, loading: false },
  };
}

const handlers: Record<string, (a: Args) => unknown> = {
  overview,
  project_detail: (a) => {
    const id = a.id as number;
    const slot = slots.indexOf(id);
    const windows = id === 1 ? [{ app: "com.figma.Desktop", app_name: "Figma", title: "Kliqtape Brand Guide" }] : [];
    return { ...projects.find((p) => p.id === id), folders: folders[id] ?? [], slot: slot >= 0 ? slot + 1 : null, windows };
  },
  archived_projects: () => archived,
  calendar: (a) => ({
    projects: [...projects, ...archived],
    entries: entries
      .map((e) => (e.running ? { ...e, end: now() } : e))
      .filter((e) => e.start < (a.to as number) && e.end > (a.from as number)),
  }),
  device_settings: () => ({ display: 60, leds: 80, sound: true }),
  assist_status: () => ({ windows: 2, hooks: true, approvals: true }),
  data_folder: () => "/Users/demo/Library/Application Support/io.github.lodlxd.leitstand",
  // A short excerpt; the app itself shows the full changelogs
  versions: () => ({
    app: "0.7.0",
    app_log: [
      { version: "0.7.0", date: "2026-12-27", sections: [{ title: "Geändert", items: ["VS Code nur noch über die Erweiterung: Die App tippt nie mehr in VS Code"] }] },
      { version: "0.6.0", date: "2026-12-05", sections: [{ title: "Hinzugefügt", items: ["Versionsverlauf in den Einstellungen: installierte App-Version, Firmware des Geräts und beide Changelogs"] }] },
      { version: "0.5.0", date: "2026-12-04", sections: [{ title: "Hinzugefügt", items: ["SSH-Freigabe vom Gerät: lang Bestätigen öffnet die Ansicht `Freigabe SSH`"] }] },
      { version: "0.4.0", date: "2026-12-02", sections: [{ title: "Hinzugefügt", items: ["Kopplung mit dem Gerät, Schlüssel im Schlüsselbund von macOS"] }] },
    ],
    firmware_log: [
      { version: "0.8.0", date: "2026-12-02", sections: [{ title: "Hinzugefügt", items: ["Kopplung mit dem Mac und signierte Events"] }] },
    ],
  }),
};

(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
  invoke: async (cmd: string, args: Args) => {
    const handler = handlers[cmd];
    // Changes are accepted and forgotten: the demo stays the same
    return handler ? handler(args ?? {}) : null;
  },
  transformCallback: () => 0,
};
