import { useEffect, useState } from "react";
import { api, type DeviceSettings, type Overview, type Version, type Versions } from "../api";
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
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";

export default function Settings({ data, run }: { data: Overview; run: Run }) {
  const [device, setDevice] = useState<DeviceSettings | null>(null);
  const [folder, setFolder] = useState("");

  useEffect(() => {
    api.deviceSettings().then(setDevice).catch(() => {});
    api.dataFolder().then(setFolder).catch(() => {});
  }, []);

  // Changes go to the device right away, so sliders give live feedback
  const change = (patch: Partial<DeviceSettings>) => {
    if (!device) return;
    const next = { ...device, ...patch };
    setDevice(next);
    run(() => api.setDeviceSettings(next));
  };

  return (
    <>
      <header className="page-head">
        <h1>Einstellungen</h1>
      </header>

      <Card>
        <CardHeader>
          <CardTitle>Gerät</CardTitle>
        </CardHeader>
        <CardContent>
          <p className="muted small">{data.device ?? "Nicht verbunden. Einstellungen gehen beim nächsten Verbinden ans Gerät."}</p>
          {device && (
            <div className="settings-grid">
              <label htmlFor="display">Display-Helligkeit</label>
              <span className="range">
                <Slider
                  id="display"
                  min={0}
                  max={100}
                  step={5}
                  value={[device.display]}
                  onValueChange={([v]) => change({ display: v })}
                  aria-label="Display-Helligkeit"
                />
                <span className="num">{device.display} %</span>
              </span>
              <label htmlFor="leds">LED-Helligkeit</label>
              <span className="range">
                <Slider
                  id="leds"
                  min={0}
                  max={100}
                  step={5}
                  value={[device.leds]}
                  onValueChange={([v]) => change({ leds: v })}
                  aria-label="LED-Helligkeit"
                />
                <span className="num">{device.leds} %</span>
              </span>
              <label htmlFor="sound">Töne</label>
              <span className="flex items-center gap-2.5">
                <Switch
                  id="sound"
                  checked={device.sound}
                  onCheckedChange={(checked) => change({ sound: checked })}
                />
                <span>Klick und Hinweistöne. Aus heißt ganz still, auch bei kritischen Freigaben.</span>
              </span>
            </div>
          )}
          <p className="muted small">100 % entsprechen 70 % der vollen LED-Leistung. Leuchten viele LEDs hell, dimmt das Gerät alle gleichmäßig, damit USB reicht.</p>
        </CardContent>
      </Card>

      <Pairing data={data} run={run} />

      <Card>
        <CardHeader>
          <CardTitle>Daten</CardTitle>
        </CardHeader>
        <CardContent>
          <p className="muted small">Alles bleibt auf diesem Mac, ohne Konto und ohne Cloud. Ein Backup ist eine Kopie dieses Ordners:</p>
          <code className="path">{folder}</code>
        </CardContent>
      </Card>

      <VersionHistory data={data} />
    </>
  );
}

const LOGS = [
  { id: "app", label: "Mac-App" },
  { id: "firmware", label: "Firmware" },
] as const;

// What changed in each version, from the changelogs built into the app
function VersionHistory({ data }: { data: Overview }) {
  const [versions, setVersions] = useState<Versions | null>(null);
  const [log, setLog] = useState<"app" | "firmware">("app");

  useEffect(() => {
    api.versions().then(setVersions).catch(() => {});
  }, []);
  if (!versions) return null;
  const list = log === "app" ? versions.app_log : versions.firmware_log;

  return (
    <section className="card">
      <h2>Versionen</h2>
      <div className="settings-grid">
        <span>Mac-App</span>
        <span>{versions.app}</span>
        <span>Gerät</span>
        <span>{data.device ?? "nicht verbunden"}</span>
      </div>
      <div className="segmented" role="group" aria-label="Versionsverlauf">
        {LOGS.map((l) => (
          <button key={l.id} className={l.id === log ? "seg active" : "seg"} aria-pressed={l.id === log} onClick={() => setLog(l.id)}>
            {l.label}
          </button>
        ))}
      </div>
      <div className="versions">
        {list.map((v, i) => (
          // The newest version is open, older ones on request
          <details key={`${log}-${v.version}`} className="archive" open={i === 0}>
            <summary>
              <strong>{v.version}</strong>
              {v.date && <span className="muted"> · {formatDate(v.date)}</span>}
            </summary>
            <VersionBody version={v} />
          </details>
        ))}
      </div>
    </section>
  );
}

