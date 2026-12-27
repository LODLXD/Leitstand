import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, colorName, COLORS, hours, type Project, type Overview, type ProjectDetail } from "../api";
import type { Run } from "../App";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";

/** `newSlot`: a long press on a free key P1..P6 opened the form for it. */
export default function Projects({ data, run, focus, newSlot }: { data: Overview; run: Run; focus: number | null; newSlot?: number | null }) {
  const [selected, setSelected] = useState<number | null>(focus ?? data.active ?? data.projects[0]?.id ?? null);
  const [adding, setAdding] = useState(newSlot != null);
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
        <Button onClick={() => setAdding(true)}>Neues Projekt</Button>
      </header>
      <Dialog open={adding} onOpenChange={setAdding}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{newSlot != null ? `Neues Projekt für Taste P${newSlot}` : "Neues Projekt"}</DialogTitle>
          </DialogHeader>
          <NewProject
            slot={newSlot ?? null}
            onCancel={() => setAdding(false)}
            onAdd={async (name, color) => {
              let id = 0;
              if (await run(async () => (id = await api.addProject(name, color, newSlot ?? null)))) {
                setAdding(false);
                setSelected(id);
              }
            }}
          />
        </DialogContent>
      </Dialog>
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
        </ul>
        {archived.length > 0 && (
          <details className="archive">
            <summary>Archiviert ({archived.length})</summary>
            <ul className="list">
              {archived.map((p) => (
                <li key={p.id} className="archived">
                  <span className="swatch" style={{ background: p.color }} aria-hidden="true" />
                  <span className="name">{p.name}</span>
                  <Button variant="ghost" size="sm" onClick={() => run(() => api.restoreProject(p.id))} aria-label={`${p.name} wiederherstellen`}>
                    Wiederherstellen
                  </Button>
                  <AlertDialog>
                    <AlertDialogTrigger asChild>
                      <Button variant="ghost" size="sm" aria-label={`${p.name} löschen`}>
                        Löschen …
                      </Button>
                    </AlertDialogTrigger>
                    <AlertDialogContent>
                      <AlertDialogHeader>
                        <AlertDialogTitle>„{p.name}“ endgültig löschen?</AlertDialogTitle>
                        <AlertDialogDescription>
                          Das Projekt und alle erfassten Zeiten werden unwiderruflich gelöscht.
                        </AlertDialogDescription>
                      </AlertDialogHeader>
                      <AlertDialogFooter>
                        <AlertDialogCancel>Abbrechen</AlertDialogCancel>
                        <AlertDialogAction onClick={() => run(() => api.deleteProject(p.id)).then(() => loadArchived())}>
                          Endgültig löschen, mit Zeiten
                        </AlertDialogAction>
                      </AlertDialogFooter>
                    </AlertDialogContent>
                  </AlertDialog>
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

function NewProject({ slot, onAdd, onCancel }: { slot: number | null; onAdd: (name: string, color: string) => void; onCancel: () => void }) {
  const [name, setName] = useState("");
  const [color, setColor] = useState(COLORS[2]);
  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (name.trim()) onAdd(name.trim(), color);
      }}
    >
      {slot != null && <p className="muted small">Für die Taste P{slot}</p>}
      <Input id="new-project" placeholder="Name" value={name} onChange={(e) => setName(e.target.value)} maxLength={32} autoFocus />
      <ColorPicker value={color} onChange={setColor} />
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onCancel}>
          Abbrechen
        </Button>
        <Button type="submit" variant="primary" disabled={!name.trim()}>
          Anlegen
        </Button>
      </DialogFooter>
    </form>
  );
}

function ProjectEditor({ id, data, run }: { id: number; data: Overview; run: Run }) {
  const [detail, setDetail] = useState<ProjectDetail | null>(null);
  const [name, setName] = useState("");
  const [color, setColor] = useState("");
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
      <Card>
        <CardHeader>
          <CardTitle>Allgemein</CardTitle>
        </CardHeader>
        <CardContent>
        <form
          className="general"
          onSubmit={async (e) => {
            e.preventDefault();
            if (await run(() => api.updateProject(id, name.trim(), color))) await load();
          }}
        >
          <label className="field">
            <span className="field-label">Name</span>
            <Input id="project-name" value={name} onChange={(e) => setName(e.target.value)} maxLength={32} />
          </label>
          <div className="field">
            <span className="field-label" id="project-color">
              Farbe
            </span>
            <ColorPicker value={color} onChange={setColor} labelledBy="project-color" />
          </div>
          <div className="form-actions">
            <Button type="submit" variant={changed && name.trim() ? "primary" : "default"} disabled={!changed || !name.trim()}>
              Speichern
            </Button>
            {changed && (
              <Button
                type="button"
                variant="ghost"
                onClick={() => {
                  setName(detail.name);
                  setColor(detail.color);
                }}
              >
                Verwerfen
              </Button>
            )}
          </div>
        </form>
        <div className="field">
          <label htmlFor="project-key" className="field-label">
            Taste am Leitstand
          </label>
          <select
            id="project-key"
            value={detail.slot ?? ""}
            onChange={async (e) => {
              const v = e.target.value;
              const ok = v ? await run(() => api.setSlot(Number(v), id)) : await run(() => api.setSlot(detail.slot!, null));
              if (ok) await load();
            }}
          >
            <option value="">keine</option>
            {[1, 2, 3, 4, 5, 6].map((n) => {
              const owner = data.slots[n - 1];
              const other = owner !== null && owner !== id ? data.projects.find((p) => p.id === owner)?.name : null;
              return (
                <option key={n} value={n}>
                  P{n}
                  {other ? ` (statt ${other})` : ""}
                </option>
              );
            })}
          </select>
        </div>
        <p className="muted small stats">
          heute {hours(row?.today ?? 0)} · Woche {hours(row?.week ?? 0)} · insgesamt {hours(allTime)}
        </p>
        </CardContent>
      </Card>

      <section className="card">
        <h2>Ordner</h2>
        <p className="muted small">
          Die Modell-Taste öffnet ein neues VS-Code-Fenster im ersten Ordner des aktiven Projekts. Später ordnet die App auch
          Claude-Sitzungen aus diesen Ordnern dem Projekt zu.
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
        <h2>Fenster</h2>
        <p className="muted small">
          Kommen mit der Projekttaste nach vorn, dazu die Agents des Projekts. Dazu kommen sie am Leitstand: lang auf die Projekttaste,
          dann „Vorderes Fenster dazu“.
        </p>
        <ul className="folders">
          {detail.windows.length === 0 && <li className="muted">Noch kein Fenster.</li>}
          {detail.windows.map((w) => (
            <li key={`${w.app}|${w.title}`}>
              <span>
                <strong>{w.app_name}</strong> <span className="muted">{w.title || "(ohne Titel)"}</span>
              </span>
              <button className="ghost" onClick={async () => (await run(() => api.removeWindow(id, w.app, w.title))) && load()}>
                Entfernen
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section className="card danger-zone">
        <h2>Archivieren</h2>
        <p className="muted small">
          Das Projekt verschwindet aus den Listen und gibt seine Taste frei. Seine Zeiten bleiben im Kalender, und unter „Archiviert“ holst du es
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

export function ColorPicker({
  value,
  onChange,
  labelledBy,
  palette = COLORS,
}: {
  value: string;
  onChange: (c: string) => void;
  labelledBy?: string;
  palette?: string[];
}) {
  return (
    <span className="colors" role="radiogroup" aria-label={labelledBy ? undefined : "Farbe"} aria-labelledby={labelledBy}>
      {palette.map((c) => (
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
      {/* Any colour: LEDs show saturated colours best, e.g. #00ff00 */}
      <input
        type="color"
        className={palette.includes(value) ? "custom-color" : "custom-color selected"}
        value={value || "#000000"}
        onChange={(e) => onChange(e.target.value)}
        aria-label="Eigene Farbe"
        title="Eigene Farbe"
      />
    </span>
  );
}
