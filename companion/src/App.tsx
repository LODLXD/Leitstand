import { useCallback, useEffect, useState } from "react";
import { api, type Overview } from "./api";
import Today from "./views/Today";
import CalendarView from "./views/CalendarView";
import Projects from "./views/Projects";
import Settings from "./views/Settings";

type Tab = "today" | "calendar" | "projects" | "settings";
const TABS: { id: Tab; label: string }[] = [
  { id: "today", label: "Heute" },
  { id: "calendar", label: "Kalender" },
  { id: "projects", label: "Projekte" },
  { id: "settings", label: "Einstellungen" },
];

export default function App() {
  // #calendar etc. opens a tab directly (also used for the screenshots)
  const [tab, setTab] = useState<Tab>(() => {
    const fromHash = location.hash.slice(1) as Tab;
    return TABS.some((t) => t.id === fromHash) ? fromHash : "today";
  });
  const [data, setData] = useState<Overview | null>(null);
  const [error, setError] = useState<string | null>(null);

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
          <button key={t.id} className={t.id === tab ? "nav-item active" : "nav-item"} onClick={() => setTab(t.id)}>
            {t.label}
          </button>
        ))}
        <div className={data?.device ? "device on" : "device"}>
          <span className="device-dot" />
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
        {!data ? (
          <p className="muted">Lädt …</p>
        ) : tab === "today" ? (
          <Today data={data} run={run} />
        ) : tab === "calendar" ? (
          <CalendarView data={data} run={run} />
        ) : tab === "projects" ? (
          <Projects data={data} run={run} />
        ) : (
          <Settings data={data} run={run} />
        )}
      </main>
    </div>
  );
}

export type Run = (action: () => Promise<unknown>) => Promise<boolean>;
