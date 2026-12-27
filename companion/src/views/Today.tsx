import { useCallback, useEffect, useMemo, useState } from "react";
import { api, clock, dayStart, hours, type Calendar, type Overview } from "../api";
import type { Run } from "../App";
import Timeline from "./Timeline";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

export default function Today({ data, run, openProject }: { data: Overview; run: Run; openProject: (id: number) => void }) {
  const active = data.projects.find((p) => p.id === data.active) ?? null;
  const todayTotal = data.projects.reduce((sum, p) => sum + p.today, 0);
  const weekTotal = data.projects.reduce((sum, p) => sum + p.week, 0);

  // Today's blocks for the timeline, refreshed with the rest of the window
  const [cal, setCal] = useState<Calendar | null>(null);
  const day = dayStart(new Date());
  const load = useCallback(async () => setCal(await api.calendar(day, day + 24 * 3600)), [day]);
  useEffect(() => {
    load().catch(() => {});
    const t = setInterval(() => load().catch(() => {}), 5000);
    return () => clearInterval(t);
  }, [load]);
  const projects = useMemo(() => new Map((cal?.projects ?? []).map((p) => [p.id, p])), [cal]);

  return (
    <>
      <header className="page-head">
        <h1>Heute</h1>
        <span className="muted num">
          gesamt {hours(todayTotal)} · Woche {hours(weekTotal)}
        </span>
      </header>

      <section className="now" style={{ "--project": active?.color ?? "var(--muted)" } as React.CSSProperties}>
        <div className="now-text">
          <span className="label">{data.running ? "Läuft" : data.slept ? "Pausiert" : "Gestoppt"}</span>
          <strong>{active?.name ?? "Kein Projekt"}</strong>
          <span className="muted">
            Sitzung {data.running ? hours(data.session) : "-"} · Woche {hours(active?.week ?? 0)}
          </span>
        </div>
        {/* Same big number as the device: today's total for the project */}
        <div className="now-clock" aria-label={`Heute ${hours(active?.today ?? 0)}`}>
          {clock(active?.today ?? 0)}
        </div>
        {active &&
          (data.running ? (
            <Button variant="primary" onClick={() => run(api.stop)}>
              Stoppen
            </Button>
          ) : (
            <Button variant="primary" onClick={() => run(() => api.start(active.id))}>
              Starten
            </Button>
          ))}
      </section>

      <section aria-label="Zeitstrahl heute">
        <Timeline day={day} entries={cal?.entries ?? []} projects={projects} />
      </section>

      <section>
        <ul className="list">
          {data.projects.map((p) => {
            const running = data.running && p.id === data.active;
            const share = todayTotal > 0 ? (p.today / todayTotal) * 100 : 0;
            return (
              <li key={p.id} className={p.id === data.active ? "row active" : "row"}>
                <span className="swatch" style={{ background: p.color }} aria-hidden="true" />
                <span className="name">
                  {p.name}
                  {running && <Badge variant="accent">läuft</Badge>}
                </span>
                <span className="meter" aria-hidden="true">
                  <span style={{ width: `${share}%`, background: p.color }} />
                </span>
                <span className="num" aria-label={`heute ${hours(p.today)}`}>
                  {hours(p.today)}
                </span>
                <span className="num muted" aria-label={`Woche ${hours(p.week)}`}>
                  {hours(p.week)}
                </span>
                <span className="actions">
                  {running ? (
                    <Button variant="ghost" size="sm" onClick={() => run(api.stop)} aria-label={`${p.name} stoppen`}>
                      Stoppen
                    </Button>
                  ) : (
                    <Button variant="ghost" size="sm" onClick={() => run(() => api.start(p.id))} aria-label={`${p.name} starten`}>
                      Starten
                    </Button>
                  )}
                  <Button variant="ghost" size="sm" onClick={() => openProject(p.id)} aria-label={`${p.name} bearbeiten`}>
                    Bearbeiten
                  </Button>
                </span>
              </li>
            );
          })}
        </ul>
        <p className="hint">
          Am Leitstand: drehen wählt ein Projekt, drücken startet oder stoppt den Timer, lang drücken öffnet dieses Fenster. Ein Tag
          zählt bis 4 Uhr früh, damit Arbeit über Mitternacht beim Abend bleibt.
        </p>
      </section>
    </>
  );
}
