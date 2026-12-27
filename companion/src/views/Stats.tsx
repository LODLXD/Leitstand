import { useCallback, useEffect, useMemo, useState } from "react";
import type { ColumnDef } from "@tanstack/react-table";
import { api, dayStart, hours, overlap, type Calendar, type Project } from "../api";
import { DataTable } from "@/components/ui/data-table";

type Range = "week" | "month" | "year" | "all" | "custom";
const RANGES: { id: Range; label: string }[] = [
  { id: "week", label: "Woche" },
  { id: "month", label: "Monat" },
  { id: "year", label: "Jahr" },
  { id: "all", label: "Gesamt" },
  { id: "custom", label: "Zeitraum" },
];
const MONTHS = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const MONTHS_LONG = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const monday = (d: Date) => addDays(d, -((d.getDay() + 6) % 7));
const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const fromIso = (s: string) => {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
};
const short = (d: Date) => d.toLocaleDateString("de-DE", { day: "numeric", month: "numeric" });
const percent = (part: number, whole: number) => (whole > 0 ? Math.round((part / whole) * 100) : 0);

/** A column of the history chart: one day or one month. */
type Bucket = { label: string; title: string; from: number; to: number };

export default function Stats() {
  const [range, setRange] = useState<Range>("month");
  // Any day inside the period shown; the arrows move it
  const [anchor, setAnchor] = useState(() => new Date());
  const [custom, setCustom] = useState(() => ({ from: iso(addDays(new Date(), -29)), to: iso(new Date()) }));
  const [cal, setCal] = useState<Calendar | null>(null);

  // Period as [start, end) in local days
  const { start, end, title } = useMemo(() => {
    const a = anchor;
    switch (range) {
      case "week": {
        const s = monday(a);
        return { start: s, end: addDays(s, 7), title: `${short(s)} bis ${short(addDays(s, 6))}${s.getFullYear()}` };
      }
      case "month":
        return {
          start: new Date(a.getFullYear(), a.getMonth(), 1),
          end: new Date(a.getFullYear(), a.getMonth() + 1, 1),
          title: `${MONTHS_LONG[a.getMonth()]} ${a.getFullYear()}`,
        };
      case "year":
        return { start: new Date(a.getFullYear(), 0, 1), end: new Date(a.getFullYear() + 1, 0, 1), title: String(a.getFullYear()) };
      case "all":
        return { start: new Date(1970, 0, 1), end: addDays(new Date(), 1), title: "Seit Beginn" };
      case "custom": {
        const s = fromIso(custom.from);
        const e = addDays(fromIso(custom.to), 1);
        return { start: s, end: e, title: `${s.toLocaleDateString("de-DE")} bis ${fromIso(custom.to).toLocaleDateString("de-DE")}` };
      }
    }
  }, [range, anchor, custom]);

  const from = dayStart(start);
  const to = dayStart(end);
  const load = useCallback(async () => setCal(await api.calendar(from, to)), [from, to]);
  useEffect(() => {
    load().catch(() => setCal({ projects: [], entries: [] }));
    const t = setInterval(() => load().catch(() => {}), 10000);
    return () => clearInterval(t);
  }, [load]);

  const move = (step: number) => {
    const a = anchor;
    if (range === "week") setAnchor(addDays(a, step * 7));
    if (range === "month") setAnchor(new Date(a.getFullYear(), a.getMonth() + step, 1));
    if (range === "year") setAnchor(new Date(a.getFullYear() + step, 0, 1));
  };

  const projects = useMemo(() => new Map((cal?.projects ?? []).map((p) => [p.id, p])), [cal]);
  const entries = cal?.entries ?? [];

  // Totals per project, largest first. Colour stays with the project.
  const totals = useMemo(() => {
    const m = new Map<number, number>();
    for (const e of entries) m.set(e.project_id, (m.get(e.project_id) ?? 0) + overlap(e, from, to));
    return [...m.entries()]
      .filter(([, secs]) => secs > 0)
      .map(([id, secs]) => ({ project: projects.get(id) ?? { id, name: "Gelöschtes Projekt", color: "#6b7178" }, secs }))
      .sort((a, b) => b.secs - a.secs);
  }, [entries, projects, from, to]);
  const total = totals.reduce((s, t) => s + t.secs, 0);

  // History columns: days for short periods, months for long ones
  const buckets = useMemo<Bucket[]>(() => {
    const today = new Date();
    const first =
      range !== "all"
        ? start
        : entries.length
          ? new Date(new Date(Math.min(...entries.map((e) => e.start)) * 1000).toDateString())
          : new Date(today.getFullYear(), today.getMonth(), today.getDate());
    const lastDay = addDays(end, -1);
    const days = Math.round((dayStart(end) - dayStart(first)) / 86400);
    const out: Bucket[] = [];
    if (days <= 62) {
      for (let d = first; d < end; d = addDays(d, 1)) {
        const label = range === "week" ? d.toLocaleDateString("de-DE", { weekday: "short" }) : String(d.getDate());
        out.push({ label, title: d.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" }), from: dayStart(d), to: dayStart(addDays(d, 1)) });
      }
    } else {
      for (let m = new Date(first.getFullYear(), first.getMonth(), 1); m <= lastDay; m = new Date(m.getFullYear(), m.getMonth() + 1, 1)) {
        const next = new Date(m.getFullYear(), m.getMonth() + 1, 1);
        const multiYear = first.getFullYear() !== lastDay.getFullYear();
        out.push({
          label: multiYear && m.getMonth() === 0 ? `${MONTHS[0]} ${String(m.getFullYear()).slice(2)}` : MONTHS[m.getMonth()],
          title: `${MONTHS_LONG[m.getMonth()]} ${m.getFullYear()}`,
          from: dayStart(m),
          to: dayStart(next),
        });
      }
    }
    return out;
  }, [range, entries, start, end]);

  const order = totals.map((t) => t.project.id);
  const columns = buckets.map((b) => {
    const parts = order
      .map((id) => ({ id, secs: entries.filter((e) => e.project_id === id).reduce((s, e) => s + overlap(e, b.from, b.to), 0) }))
      .filter((p) => p.secs > 0);
    return { ...b, parts, sum: parts.reduce((s, p) => s + p.secs, 0) };
  });
  const busiest = Math.max(0, ...columns.map((c) => c.sum));
  const activeDays = new Set(entries.flatMap((e) => (overlap(e, from, to) > 0 ? [new Date(Math.max(e.start, from) * 1000).toDateString()] : []))).size;

  return (
    <>
      <header className="page-head">
        <h1>Statistik</h1>
        <div className="segmented" role="group" aria-label="Zeitraum">
          {RANGES.map((r) => (
            <button key={r.id} className={r.id === range ? "seg active" : "seg"} aria-pressed={r.id === range} onClick={() => setRange(r.id)}>
              {r.label}
            </button>
          ))}
        </div>
      </header>

      <div className="period">
        {range === "custom" ? (
          <div className="custom-range">
            <label>
              von <input type="date" value={custom.from} max={custom.to} onChange={(e) => e.target.value && setCustom({ ...custom, from: e.target.value })} />
            </label>
            <label>
              bis <input type="date" value={custom.to} min={custom.from} onChange={(e) => e.target.value && setCustom({ ...custom, to: e.target.value })} />
            </label>
          </div>
        ) : range === "all" ? (
          <strong>{title}</strong>
        ) : (
          <div className="month-nav">
            <button className="ghost" aria-label="Zurück" onClick={() => move(-1)}>
              ‹
            </button>
            <strong>{title}</strong>
            <button className="ghost" aria-label="Weiter" onClick={() => move(1)}>
              ›
            </button>
            <button className="ghost" onClick={() => setAnchor(new Date())}>
              Heute
            </button>
          </div>
        )}
      </div>

      <div className="kpis">
        <Kpi label="Gesamt" value={hours(total)} />
        <Kpi label="Projekte" value={String(totals.length)} />
        <Kpi label="Tage mit Zeit" value={String(activeDays)} />
        <Kpi label="Schnitt pro Tag" value={activeDays ? hours(Math.round(total / activeDays)) : "-"} />
      </div>

      {total === 0 ? (
        <p className="card muted">In diesem Zeitraum gibt es keine Zeiten.</p>
      ) : (
        <>
          <section className="card share">
            <Donut parts={totals} total={total} />
            <RankingTable totals={totals} total={total} />
          </section>

          <section className="card">
            <h2>Verlauf</h2>
            <div className="history" role="img" aria-label={`Zeit pro ${buckets.length > 31 || range === "year" ? "Monat" : "Tag"}, höchster Wert ${hours(busiest)}`}>
              <div className="history-max num muted">{hours(busiest)}</div>
              <div className="history-cols" style={{ gridTemplateColumns: `repeat(${columns.length}, minmax(0, 1fr))` }}>
                {columns.map((c) => (
                  <div
                    key={c.from}
                    className="history-col"
                    title={`${c.title}: ${hours(c.sum)}${c.parts.map((p) => `\n${projects.get(p.id)?.name ?? "?"} ${hours(p.secs)}`).join("")}`}
                  >
                    <div className="history-stack" style={{ height: busiest ? `${(c.sum / busiest) * 100}%` : 0 }}>
                      {c.parts.map((p) => (
                        <span key={p.id} style={{ flexGrow: p.secs, background: projects.get(p.id)?.color }} />
                      ))}
                    </div>
                  </div>
                ))}
              </div>
              <div className="history-labels" style={{ gridTemplateColumns: `repeat(${columns.length}, minmax(0, 1fr))` }}>
                {columns.map((c, i) => (
                  // Every label when there is room, otherwise every fifth
                  <span key={c.from}>{columns.length <= 14 || i % 5 === 0 ? c.label : ""}</span>
                ))}
              </div>
            </div>
          </section>
        </>
      )}
    </>
  );
}

function Kpi({ label, value }: { label: string; value: string }) {
  return (
    <div className="kpi">
      <span className="label">{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

/** Ring of shares. The hovered slice is named in the middle; names and figures sit in the table beside it. */
function Donut({ parts, total }: { parts: { project: Project; secs: number }[]; total: number }) {
  const [hover, setHover] = useState<number | null>(null);
  const r = 70;
  const width = 22;
  const c = 2 * Math.PI * r;
  // 2px of surface between slices, as long as a slice is big enough for it
  const gap = parts.length > 1 ? 2 : 0;
  let offset = 0;
  const shown = parts.find((p) => p.project.id === hover);

  return (
    <figure className="donut" aria-label={`Anteile: ${parts.map((p) => `${p.project.name} ${percent(p.secs, total)} Prozent`).join(", ")}`} role="img">
      <svg viewBox="0 0 180 180" width="180" height="180">
        <circle cx="90" cy="90" r={r} fill="none" stroke="var(--hi)" strokeWidth={width} />
        {parts.map(({ project, secs }) => {
          const len = (secs / total) * c;
          const dash = Math.max(len - gap, 0.5);
          const el = (
            <circle
              key={project.id}
              cx="90"
              cy="90"
              r={r}
              fill="none"
              stroke={project.color}
              strokeWidth={hover === project.id ? width + 6 : width}
              strokeDasharray={`${dash} ${c - dash}`}
              strokeDashoffset={-offset}
              transform="rotate(-90 90 90)"
              opacity={hover === null || hover === project.id ? 1 : 0.35}
              onMouseEnter={() => setHover(project.id)}
              onMouseLeave={() => setHover(null)}
            />
          );
          offset += len;
          return el;
        })}
      </svg>
      <figcaption className="donut-center">
        <strong>{shown ? `${percent(shown.secs, total)} %` : hours(total)}</strong>
        <span className="muted">{shown ? shown.project.name : "gesamt"}</span>
      </figcaption>
    </figure>
  );
}

type TotalRow = { project: Project; secs: number };

function RankingTable({ totals, total }: { totals: TotalRow[]; total: number }) {
  const maxSecs = totals[0]?.secs || 1;
  const columns = useMemo<ColumnDef<TotalRow>[]>(
    () => [
      {
        id: "project",
        accessorFn: (row) => row.project.name,
        header: "Projekt",
        cell: ({ row }) => (
          <span className="flex items-center gap-2 font-medium">
            <span className="swatch" style={{ background: row.original.project.color }} aria-hidden="true" />
            <span>{row.original.project.name}</span>
          </span>
        ),
      },
      {
        id: "bar",
        header: "Anteil",
        enableSorting: false,
        cell: ({ row }) => (
          <div className="h-2 w-28 rounded-full bg-secondary overflow-hidden" aria-hidden="true">
            <div
              className="h-full rounded-full"
              style={{
                width: `${(row.original.secs / maxSecs) * 100}%`,
                background: row.original.project.color,
              }}
            />
          </div>
        ),
      },
      {
        accessorKey: "secs",
        header: "Zeit",
        meta: { right: true },
        cell: ({ row }) => hours(row.original.secs),
      },
      {
        id: "percent",
        accessorFn: (row) => (total ? (row.secs / total) * 100 : 0),
        header: "%",
        meta: { right: true },
        cell: ({ row }) => <span className="muted">{percent(row.original.secs, total)} %</span>,
      },
    ],
    [maxSecs, total],
  );

  return <DataTable columns={columns} data={totals} initialSort={[{ id: "secs", desc: true }]} />;
}