function VersionBody({ version }: { version: Version }) {
  return (
    <>
      {version.sections.map((s) => (
        <div key={s.title}>
          <h3 className="small">{s.title}</h3>
          <ul className="small">
            {s.items.map((item, i) => (
              <li key={i}>{withCode(item)}</li>
            ))}
          </ul>
        </div>
      ))}
    </>
  );
}

// `text` in backticks shows as code, like in the changelog
const withCode = (text: string) => text.split("`").map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part));

// "2026-12-04" → "4.12.2026"
const formatDate = (iso: string) => {
  const [y, m, d] = iso.split("-").map(Number);
  return y && m && d ? `${d}.${m}.${y}` : iso;
};

// Pairing (docs/SECURITY.md): only a paired device can approve Claude Code
// requests, because its key presses are signed.
function Pairing({ data, run }: { data: Overview; run: Run }) {
  const { paired, device_paired, code, loading } = data.pairing;
  const connected = data.device !== null;
  let status: string;
  // A running pairing comes first: its code is what the user compares now
  if (code) status = "Wartet auf das Gerät.";
  else if (loading)
    status =
      "Wartet auf den Schlüsselbund. Nach einem Update fragt macOS, ob Leitstand den Schlüssel lesen darf: mit dem Mac-Passwort erlauben. Bis dahin gibt das Gerät nichts frei.";
  else if (paired && device_paired) status = "Gekoppelt. Das Gerät signiert jeden Tastendruck.";
  else if (paired && connected) status = "Dieser Mac ist gekoppelt, das Gerät nicht mehr. Bitte neu koppeln.";
  else if (paired) status = "Gekoppelt.";
  else status = "Nicht gekoppelt. Das Gerät kann Freigaben nur ablehnen.";

  return (
    <section className="card">
      <h2>Kopplung</h2>
      <p className="muted small">{status}</p>
      {code ? (
        <>
          <p className="pair-code">{code}</p>
          <p className="muted small">
            Steht am Leitstand derselbe Code? Dann <strong>Bestätigen und Abbrechen 3 Sekunden gleichzeitig halten</strong>. Bei
            einem anderen Code nichts drücken: Die Anfrage verfällt nach einer Minute.
          </p>
        </>
      ) : (
        <div className="flex items-center gap-2 my-2">
          <Button variant="outline" disabled={!connected} onClick={() => run(() => api.startPairing())}>
            {paired ? "Neu koppeln" : "Leitstand koppeln"}
          </Button>
          {paired && (
            <AlertDialog>
              <AlertDialogTrigger asChild>
                <Button variant="destructive">Entkoppeln</Button>
              </AlertDialogTrigger>
              <AlertDialogContent>
                <AlertDialogHeader>
                  <AlertDialogTitle>Kopplung aufheben?</AlertDialogTitle>
                  <AlertDialogDescription>
                    Kopplung auf diesem Mac aufheben? Das Gerät gibt dann nichts mehr frei, bis ihr es neu koppelt.
                  </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                  <AlertDialogCancel>Abbrechen</AlertDialogCancel>
                  <AlertDialogAction onClick={() => run(() => api.unpair())}>Entkoppeln</AlertDialogAction>
                </AlertDialogFooter>
              </AlertDialogContent>
            </AlertDialog>
          )}
        </div>
      )}
      <p className="muted small">
        Gekoppelt gibt das Gerät Alltägliches im Projekt frei: Dateien lesen und ändern, Commits, Tests und Builds. Push, Merges,
        sudo, ssh und Dateien außerhalb des Projekts bleiben am Mac. Der Schlüssel liegt im Schlüsselbund dieses Macs und im Gerät.
      </p>
    </section>
  );
}
