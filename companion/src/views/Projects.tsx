import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, colorName, COLORS, hours, type Action, type Project, type Button, type Overview, type Preset, type ProjectDetail } from "../api";
import type { Run } from "../App";

const KINDS: { kind: Action["kind"]; label: string; hint: string }[] = [
  { kind: "open", label: "Öffnen", hint: "Adresse, Datei oder Ordner, optional mit einer bestimmten App" },
  { kind: "command", label: "Befehl", hint: "Läuft einmal im Projektordner. LED: pulsiert, dann grün oder rot" },
  { kind: "toggle", label: "Ein/Aus", hint: "Startet beim ersten Druck, stoppt beim nächsten. LED an, solange er läuft" },
  { kind: "status", label: "Status", hint: "Prüft regelmäßig. Grün, wenn der Befehl ohne Fehler endet, sonst rot" },
];

export default function Projects({ data, run, focus }: { data: Overview; run: Run; focus: number | null }) {
  const [selected, setSelected] = useState<number | null>(focus ?? data.active ?? data.projects[0]?.id ?? null);
  const [adding, setAdding] = useState(false);
  const [archived, setArchived] = useState<Project[]>([]);
  const loadArchived = useCallback(async () => setArchived(await api.archivedProjects()), []);
  // Reload when the number of projects changes (archived or restored)
  useEffect(() => {
    loadArchived().catch(() => {});
  }, [loadArchived, data.projects.length]);

  // Keep a valid selection when a project is archived
  useEffect(() => {
    if (selected !== null && !data.projects.some((p) => p.id === selected)) setSelected(data.projects[0]?.id ?? null);
  }, [data.projects, selected]);

  return (
    <>
      <header className="page-head">
        <h1>Projekte</h1>
        <button onClick={() => setAdding(true)}>Neues Projekt</button>
      </header>
      <div className="split">
        <div className="picker-column">
        <ul className="list picker" aria-label="Projekte">
          {data.projects.map((p) => (
            <li key={p.id}>
              <button
                className={p.id === selected ? "pick active" : "pick"}
                aria-current={p.id === selected ? "true" : undefined}
                onClick={() => setSelected(p.id)}
              >
                <span className="swatch" style={{ background: p.color }} aria-hidden="true" />
                <span className="name">{p.name}</span>
                <span className="num muted">{hours(p.week)}</span>
              </button>
            </li>
          ))}
          {adding && (
            <li>
              <NewProject
                onCancel={() => setAdding(false)}
                onAdd={async (name, color) => {
                  let id = 0;
                  if (await run(async () => (id = await api.addProject(name, color)))) {
                    setAdding(false);
                    setSelected(id);
                  }
                }}
              />
            </li>
          )}
        </ul>
        {archived.length > 0 && (
          <details className="archive">
            <summary>Archiviert ({archived.length})</summary>
            <ul className="list">
              {archived.map((p) => (
                <li key={p.id} className="archived">
                  <span className="swatch" style={{ background: p.color }} aria-hidden="true" />
                  <span className="name">{p.name}</span>
                  <button className="ghost" onClick={() => run(() => api.restoreProject(p.id))} aria-label={`${p.name} wiederherstellen`}>
                    Wiederherstellen
                  </button>
                </li>
              ))}
            </ul>
          </details>
        )}
        </div>
        {selected !== null && <ProjectEditor key={selected} id={selected} data={data} run={run} />}
      </div>
    </>
  );
}

