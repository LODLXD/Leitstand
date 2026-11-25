import { useCallback, useEffect, useMemo, useState } from "react";
import { api, atTime, dayStart, hhmm, hours, overlap, type Calendar, type Entry, type Overview, type Project } from "../api";
import type { Run } from "../App";

const WEEKDAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString();

export default function CalendarView({ data, run }: { data: Overview; run: Run }) {
  const [month, setMonth] = useState(() => new Date(new Date().getFullYear(), new Date().getMonth(), 1));
  const [day, setDay] = useState(() => new Date());
  const [cal, setCal] = useState<Calendar | null>(null);
  const [editing, setEditing] = useState<number | "new" | null>(null);

  // Grid from the Monday before the 1st to the Sunday after the last day
  const gridStart = addDays(month, -((month.getDay() + 6) % 7));
  const monthEnd = new Date(month.getFullYear(), month.getMonth() + 1, 0);
  const gridEnd = addDays(monthEnd, 7 - ((monthEnd.getDay() + 6) % 7));
  const from = dayStart(gridStart);
  const to = dayStart(gridEnd);

  const load = useCallback(async () => setCal(await api.calendar(from, to)), [from, to]);
  useEffect(() => {
    load().catch(() => setCal({ projects: [], entries: [] }));
  }, [load]);
  // The running entry grows, and the device can start or stop things
  useEffect(() => {
    const t = setInterval(() => load().catch(() => {}), 5000);
    return () => clearInterval(t);
  }, [load]);

  const projects = useMemo(() => new Map((cal?.projects ?? []).map((p) => [p.id, p])), [cal]);
  const days: Date[] = [];
  for (let d = gridStart; d < gridEnd; d = addDays(d, 1)) days.push(d);

  const perDay = (d: Date) => {
    const s = dayStart(d);
    const e = dayStart(addDays(d, 1));
    const byProject = new Map<number, number>();
    for (const entry of cal?.entries ?? []) {
      const secs = overlap(entry, s, e);
      if (secs > 0) byProject.set(entry.project_id, (byProject.get(entry.project_id) ?? 0) + secs);
    }
    return byProject;
  };

  const monthTotal = useMemo(() => {
    const s = dayStart(month);
    const e = dayStart(addDays(monthEnd, 1));
    return (cal?.entries ?? []).reduce((sum, entry) => sum + overlap(entry, s, e), 0);
  }, [cal, month, monthEnd]);

  const save = async (action: () => Promise<unknown>) => {
    if (await run(action)) {
      setEditing(null);
      await load();
    }
  };

  return (
    <>
      <header className="page-head">
        <h1>Kalender</h1>
        <div className="month-nav">
          <button className="ghost" aria-label="Vorheriger Monat" onClick={() => setMonth(new Date(month.getFullYear(), month.getMonth() - 1, 1))}>
            ‹
          </button>
          <strong>
            {MONTHS[month.getMonth()]} {month.getFullYear()}
          </strong>
          <button className="ghost" aria-label="Nächster Monat" onClick={() => setMonth(new Date(month.getFullYear(), month.getMonth() + 1, 1))}>
            ›
          </button>
          <button
            className="ghost"
            onClick={() => {
              const now = new Date();
              setMonth(new Date(now.getFullYear(), now.getMonth(), 1));
              setDay(now);
            }}
          >
            Heute
          </button>
          <span className="muted">Monat {hours(monthTotal)}</span>
        </div>
      </header>

      <div className="month" role="grid">
        {WEEKDAYS.map((w) => (
          <div key={w} className="weekday" role="columnheader">
            {w}
          </div>
        ))}
        {days.map((d) => {
          const byProject = perDay(d);
          const total = [...byProject.values()].reduce((a, b) => a + b, 0);
          const classes = ["day"];
          if (d.getMonth() !== month.getMonth()) classes.push("outside");
          if (sameDay(d, day)) classes.push("selected");
          if (sameDay(d, new Date())) classes.push("today");
          return (
            <button key={d.toISOString()} className={classes.join(" ")} onClick={() => setDay(d)} role="gridcell">
              <span className="day-num">{d.getDate()}</span>
              {total > 0 && <span className="day-total">{hours(total)}</span>}
              <span className="day-bar">
                {[...byProject.entries()].map(([id, secs]) => (
                  <span key={id} style={{ flexGrow: secs, background: projects.get(id)?.color ?? "var(--muted)" }} />
                ))}
              </span>
            </button>
          );
        })}
      </div>

      <DayDetail
        day={day}
        cal={cal}
        projects={projects}
        active={data.projects}
        editing={editing}
        setEditing={setEditing}
        save={save}
      />
    </>
  );
}

