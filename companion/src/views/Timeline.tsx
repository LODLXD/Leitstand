import { hhmm, hours, type Entry, type Project } from "../api";

const DAY = 24 * 3600;

/** One calendar day from 0 to 24 o'clock with a block per entry. */
export default function Timeline(props: {
  /** local midnight of the day, unix seconds */
  day: number;
  entries: Entry[];
  projects: Map<number, Project>;
  onSelect?: (entry: Entry) => void;
}) {
  const { day, entries, projects, onSelect } = props;
  const end = day + DAY;
  const pct = (t: number) => ((Math.min(Math.max(t, day), end) - day) / DAY) * 100;

  return (
    <div className="timeline">
      <ul className="timeline-track" aria-label="Zeitstrahl des Tages">
        {entries.map((x) => {
          const p = projects.get(x.project_id);
          const l = pct(x.start);
          const w = pct(x.end) - l;
          const label = `${p?.name ?? "Gelöschtes Projekt"}, ${hhmm(x.start)} bis ${x.running ? "jetzt" : hhmm(x.end)}, ${hours(x.end - x.start)}`;
          const style = { left: `${l}%`, width: `max(${w}%, 4px)`, background: p?.color ?? "var(--muted)" };
          const cls = x.running ? "block running" : "block";
          return (
            <li key={x.id} className="block-slot">
              {onSelect ? (
                <button className={cls} style={style} title={label} aria-label={`${label}. Bearbeiten`} onClick={() => onSelect(x)} />
              ) : (
                <span className={cls} style={style} title={label} role="img" aria-label={label} />
              )}
            </li>
          );
        })}
      </ul>
      {/* Every second hour, 25 labels would crowd the scale */}
      <div className="timeline-scale" aria-hidden="true">
        {Array.from({ length: 13 }, (_, i) => i * 2).map((h) => (
          <span key={h} style={{ left: `${(h / 24) * 100}%` }}>
            {h}
          </span>
        ))}
      </div>
    </div>
  );
}
