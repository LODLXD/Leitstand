import { useCallback, useEffect, useState } from "react";
import { api, clock, hours, type Overview, type ProjectRow } from "./api";

const COLORS = ["#22c55e", "#06b6d4", "#3b82f6", "#a855f7", "#ec4899", "#f97316", "#eab308", "#64748b"];

export default function App() {
  const [data, setData] = useState<Overview | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setData(await api.overview());
      setError(null);
    } catch (e) {
      setError((e as Error).message);
    }
  }, []);

  // The device changes things too (knob, keys), so the window follows
  // the core once a second instead of waiting for its own clicks.
  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 1000);
    return () => clearInterval(timer);
  }, [refresh]);

  const run = (action: () => Promise<unknown>) => async () => {
    try {
      await action();
      await refresh();
    } catch (e) {
      setError((e as Error).message);
    }
  };

  if (!data) return <main className="app">{error ? <p className="error">{error}</p> : <p className="muted">Lädt …</p>}</main>;

  const active = data.projects.find((p) => p.id === data.active) ?? null;
  const todayTotal = data.projects.reduce((sum, p) => sum + p.today, 0);

  return (
    <main className="app">
      <header className="top">
        <h1>Leitstand</h1>
        <span className={data.device ? "device on" : "device"}>
          {data.device ? `Verbunden · ${data.device}` : "Gerät nicht verbunden"}
        </span>
      </header>

      {error && <p className="error">{error}</p>}

      <section className="now" style={{ "--project": active?.color ?? "var(--muted)" } as React.CSSProperties}>
        <div className="now-text">
          <span className="label">{data.running ? "Läuft" : "Gestoppt"}</span>
          <strong>{active?.name ?? "Kein Projekt"}</strong>
          <span className="muted">
            heute {hours(active?.today ?? 0)} · Woche {hours(active?.week ?? 0)} · {data.model}
          </span>
        </div>
        <div className="now-clock">{clock(data.running ? data.session : 0)}</div>
        {active &&
          (data.running ? (
            <button className="primary" onClick={run(api.stop)}>
              Stoppen
            </button>
          ) : (
            <button className="primary" onClick={run(() => api.start(active.id))}>
              Starten
            </button>
          ))}
      </section>

      <section>
        <div className="section-head">
          <h2>Projekte</h2>
          <span className="muted">heute gesamt {hours(todayTotal)}</span>
        </div>
        <ul className="projects">
          {data.projects.map((p) => (
            <ProjectItem
              key={p.id}
              project={p}
              active={p.id === data.active}
              running={data.running && p.id === data.active}
              onStart={run(() => api.start(p.id))}
              onSave={(name, color) => run(() => api.updateProject(p.id, name, color))()}
              onArchive={run(() => api.archiveProject(p.id))}
            />
          ))}
        </ul>
        <AddProject onAdd={(name, color) => run(() => api.addProject(name, color))()} />
      </section>

      <footer className="muted">
        Drehen am Gerät wählt ein Projekt, Drücken stoppt oder startet den Timer. Alle Daten bleiben auf diesem Mac.
      </footer>
    </main>
  );
}

function ProjectItem(props: {
  project: ProjectRow;
  active: boolean;
  running: boolean;
  onStart: () => void;
  onSave: (name: string, color: string) => void;
  onArchive: () => void;
}) {
  const { project: p } = props;
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState(p.name);
  const [color, setColor] = useState(p.color);
  const [confirmArchive, setConfirmArchive] = useState(false);

  if (editing) {
    return (
      <li className="project editing">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (name.trim()) {
              props.onSave(name.trim(), color);
              setEditing(false);
            }
          }}
        >
          <ColorPicker value={color} onChange={setColor} />
          <input id={`name-${p.id}`} value={name} onChange={(e) => setName(e.target.value)} maxLength={32} autoFocus />
          <button type="submit">Speichern</button>
          <button type="button" className="ghost" onClick={() => setEditing(false)}>
            Abbrechen
          </button>
        </form>
      </li>
    );
  }

  return (
    <li className={props.active ? "project active" : "project"}>
      <span className="swatch" style={{ background: p.color }} />
      <span className="name">
        {p.name}
        {props.running && <span className="badge">läuft</span>}
      </span>
      <span className="num">{hours(p.today)}</span>
      <span className="num muted">{hours(p.week)}</span>
      <span className="actions">
        {!props.running && (
          <button className="ghost" onClick={props.onStart}>
            Starten
          </button>
        )}
        <button className="ghost" onClick={() => setEditing(true)}>
          Bearbeiten
        </button>
        {confirmArchive ? (
          <>
            <button className="danger" onClick={props.onArchive}>
              Archivieren
            </button>
            <button className="ghost" onClick={() => setConfirmArchive(false)}>
              Nein
            </button>
          </>
        ) : (
          <button className="ghost" onClick={() => setConfirmArchive(true)}>
            Archivieren
          </button>
        )}
      </span>
    </li>
  );
}

function AddProject({ onAdd }: { onAdd: (name: string, color: string) => void }) {
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[2]);
  return (
    <form
      className="add"
      onSubmit={(e) => {
        e.preventDefault();
        if (!name.trim()) return;
        onAdd(name.trim(), color);
        setName("");
      }}
    >
      <ColorPicker value={color} onChange={setColor} />
      <input id="new-project" placeholder="Neues Projekt" value={name} onChange={(e) => setName(e.target.value)} maxLength={32} />
      <button type="submit" disabled={!name.trim()}>
        Anlegen
      </button>
    </form>
  );
}

function ColorPicker({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  return (
    <span className="colors" role="radiogroup" aria-label="Farbe">
      {COLORS.map((c) => (
        <button
          key={c}
          type="button"
          role="radio"
          aria-checked={c === value}
          aria-label={c}
          className={c === value ? "dot selected" : "dot"}
          style={{ background: c }}
          onClick={() => onChange(c)}
        />
      ))}
    </span>
  );
}