function DayDetail(props: {
  day: Date;
  cal: Calendar | null;
  projects: Map<number, Project>;
  active: Project[];
  editing: number | "new" | null;
  setEditing: (v: number | "new" | null) => void;
  save: (action: () => Promise<unknown>) => Promise<void>;
}) {
  const { day, cal, projects, editing, setEditing, save } = props;
  const s = dayStart(day);
  const e = dayStart(addDays(day, 1));
  const entries = (cal?.entries ?? []).filter((x) => overlap(x, s, e) > 0);

  // Show 7 to 20 o'clock, widened to whatever the day really has
  const firstHour = Math.min(7, ...entries.map((x) => new Date(Math.max(x.start, s) * 1000).getHours()));
  const lastHour = Math.max(20, ...entries.map((x) => Math.ceil((Math.min(x.end, e) - s) / 3600)));
  const span = (lastHour - firstHour) * 3600;
  const left = (t: number) => ((Math.max(t, s) - s - firstHour * 3600) / span) * 100;

  const totals = new Map<number, number>();
  for (const x of entries) totals.set(x.project_id, (totals.get(x.project_id) ?? 0) + overlap(x, s, e));

  const title = day.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" });

  return (
    <section className="day-detail">
      <div className="section-head">
        <h2>{title}</h2>
        <button onClick={() => setEditing("new")}>Eintrag nachtragen</button>
      </div>

      <div className="timeline" aria-label="Zeitstrahl">
        <div className="timeline-track">
          {entries.map((x) => {
            const p = projects.get(x.project_id);
            const l = left(x.start);
            const w = left(Math.min(x.end, e)) - l;
            return (
              <button
                key={x.id}
                className={x.running ? "block running" : "block"}
                style={{ left: `${l}%`, width: `max(${w}%, 4px)`, background: p?.color ?? "var(--muted)" }}
                title={`${p?.name ?? "?"} ${hhmm(x.start)} bis ${x.running ? "jetzt" : hhmm(x.end)}`}
                onClick={() => setEditing(x.id)}
              />
            );
          })}
        </div>
        <div className="timeline-scale">
          {Array.from({ length: lastHour - firstHour + 1 }, (_, i) => firstHour + i).map((h) => (
            <span key={h} style={{ left: `${((h - firstHour) * 3600 / span) * 100}%` }}>
              {h}
            </span>
          ))}
        </div>
      </div>

      {totals.size > 0 && (
        <div className="day-totals">
          {[...totals.entries()].map(([id, secs]) => (
            <span key={id}>
              <i className="swatch" style={{ background: projects.get(id)?.color }} />
              {projects.get(id)?.name} {hours(secs)}
            </span>
          ))}
        </div>
      )}

      {editing === "new" && (
        <EntryForm
          projects={props.active}
          day={s}
          initial={{ project: props.active[0]?.id ?? 0, from: "09:00", to: "10:00" }}
          onCancel={() => setEditing(null)}
          onSave={(project, start, end) => save(() => api.addEntry(project, start, end))}
        />
      )}

      <ul className="list entries">
        {entries.length === 0 && <li className="row empty muted">Keine Einträge an diesem Tag.</li>}
        {entries.map((x) =>
          editing === x.id ? (
            <li key={x.id} className="row editing">
              <EntryForm
                projects={props.active.some((p) => p.id === x.project_id) ? props.active : [...props.active, projects.get(x.project_id)!]}
                day={s}
                running={x.running}
                initial={{ project: x.project_id, from: hhmm(x.start), to: hhmm(x.end) }}
                onCancel={() => setEditing(null)}
                onSave={(project, start, end) => save(() => api.updateEntry(x.id, project, start, end))}
                onDelete={x.running ? undefined : () => save(() => api.deleteEntry(x.id))}
              />
            </li>
          ) : (
            <EntryRow key={x.id} entry={x} project={projects.get(x.project_id)} onEdit={() => setEditing(x.id)} />
          ),
        )}
      </ul>
    </section>
  );
}

function EntryRow({ entry, project, onEdit }: { entry: Entry; project?: Project; onEdit: () => void }) {
  return (
    <li className="row entry">
      <span className="swatch" style={{ background: project?.color }} />
      <span className="name">
        {project?.name ?? "Gelöschtes Projekt"}
        {entry.running && <span className="badge">läuft</span>}
      </span>
      <span className="num">
        {hhmm(entry.start)} bis {entry.running ? "jetzt" : hhmm(entry.end)}
      </span>
      <span className="num muted">{hours(entry.end - entry.start)}</span>
      <span className="actions">
        <button className="ghost" onClick={onEdit}>
          Bearbeiten
        </button>
      </span>
    </li>
  );
}

function EntryForm(props: {
  projects: Project[];
  day: number;
  running?: boolean;
  initial: { project: number; from: string; to: string };
  onCancel: () => void;
  onSave: (project: number, start: number, end: number) => void;
  onDelete?: () => void;
}) {
  const [project, setProject] = useState(props.initial.project);
  const [from, setFrom] = useState(props.initial.from);
  const [to, setTo] = useState(props.initial.to);
  const [confirmDelete, setConfirmDelete] = useState(false);
  return (
    <form
      className="entry-form"
      onSubmit={(e) => {
        e.preventDefault();
        props.onSave(project, atTime(props.day, from), atTime(props.day, to));
      }}
    >
      <select id="entry-project" value={project} onChange={(e) => setProject(Number(e.target.value))} aria-label="Projekt">
        {props.projects.map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
      </select>
      <label>
        von <input id="entry-from" type="time" value={from} onChange={(e) => setFrom(e.target.value)} required />
      </label>
      {props.running ? (
        <span className="muted">bis jetzt (läuft)</span>
      ) : (
        <label>
          bis <input id="entry-to" type="time" value={to} onChange={(e) => setTo(e.target.value)} required />
        </label>
      )}
      <button type="submit">Speichern</button>
      <button type="button" className="ghost" onClick={props.onCancel}>
        Abbrechen
      </button>
      {props.onDelete &&
        (confirmDelete ? (
          <button type="button" className="danger" onClick={props.onDelete}>
            Wirklich löschen
          </button>
        ) : (
          <button type="button" className="ghost" onClick={() => setConfirmDelete(true)}>
            Löschen
          </button>
        ))}
    </form>
  );
}
