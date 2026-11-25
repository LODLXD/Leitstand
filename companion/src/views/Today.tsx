import { api, clock, hours, type Overview } from "../api";
import type { Run } from "../App";

export default function Today({ data, run }: { data: Overview; run: Run }) {
  const active = data.projects.find((p) => p.id === data.active) ?? null;
  const todayTotal = data.projects.reduce((sum, p) => sum + p.today, 0);
  const weekTotal = data.projects.reduce((sum, p) => sum + p.week, 0);

  return (
    <>
      <header className="page-head">
        <h1>Heute</h1>
        <span className="muted">
          gesamt {hours(todayTotal)} · Woche {hours(weekTotal)}
        </span>
      </header>

      <section className="now" style={{ "--project": active?.color ?? "var(--muted)" } as React.CSSProperties}>
        <div className="now-text">
          <span className="label">{data.running ? "Läuft" : "Gestoppt"}</span>
          <strong>{active?.name ?? "Kein Projekt"}</strong>
          <span className="muted">
            Sitzung {data.running ? hours(data.session) : "-"} · Woche {hours(active?.week ?? 0)} · {data.model}
          </span>
        </div>
        {/* Same big number as the device: today's total for the project */}
        <div className="now-clock">{clock(active?.today ?? 0)}</div>
        {active &&
          (data.running ? (
            <button className="primary" onClick={() => run(api.stop)}>
              Stoppen
            </button>
          ) : (
            <button className="primary" onClick={() => run(() => api.start(active.id))}>
              Starten
            </button>
          ))}
      </section>

      <section>
        <ul className="list">
          {data.projects.map((p) => {
            const running = data.running && p.id === data.active;
            const share = todayTotal > 0 ? (p.today / todayTotal) * 100 : 0;
            return (
              <li key={p.id} className={p.id === data.active ? "row active" : "row"}>
                <span className="swatch" style={{ background: p.color }} />
                <span className="name">
                  {p.name}
                  {running && <span className="badge">läuft</span>}
                </span>
                <span className="meter" aria-hidden="true">
                  <span style={{ width: `${share}%`, background: p.color }} />
                </span>
                <span className="num">{hours(p.today)}</span>
                <span className="num muted">{hours(p.week)}</span>
                <span className="actions">
                  {!running && (
                    <button className="ghost" onClick={() => run(() => api.start(p.id))}>
                      Starten
                    </button>
                  )}
                </span>
              </li>
            );
          })}
        </ul>
        <p className="hint">
          Am Leitstand: drehen wählt ein Projekt, drücken startet oder stoppt den Timer, lang drücken öffnet dieses Fenster.
        </p>
      </section>
    </>
  );
}
