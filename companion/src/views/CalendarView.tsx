import { useCallback, useEffect, useMemo, useState } from "react";
import type { ColumnDef } from "@tanstack/react-table";
import { api, atTime, dayStart, hhmm, hours, overlap, type Calendar, type Entry, type Overview, type Project } from "../api";
import type { Run } from "../App";
import Timeline from "./Timeline";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DataTable } from "@/components/ui/data-table";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";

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

      {/* Plain buttons: a grid role would need rows, and VoiceOver reads the labels fine */}
      <div className="month" aria-label={`${MONTHS[month.getMonth()]} ${month.getFullYear()}`} role="group">
        {WEEKDAYS.map((w) => (
          <div key={w} className="weekday" aria-hidden="true">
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
            <button
              key={d.toISOString()}
              className={classes.join(" ")}
              onClick={() => setDay(d)}
              aria-pressed={sameDay(d, day)}
              aria-current={sameDay(d, new Date()) ? "date" : undefined}
              aria-label={`${d.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" })}${total > 0 ? `, ${hours(total)}` : ", keine Zeiten"}`}
            >
              <span className="day-num">{d.getDate()}</span>
              {total > 0 && <span className="day-total">{hours(total)}</span>}
              <span className="day-bar" aria-hidden="true">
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

  const totals = new Map<number, number>();
  for (const x of entries) totals.set(x.project_id, (totals.get(x.project_id) ?? 0) + overlap(x, s, e));

  const title = day.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" });

  return (
    <section className="day-detail">
      <div className="section-head">
        <h2>{title}</h2>
        <Button onClick={() => setEditing("new")}>Eintrag nachtragen</Button>
      </div>

      <Timeline day={s} entries={entries} projects={projects} onSelect={(x) => setEditing(x.id)} />

      {totals.size > 0 && (
        <div className="day-totals">
          {[...totals.entries()].map(([id, secs]) => (
            <span key={id}>
              <i className="swatch" style={{ background: projects.get(id)?.color }} aria-hidden="true" />
              {projects.get(id)?.name} {hours(secs)}
            </span>
          ))}
        </div>
      )}

      <EntriesTable entries={entries} projects={projects} onEdit={(id) => setEditing(id)} />

      <Dialog open={editing !== null} onOpenChange={(open) => !open && setEditing(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{editing === "new" ? "Eintrag nachtragen" : "Eintrag bearbeiten"}</DialogTitle>
          </DialogHeader>
          {editing === "new" && (
            <EntryForm
              projects={props.active}
              day={s}
              initial={{ project: props.active[0]?.id ?? 0, from: "09:00", to: "10:00" }}
              onCancel={() => setEditing(null)}
              onSave={(project, start, end) => save(() => api.addEntry(project, start, end))}
            />
          )}
          {typeof editing === "number" && (() => {
            const x = entries.find((item) => item.id === editing);
            if (!x) return null;
            const formProjects = props.active.some((p) => p.id === x.project_id)
              ? props.active
              : projects.get(x.project_id)
                ? [...props.active, projects.get(x.project_id)!]
                : props.active;
            return (
              <EntryForm
                projects={formProjects}
                day={s}
                running={x.running}
                initial={{ project: x.project_id, from: hhmm(x.start), to: hhmm(x.end) }}
                onCancel={() => setEditing(null)}
                onSave={(project, start, end) => save(() => api.updateEntry(x.id, project, start, end))}
                onDelete={x.running ? undefined : () => save(() => api.deleteEntry(x.id))}
              />
            );
          })()}
        </DialogContent>
      </Dialog>
    </section>
  );
}

function EntriesTable({
  entries,
  projects,
  onEdit,
}: {
  entries: Entry[];
  projects: Map<number, Project>;
  onEdit: (id: number) => void;
}) {
  const columns = useMemo<ColumnDef<Entry>[]>(
    () => [
      {
        id: "project",
        accessorFn: (row) => projects.get(row.project_id)?.name ?? "Gelöschtes Projekt",
        header: "Projekt",
        cell: ({ row }) => {
          const project = projects.get(row.original.project_id);
          return (
            <span className="flex items-center gap-2 font-medium">
              <span className="swatch" style={{ background: project?.color }} aria-hidden="true" />
              <span>{project?.name ?? "Gelöschtes Projekt"}</span>
              {row.original.running && <Badge variant="accent">läuft</Badge>}
            </span>
          );
        },
      },
      {
        accessorKey: "start",
        header: "Zeitraum",
        cell: ({ row }) => (
          <span className="tabular-nums">
            {hhmm(row.original.start)} bis {row.original.running ? "jetzt" : hhmm(row.original.end)}
          </span>
        ),
      },
      {
        id: "duration",
        accessorFn: (row) => row.end - row.start,
        header: "Dauer",
        meta: { right: true },
        cell: ({ row }) => <span className="muted">{hours(row.original.end - row.original.start)}</span>,
      },
      {
        id: "actions",
        header: "",
        enableSorting: false,
        meta: { right: true },
        cell: ({ row }) => {
          const project = projects.get(row.original.project_id);
          return (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => onEdit(row.original.id)}
              aria-label={`${project?.name ?? "Eintrag"} ${hhmm(row.original.start)} bearbeiten`}
            >
              Bearbeiten
            </Button>
          );
        },
      },
    ],
    [projects, onEdit],
  );

  return (
    <div className="mt-3">
      <DataTable
        columns={columns}
        data={entries}
        initialSort={[{ id: "start", desc: false }]}
        emptyText="Keine Einträge an diesem Tag."
      />
    </div>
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
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        props.onSave(project, atTime(props.day, from), atTime(props.day, to));
      }}
    >
      <label className="flex flex-col gap-1 text-xs">
        <span className="muted">Projekt</span>
        <select
          id="entry-project"
          value={project}
          onChange={(e) => setProject(Number(e.target.value))}
          aria-label="Projekt"
          className="h-8 rounded-md border border-input bg-background px-2.5 text-xs text-foreground"
        >
          {props.projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
      </label>
      <div className="grid grid-cols-2 gap-3">
        <label className="flex flex-col gap-1 text-xs">
          <span className="muted">Von</span>
          <Input id="entry-from" type="time" value={from} onChange={(e) => setFrom(e.target.value)} required />
        </label>
        {props.running ? (
          <div className="flex items-end pb-2 text-xs muted">bis jetzt (läuft)</div>
        ) : (
          <label className="flex flex-col gap-1 text-xs">
            <span className="muted">Bis</span>
            <Input id="entry-to" type="time" value={to} onChange={(e) => setTo(e.target.value)} required />
          </label>
        )}
      </div>
      <DialogFooter>
        {props.onDelete &&
          (confirmDelete ? (
            <Button type="button" variant="destructive" className="mr-auto" onClick={props.onDelete}>
              Wirklich löschen
            </Button>
          ) : (
            <Button type="button" variant="ghost" className="mr-auto" onClick={() => setConfirmDelete(true)}>
              Löschen
            </Button>
          ))}
        <Button type="button" variant="outline" onClick={props.onCancel}>
          Abbrechen
        </Button>
        <Button type="submit" variant="primary">
          Speichern
        </Button>
      </DialogFooter>
    </form>
  );
}
