import { useEffect, useState } from "react";
import { api, type DeviceSettings, type Overview } from "../api";
import type { Run } from "../App";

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

      <section className="card">
        <h2>Gerät</h2>
        <p className="muted small">{data.device ?? "Nicht verbunden. Einstellungen gehen beim nächsten Verbinden ans Gerät."}</p>
        {device && (
          <div className="settings-grid">
            <label htmlFor="display">Display-Helligkeit</label>
            <span className="range">
              <input id="display" type="range" min={0} max={100} step={5} value={device.display} onChange={(e) => change({ display: Number(e.target.value) })} />
              <span className="num">{device.display} %</span>
            </span>
            <label htmlFor="leds">LED-Helligkeit</label>
            <span className="range">
              <input id="leds" type="range" min={0} max={100} step={5} value={device.leds} onChange={(e) => change({ leds: Number(e.target.value) })} />
              <span className="num">{device.leds} %</span>
            </span>
            <label htmlFor="sound">Töne</label>
            <span>
              <input id="sound" type="checkbox" checked={device.sound} onChange={(e) => change({ sound: e.target.checked })} /> Klick und
              Hinweistöne. Aus heißt ganz still, auch bei kritischen Freigaben.
            </span>
          </div>
        )}
        <p className="muted small">100 % entsprechen 70 % der vollen LED-Leistung. Leuchten viele LEDs hell, dimmt das Gerät alle gleichmäßig, damit USB reicht.</p>
      </section>

      <Pairing data={data} run={run} />

      <section className="card">
        <h2>Daten</h2>
        <p className="muted small">Alles bleibt auf diesem Mac, ohne Konto und ohne Cloud. Ein Backup ist eine Kopie dieses Ordners:</p>
        <code className="path">{folder}</code>
      </section>
    </>
  );
}

// Pairing (docs/SECURITY.md): only a paired device can approve Claude Code
// requests, because its key presses are signed.
function Pairing({ data, run }: { data: Overview; run: Run }) {
  const { paired, device_paired, code } = data.pairing;
  const connected = data.device !== null;
  let status: string;
  if (code) status = "Wartet auf das Gerät.";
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
        <p>
          <button className="ghost" disabled={!connected} onClick={() => run(() => api.startPairing())}>
            {paired ? "Neu koppeln" : "Leitstand koppeln"}
          </button>{" "}
          {paired && (
            <button
              className="ghost"
              onClick={() => {
                if (confirm("Kopplung auf diesem Mac aufheben? Das Gerät gibt dann nichts mehr frei.")) run(() => api.unpair());
              }}
            >
              Entkoppeln
            </button>
          )}
        </p>
      )}
      <p className="muted small">
        Gekoppelt gibt das Gerät Alltägliches im Projekt frei: Dateien lesen und ändern, Commits, Tests und Builds. Push, Merges,
        sudo, ssh und Dateien außerhalb des Projekts bleiben am Mac. Der Schlüssel liegt im Schlüsselbund dieses Macs und im Gerät.
      </p>
    </section>
  );
}
