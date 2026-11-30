import { useEffect, useState } from "react";
import { api, LED_COLORS, type Colors, type Overview } from "../api";
import type { Run } from "../App";
import { ColorPicker } from "./Projects";

type Bottom = "confirm" | "pause" | "cancel" | "model";
// Left to right as on the device (docs/FIRMWARE.md, section 3)
const BOTTOM: { key: Bottom; label: string; short: string; long: string }[] = [
  { key: "confirm", label: "Bestätigen", short: "noch frei, später Rückfragen von Claude bestätigen", long: "" },
  { key: "pause", label: "Pausieren", short: "Timer stoppen oder starten", long: "" },
  { key: "cancel", label: "Abbrechen", short: "Projektliste oder Modellwahl verlassen", long: "" },
  { key: "model", label: "Modell", short: "neues VS-Code-Fenster im Projektordner", long: "Modell wählen" },
];

/** The keys of the device as they sit on it: what each does, its colour. */
export default function Keys({ data, run }: { data: Overview; run: Run }) {
  // Edited locally, saved on each change, so pickers stay responsive
  const [colors, setColors] = useState<Colors>(data.colors);
  useEffect(() => setColors(data.colors), [data.colors]);
  const save = (next: Colors) => {
    setColors(next);
    run(() => api.setColors(next));
  };
  const project = (id: number | null) => data.projects.find((p) => p.id === id) ?? null;
  const active = project(data.active);

  const agent = (n: number) => {
    const a = data.agents[n - 1];
    return (
      <div className="keycap" key={`a${n}`} style={{ "--key": colors.agents[n - 1] } as React.CSSProperties}>
        <div className="keycap-head">
          <span className="keycap-name">A{n}</span>
          <span className={a ? "keycap-what" : "keycap-what muted"} title={a?.title}>
            {a ? a.workspace : "kein Fenster"}
          </span>
        </div>
        <ColorPicker
          palette={LED_COLORS}
          value={colors.agents[n - 1]}
          onChange={(c) => save({ ...colors, agents: colors.agents.map((x, i) => (i === n - 1 ? c : x)) })}
        />
        {a && (
          <div className="keycap-actions">
            <button className="ghost" onClick={() => run(() => api.focusAgent(n))}>
              Fenster zeigen
            </button>
            <button className="ghost" onClick={() => run(() => api.clearAgent(n))} aria-label={`Fenster von A${n} lösen`}>
              Lösen
            </button>
          </div>
        )}
      </div>
    );
  };

  const slot = (n: number) => {
    const p = project(data.slots[n - 1]);
    return (
      <div className="keycap" key={`p${n}`} style={{ "--key": p?.color ?? "transparent" } as React.CSSProperties}>
        <div className="keycap-head">
          <label className="keycap-name" htmlFor={`slot-${n}`}>
            P{n}
          </label>
          {p && p.id === data.active && <span className="badge">aktiv</span>}
        </div>
        <select id={`slot-${n}`} value={p?.id ?? ""} onChange={(e) => run(() => api.setSlot(n, e.target.value ? Number(e.target.value) : null))}>
          <option value="">frei</option>
          {data.projects.map((x) => (
            <option key={x.id} value={x.id}>
              {x.name}
            </option>
          ))}
        </select>
        <p className="muted small">{p ? "Farbe: im Projekt" : "Lang drücken: vorderes Fenster wird Projekt"}</p>
      </div>
    );
  };

  return (
    <>
      <header className="page-head">
        <h1>Tasten</h1>
      </header>

      <section className="card">
        <p className="muted small keypad-note">
          A1 bis A4 gehören zum aktiven Projekt{active ? `: ${active.name}` : ""}. Jedes Projekt hat eigene Agents.
        </p>
        <div className="keypad" aria-label="Tasten am Leitstand">
          <div className="keypad-row">
            {agent(1)}
            {agent(2)}
            <span className="keypad-gap" />
            {slot(1)}
            {slot(2)}
            {slot(3)}
          </div>
          <div className="keypad-row">
            {agent(3)}
            {agent(4)}
            <span className="keypad-gap" />
            {slot(4)}
            {slot(5)}
            {slot(6)}
          </div>
          <div className="keypad-row bottom">
            {BOTTOM.map((b) => (
              <div className="keycap" key={b.key} style={{ "--key": colors[b.key] } as React.CSSProperties}>
                <div className="keycap-head">
                  <span className="keycap-name">{b.label}</span>
                </div>
                <ColorPicker palette={LED_COLORS} value={colors[b.key]} onChange={(c) => save({ ...colors, [b.key]: c })} />
                <p className="muted small">
                  {b.short}
                  {b.long && ` · lang: ${b.long}`}
                </p>
              </div>
            ))}
          </div>
        </div>
      </section>

      <section className="card">
        <h2>So funktionieren die Tasten</h2>
        <dl className="key-help">
          <dt>P1 bis P6</dt>
          <dd>
            Kurz: zu diesem Projekt wechseln, sein Timer startet, seine Fenster und Agents kommen nach vorn. Beim aktiven Projekt: Timer
            stoppen oder starten. Lang auf einer freien Taste: das Fenster, das gerade vorne ist (jede App), wird ein neues Projekt. Lang
            auf einer belegten Taste: Auswahl am Display mit dem Rad: vorderes Fenster dazu, Projekt beenden, beenden und Programme
            schließen.
          </dd>
          <dt>A1 bis A4</dt>
          <dd>
            Lang auf einem freien Agent: das Fenster, das gerade vorne ist, gehört ab jetzt zu ihm, zum Beispiel das mit der
            Claude-Sitzung. Lang auf einem belegten: entkoppeln. Kurz: sein Fenster nach vorn holen, auch von einem anderen Schreibtisch.
            Jedes Projekt hat eigene Agents. Leuchtet nur mit Fenster.
          </dd>
          <dt>Drehrad</dt>
          <dd>Drehen: Projektliste. Drücken: Timer stoppen oder starten. Lang: dieses Fenster öffnen.</dd>
        </dl>
        <p className="muted small">
          Zuordnungen bleiben gespeichert, auch über Nacht und nach einem Neustart, bis du sie lang drückend löst. Fenster erkennt die
          App an ihrem Titel (bei VS Code auch am Ordner). Ändert sich der Titel ganz, findet sie das Fenster nicht mehr: dann neu
          zuweisen. Dafür braucht Leitstand einmal die Bedienungshilfen (Systemeinstellungen,
          Datenschutz und Sicherheit, Bedienungshilfen). Satte Farben wie #00ff00 sehen auf den LEDs am besten aus.
        </p>
      </section>
    </>
  );
}
