import { useEffect, useState } from "react";
import { api, LED_COLORS, type AgentState, type AssistStatus, type Colors, type Overview } from "../api";
import type { Run } from "../App";
import { ColorPicker } from "./Projects";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";

type Bottom = "confirm" | "pause" | "cancel" | "model";
// Left to right as on the device (docs/FIRMWARE.md, section 3)
const BOTTOM: { key: Bottom; label: string; short: string; long: string }[] = [
  { key: "confirm", label: "Bestätigen", short: "Claude-Freigabe erteilen (gekoppelt), sonst Änderungen annehmen", long: "" },
  { key: "pause", label: "Pausieren", short: "Timer stoppen oder starten", long: "" },
  { key: "cancel", label: "Abbrechen", short: "Freigabe ablehnen, sonst Änderungen verwerfen", long: "Gemini stoppen" },
  { key: "model", label: "Modell", short: "neuer Claude-Chat im Projektfenster", long: "neues leeres VS-Code-Fenster (Default-Profil)" },
];

const STATE_TEXT: Record<AgentState, string> = { working: "arbeitet", done: "fertig", needs_me: "wartet auf dich" };

/** The keys of the device as they sit on it: what each does, its colour. */
export default function Keys({ data, run }: { data: Overview; run: Run }) {
  // Edited locally, saved on each change, so pickers stay responsive
  const [colors, setColors] = useState<Colors>(data.colors);
  useEffect(() => setColors(data.colors), [data.colors]);
  const save = (next: Colors) => {
    setColors(next);
    run(() => api.setColors(next));
  };
  const [assist, setAssist] = useState<AssistStatus | null>(null);
  const loadAssist = () => api.assistStatus().then(setAssist, () => setAssist(null));
  useEffect(() => {
    loadAssist();
    // Windows connect and leave while the view is open
    const t = setInterval(loadAssist, 3000);
    return () => clearInterval(t);
  }, []);
  const project = (id: number | null) => data.projects.find((p) => p.id === id) ?? null;
  const active = project(data.active);

  // Same as agent_label in core/src/assist.rs: the chat tab, else the folder
  const agentLabel = (a: { title: string; workspace: string }) => {
    const parts = a.title.split(" \u2014 ").map((p) => p.trim().replace(/^\u25cf\s*/, ""));
    return parts.length > 1 && parts[0] ? parts[0] : a.workspace;
  };

  const agent = (n: number) => {
    const a = data.agents[n - 1];
    return (
      <div className="keycap" key={`a${n}`} style={{ "--key": colors.agents[n - 1] } as React.CSSProperties}>
        <div className="keycap-head">
          <span className="keycap-name">A{n}</span>
          <span className={a ? "keycap-what" : "keycap-what muted"} title={a?.title}>
            {a ? agentLabel(a) : "kein Fenster"}
          </span>
          {a && data.states[n - 1] && (
            <Badge
              variant={
                data.states[n - 1] === "needs_me"
                  ? "destructive"
                  : data.states[n - 1] === "working"
                    ? "accent"
                    : "default"
              }
            >
              {STATE_TEXT[data.states[n - 1]!]}
            </Badge>
          )}
        </div>
        <ColorPicker
          palette={LED_COLORS}
          value={colors.agents[n - 1]}
          onChange={(c) => save({ ...colors, agents: colors.agents.map((x, i) => (i === n - 1 ? c : x)) })}
        />
        {a && (
          <div className="keycap-actions">
            <Button variant="ghost" size="sm" onClick={() => run(() => api.focusAgent(n))}>
              Fenster zeigen
            </Button>
            <Button variant="ghost" size="sm" onClick={() => run(() => api.clearAgent(n))} aria-label={`Fenster von A${n} lösen`}>
              Lösen
            </Button>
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
          {p && p.id === data.active && <Badge variant="accent">aktiv</Badge>}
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

      <Card>
        <CardHeader>
          <CardTitle>Belegung</CardTitle>
        </CardHeader>
        <CardContent>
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
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>VS Code, Claude und Gemini</CardTitle>
        </CardHeader>
        <CardContent>
        <dl className="key-help">
          <dt>Erweiterung</dt>
          <dd>
            {assist && assist.windows > 0
              ? `Verbunden mit ${assist.windows} VS-Code-${assist.windows === 1 ? "Fenster" : "Fenstern"}.`
              : "Kein VS-Code-Fenster verbunden."}{" "}
            Mit der Leitstand-Erweiterung holen die Agent-Tasten den Tab direkt nach vorn, ohne Suche. Bestätigen und Abbrechen wirken im
            vorderen Fenster.
          </dd>
          <dt>Claude Code</dt>
          <dd>
            <span className="inline-flex items-center gap-2">
              <span>{assist?.hooks ? "Verbunden: die Agent-Tasten zeigen, was Claude macht." : "Nicht verbunden."}</span>
              <Button variant="ghost" size="sm" onClick={() => run(() => api.setClaudeHooks(!assist?.hooks).then(loadAssist))}>
                {assist?.hooks ? "Trennen" : "Verbinden"}
              </Button>
            </span>
          </dd>
          <dt>Freigaben</dt>
          <dd>
            <label className="flex items-start gap-2.5 cursor-pointer">
              <Switch checked={data.approvals} onCheckedChange={(checked) => run(() => api.setApprovals(checked))} className="mt-0.5" />
              <span>
                Fragt Claude nach einer Erlaubnis, steht sie unten am Display und das Gerät piept. Abbrechen lehnt ab. Bestätigen
                erlaubt nur, wenn das Gerät gekoppelt ist (Einstellungen) und es um Alltägliches im Projekt geht. Steht „! Mac“ am
                Display, geht erlauben nur im Dialog in VS Code.
              </span>
            </label>
          </dd>
        </dl>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>So funktionieren die Tasten</CardTitle>
        </CardHeader>
        <CardContent>
        <dl className="key-help">
          <dt>P1 bis P6</dt>
          <dd>
            Kurz: zu diesem Projekt wechseln, sein Timer startet, seine Fenster kommen nach vorn (ohne Tabs umzuschalten). Beim aktiven Projekt: Timer
            stoppen oder starten. Lang auf einer freien Taste: das Fenster, das gerade vorne ist (jede App), wird ein neues Projekt. Lang
            auf einer belegten Taste: Auswahl am Display mit dem Rad: vorderes Fenster dazu, Projekt beenden, beenden und Programme
            schließen.
          </dd>
          <dt>A1 bis A4</dt>
          <dd>
            Lang auf einem freien Agent: das Fenster, das gerade vorne ist, gehört ab jetzt zu ihm, zum Beispiel das mit der
            Claude-Sitzung, ein Gemini-Terminal oder ein Tab. Lang auf einem belegten: entkoppeln. Kurz: sein Fenster und Tab nach vorn
            holen, auch von einem anderen Schreibtisch. Jedes Projekt hat eigene Agents. Leuchtet nur mit Fenster: hell, solange Claude
            arbeitet, gedimmt wenn fertig, pulsierend wenn Claude auf dich wartet.
          </dd>
          <dt>Drehrad</dt>
          <dd>Drehen: Projektliste. Drücken: Timer stoppen oder starten. Lang: dieses Fenster öffnen.</dd>
        </dl>
        <p className="muted small">
          Zuordnungen bleiben gespeichert, auch über Nacht und nach einem Neustart, bis du sie lang drückend löst. In VS Code merkt
          sich ein Agent seinen Tab, die Leitstand-Erweiterung findet ihn wieder, auch wenn Claude den Namen kürzt. Andere Apps erkennt
          die App am Fenstertitel; ändert er sich ganz, neu zuweisen. Fenster nach vorn holen braucht einmal die Bedienungshilfen
          (Systemeinstellungen, Datenschutz und Sicherheit, Bedienungshilfen). Projekte übernehmen die Farbe ihres VS-Code-Profils.
          Satte Farben wie #00ff00 sehen auf den LEDs am besten aus.
        </p>
        </CardContent>
      </Card>
    </>
  );
}