function NewProject({ onAdd, onCancel }: { onAdd: (name: string, color: string) => void; onCancel: () => void }) {
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[2]);
  return (
    <form
      className="new-project"
      onSubmit={(e) => {
        e.preventDefault();
        if (name.trim()) onAdd(name.trim(), color);
      }}
    >
      <input id="new-project" placeholder="Name" value={name} onChange={(e) => setName(e.target.value)} maxLength={32} autoFocus />
      <ColorPicker value={color} onChange={setColor} />
      <div className="form-actions">
        <button type="submit" disabled={!name.trim()}>
          Anlegen
        </button>
        <button type="button" className="ghost" onClick={onCancel}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

function ProjectEditor({ id, data, run }: { id: number; data: Overview; run: Run }) {
  const [detail, setDetail] = useState<ProjectDetail | null>(null);
  const [name, setName] = useState("");
  const [color, setColor] = useState("");
  // ?slot=3 opens a key's editor right away (used for the screenshots)
  const [slot, setSlot] = useState<number | null>(() => Number(new URLSearchParams(location.search).get("slot")) || null);
  const [confirmArchive, setConfirmArchive] = useState(false);

  // All-time total, archived time included
  const [allTime, setAllTime] = useState(0);
  useEffect(() => {
    api
      .calendar(0, Math.floor(Date.now() / 1000) + 60)
      .then((c) => setAllTime(c.entries.filter((e) => e.project_id === id).reduce((s, e) => s + (e.end - e.start), 0)))
      .catch(() => {});
  }, [id]);

  const load = useCallback(async () => {
    const d = await api.projectDetail(id);
    setDetail(d);
    setName(d.name);
    setColor(d.color);
  }, [id]);
  useEffect(() => {
    load().catch(() => {});
  }, [load]);

  if (!detail) return <div className="muted">Lädt …</div>;
  const changed = name.trim() !== detail.name || color !== detail.color;
  const row = data.projects.find((p) => p.id === id);

  const chooseFolder = async () => {
    const path = await open({ directory: true, multiple: false, title: "Projektordner wählen" });
    if (typeof path === "string" && (await run(() => api.addFolder(id, path)))) await load();
  };

  return (
    <div className="editor">
      <section className="card">
        <h2>Allgemein</h2>
        <form
          className="general"
          onSubmit={async (e) => {
            e.preventDefault();
            if (await run(() => api.updateProject(id, name.trim(), color))) await load();
          }}
        >
          <label className="field">
            <span className="field-label">Name</span>
            <input id="project-name" value={name} onChange={(e) => setName(e.target.value)} maxLength={32} />
          </label>
          <div className="field">
            <span className="field-label" id="project-color">
              Farbe
            </span>
            <ColorPicker value={color} onChange={setColor} labelledBy="project-color" />
          </div>
          <div className="form-actions">
            <button type="submit" className={changed && name.trim() ? "primary" : ""} disabled={!changed || !name.trim()}>
              Speichern
            </button>
            {changed && (
              <button
                type="button"
                className="ghost"
                onClick={() => {
                  setName(detail.name);
                  setColor(detail.color);
                }}
              >
                Verwerfen
              </button>
            )}
          </div>
        </form>
        <p className="muted small stats">
          heute {hours(row?.today ?? 0)} · Woche {hours(row?.week ?? 0)} · insgesamt {hours(allTime)}
        </p>
      </section>

      <section className="card">
        <h2>Ordner</h2>
        <p className="muted small">
          Tasten laufen im ersten Ordner. Später ordnet die App auch Claude-Sitzungen aus diesen Ordnern dem Projekt zu.
        </p>
        <ul className="folders">
          {detail.folders.length === 0 && <li className="muted">Noch kein Ordner verbunden.</li>}
          {detail.folders.map((f) => (
            <li key={f}>
              <code>{f}</code>
              <button className="ghost" onClick={async () => (await run(() => api.removeFolder(id, f))) && load()}>
                Entfernen
              </button>
            </li>
          ))}
        </ul>
        <button onClick={chooseFolder}>Ordner hinzufügen …</button>
      </section>

      <section className="card">
        <h2>Tasten</h2>
        <p className="muted small">Die sechs Tasten am Leitstand gehören zum aktiven Projekt. Lang drücken am Gerät öffnet dieses Fenster.</p>
        <div className="keys">
          {[1, 2, 3, 4, 5, 6].map((n) => {
            const b = detail.buttons.find((x) => x.slot === n);
            return (
              <button
                key={n}
                className={n === slot ? "key active" : b ? "key" : "key empty"}
                aria-pressed={n === slot}
                aria-label={`Taste ${n}: ${b ? `${b.label}, ${KINDS.find((k) => k.kind === b.kind)?.label}` : "frei"}`}
                onClick={() => setSlot(n)}
              >
                <span className="key-num">{n}</span>
                <span className="key-label">{b?.label ?? "frei"}</span>
                <span className="key-kind">{b ? KINDS.find((k) => k.kind === b.kind)?.label : ""}</span>
              </button>
            );
          })}
        </div>
        {slot !== null && (
          <ButtonEditor
            key={`${id}-${slot}`}
            projectId={id}
            slot={slot}
            button={detail.buttons.find((b) => b.slot === slot) ?? null}
            hasFolder={detail.folders.length > 0}
            run={run}
            onChanged={load}
          />
        )}
      </section>

      <section className="card danger-zone">
        <h2>Archivieren</h2>
        <p className="muted small">
          Das Projekt verschwindet aus den Listen und vom Gerät. Seine Zeiten bleiben im Kalender, und unter „Archiviert“ holst du es
          jederzeit zurück.
        </p>
        {confirmArchive ? (
          <div className="form-actions">
            <button className="danger" onClick={() => run(() => api.archiveProject(id))}>
              „{detail.name}“ archivieren
            </button>
            <button className="ghost" onClick={() => setConfirmArchive(false)}>
              Abbrechen
            </button>
          </div>
        ) : (
          <button onClick={() => setConfirmArchive(true)}>Archivieren …</button>
        )}
      </section>
    </div>
  );
}

function blank(slot: number, kind: Action["kind"], label = ""): Button {
  switch (kind) {
    case "open":
      return { slot, label, kind, target: "", app: "" };
    case "status":
      return { slot, label, kind, command: "", every: 60 };
    default:
      return { slot, label, kind, command: "" };
  }
}

function ButtonEditor(props: {
  projectId: number;
  slot: number;
  button: Button | null;
  hasFolder: boolean;
  run: Run;
  onChanged: () => Promise<void>;
}) {
  const { projectId, slot, run } = props;
  const [b, setB] = useState<Button>(props.button ?? blank(slot, "open"));
  const [presets, setPresets] = useState<Preset[]>([]);
  const [output, setOutput] = useState<string | null>(null);

  useEffect(() => {
    api.presets().then(setPresets).catch(() => {});
  }, []);
  // Output of the last run, e.g. why a test key turned red
  useEffect(() => {
    const t = setInterval(() => api.buttonOutput(projectId, slot).then(setOutput).catch(() => {}), 1500);
    return () => clearInterval(t);
  }, [projectId, slot]);

  const set = (patch: Partial<Button>) => setB({ ...b, ...patch } as Button);
  const kindHint = KINDS.find((k) => k.kind === b.kind)?.hint;

  return (
    <form
      className="button-editor"
      onSubmit={async (e) => {
        e.preventDefault();
        if (await run(() => api.setButton(projectId, b))) await props.onChanged();
      }}
    >
      <div className="field">
        <label htmlFor="preset">Vorlage</label>
        <select
          id="preset"
          value=""
          onChange={(e) => {
            const p = presets.find((x) => x.name === e.target.value);
            if (p) setB({ ...p.button, slot } as Button);
          }}
        >
          <option value="">Vorlage wählen …</option>
          {presets.map((p) => (
            <option key={p.name} value={p.name}>
              {p.name}: {p.hint}
            </option>
          ))}
        </select>
      </div>

      <div className="field">
        <span className="field-label">Art</span>
        <div className="segmented" role="radiogroup" aria-label="Art">
          {KINDS.map((k) => (
            <button
              key={k.kind}
              type="button"
              role="radio"
              aria-checked={b.kind === k.kind}
              className={b.kind === k.kind ? "seg active" : "seg"}
              onClick={() => b.kind !== k.kind && setB(blank(slot, k.kind, b.label))}
            >
              {k.label}
            </button>
          ))}
        </div>
        <p className="muted small">{kindHint}</p>
      </div>

      <div className="field">
        <label htmlFor="button-label">Beschriftung</label>
        <input id="button-label" value={b.label} onChange={(e) => set({ label: e.target.value })} maxLength={24} required />
      </div>

      {b.kind === "open" ? (
        <>
          <div className="field">
            <label htmlFor="button-target">Ziel</label>
            <input id="button-target" value={b.target} onChange={(e) => set({ target: e.target.value })} placeholder="https://… oder {ordner}" required />
          </div>
          <div className="field">
            <label htmlFor="button-app">App (optional)</label>
            <input id="button-app" value={b.app} onChange={(e) => set({ app: e.target.value })} placeholder="z. B. Visual Studio Code" />
          </div>
        </>
      ) : (
        <div className="field">
          <label htmlFor="button-command">Befehl</label>
          <textarea id="button-command" rows={2} value={b.command} onChange={(e) => set({ command: e.target.value })} required spellCheck={false} />
        </div>
      )}
      {b.kind === "status" && (
        <div className="field">
          <label htmlFor="button-every">Prüfen alle … Sekunden</label>
          <input id="button-every" type="number" min={10} max={3600} value={b.every} onChange={(e) => set({ every: Number(e.target.value) })} />
        </div>
      )}

      <p className="muted small">
        <code>{"{ordner}"}</code> steht für den ersten Projektordner. Befehle laufen dort in deiner Shell, mit Homebrew im Pfad.
        {!props.hasFolder && " Noch kein Ordner verbunden: Befehle gehen erst danach."}
      </p>

      <div className="form-actions">
        <button type="submit" className="primary">
          Speichern
        </button>
        {props.button && (
          <>
            <button type="button" onClick={() => run(() => api.tryButton(projectId, slot))}>
              Ausprobieren
            </button>
            <button
              type="button"
              className="ghost"
              onClick={async () => {
                if (await run(() => api.clearButton(projectId, slot))) {
                  setB(blank(slot, "open"));
                  await props.onChanged();
                }
              }}
            >
              Taste leeren
            </button>
          </>
        )}
      </div>

      {output && (
        <details className="output">
          <summary>Letzte Ausgabe</summary>
          <pre>{output}</pre>
        </details>
      )}
    </form>
  );
}

export function ColorPicker({ value, onChange, labelledBy }: { value: string; onChange: (c: string) => void; labelledBy?: string }) {
  return (
    <span className="colors" role="radiogroup" aria-label={labelledBy ? undefined : "Farbe"} aria-labelledby={labelledBy}>
      {COLORS.map((c) => (
        <button
          key={c}
          type="button"
          role="radio"
          aria-checked={c === value}
          aria-label={colorName(c)}
          title={colorName(c)}
          className={c === value ? "dot selected" : "dot"}
          style={{ background: c }}
          onClick={() => onChange(c)}
        />
      ))}
    </span>
  );
}
