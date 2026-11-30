import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, hhmm, type Navigate, type Overview } from "./api";
import Keys from "./views/Keys";
import Today from "./views/Today";
import CalendarView from "./views/CalendarView";
import Projects from "./views/Projects";
import Settings from "./views/Settings";
import Stats from "./views/Stats";

type Tab = "today" | "calendar" | "stats" | "projects" | "keys" | "settings";
const TABS: { id: Tab; label: string }[] = [
  { id: "today", label: "Heute" },
  { id: "calendar", label: "Kalender" },
  { id: "stats", label: "Statistik" },
  { id: "projects", label: "Projekte" },
  { id: "keys", label: "Tasten" },
  { id: "settings", label: "Einstellungen" },
];

export default function App() {
  // #calendar etc. opens a tab directly (also used for the screenshots)
  const [tab, setTab] = useState<Tab>(() => {
    const fromHash = location.hash.slice(1) as Tab;
    return TABS.some((t) => t.id === fromHash) ? fromHash : "today";
  });
  const [data, setData] = useState<Overview | null>(null);
  // Project the Projekte tab opens with (from "Bearbeiten" on Heute)
  const [focus, setFocus] = useState<number | null>(null);
  const openProject = useCallback((id: number) => {
    setFocus(id);
    setTab("projects");
  }, []);
  // Free key P1..P6 the new-project form is for (long press on the device)
  const [newSlot, setNewSlot] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  // A long press on the device opens a project or the form for a new one
  useEffect(() => {
    const off = listen<Navigate>("navigate", ({ payload }) => {
      if (payload.kind === "project") {
        setNewSlot(null);
        openProject(payload.id);
      } else if (payload.kind === "new_project") {
        setFocus(null);
        setNewSlot(payload.slot);
        setTab("projects");
      }
    }).catch(() => () => {});
    return () => {
      off.then((f) => f());
    };
  }, [openProject]);

  const refresh = useCallback(async () => {
    try {
      setData(await api.overview());
    } catch (e) {
      setError((e as Error).message);
    }
  }, []);

  // The device changes things too (knob, keys), so the window follows the
  // core once a second instead of waiting for its own clicks.
  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 1000);
    return () => clearInterval(timer);
  }, [refresh]);

  /** Runs an action, shows its error, refreshes afterwards. */
  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      try {
        await action();
        setError(null);
        await refresh();
        return true;
      } catch (e) {
        setError((e as Error).message);
        return false;
      }
    },
    [refresh],
  );

  return (
    <div className="shell">
      <nav className="nav" aria-label="Bereiche">
        <div className="brand">Leitstand</div>
        {TABS.map((t) => (
          <button
            key={t.id}
            className={t.id === tab ? "nav-item active" : "nav-item"}
            aria-current={t.id === tab ? "page" : undefined}
            onClick={() => {
              setFocus(null);
              setNewSlot(null);
              setTab(t.id);
            }}
          >
            {t.label}
          </button>
        ))}
        <div className={data?.device ? "device on" : "device"}>
          <span className="device-dot" aria-hidden="true" />
          {data?.device ? "Gerät verbunden" : "Gerät nicht verbunden"}
        </div>
      </nav>
      <main className="content">
        {error && (
          <p className="error" role="alert">
            {error}
            <button className="ghost" onClick={() => setError(null)}>
              Schließen
            </button>
          </p>
        )}
        {data?.slept && <SleepQuestion data={data} run={run} />}
        {!data ? (
          <p className="muted">Lädt …</p>
        ) : tab === "today" ? (
          <Today data={data} run={run} openProject={openProject} />
        ) : tab === "calendar" ? (
          <CalendarView data={data} run={run} />
        ) : tab === "stats" ? (
          <Stats />
        ) : tab === "projects" ? (
          <Projects key={newSlot ? `new-${newSlot}` : (focus ?? "projects")} data={data} run={run} focus={focus} newSlot={newSlot} />
        ) : tab === "keys" ? (
          <Keys data={data} run={run} />
        ) : (
          <Settings data={data} run={run} />
        )}
      </main>
    </div>
  );
}

/** The Mac slept while the timer ran; ask whether that was work. */
function SleepQuestion({ data, run }: { data: Overview; run: Run }) {
  const slept = data.slept!;
  const name = data.projects.find((p) => p.id === slept.project_id)?.name ?? "Der Timer";
  return (
    <section className="notice" role="alert">
      <p>
        <strong>Pause erkannt.</strong> Der Mac hat von {hhmm(slept.from)} bis {hhmm(slept.to)} geschlafen. „{name}“ wurde um{" "}
        {hhmm(slept.from)} gestoppt, die Zeit dazwischen zählt nicht.
      </p>
      <div className="form-actions">
        <button className="primary" onClick={() => run(() => api.resumeAfterSleep(false))}>
          Weiter ab jetzt
        </button>
        <button onClick={() => run(() => api.resumeAfterSleep(true))}>Pause mitzählen</button>
        <button className="ghost" onClick={() => run(api.dismissSleep)}>
          Gestoppt lassen
        </button>
      </div>
    </section>
  );
}

export type Run = (action: () => Promise<unknown>) => Promise<boolean>;
