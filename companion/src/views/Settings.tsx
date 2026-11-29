import { useEffect, useState } from "react";
import { api, type DeviceSettings, type Overview } from "../api";
import type { Run } from "../App";

export default function Settings({ data, run }: { data: Overview; run: Run }) {
  const [device, setDevice] = useState<DeviceSettings | null>(null);
  const [models, setModels] = useState<string[]>([]);
  const [folder, setFolder] = useState("");

  useEffect(() => {
    api.deviceSettings().then(setDevice).catch(() => {});
    api.models().then(setModels).catch(() => {});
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

      <section className="card">
        <h2>Modell</h2>
        <p className="muted small">Steht auf dem Gerät links unten und lässt sich dort mit der Modell-Taste wechseln.</p>
        <select id="model" aria-label="Modell" value={data.model} onChange={(e) => run(() => api.setModel(models.indexOf(e.target.value)))}>
          {models.map((m) => (
            <option key={m}>{m}</option>
          ))}
        </select>
      </section>

      <section className="card">
        <h2>Daten</h2>
        <p className="muted small">Alles bleibt auf diesem Mac, ohne Konto und ohne Cloud. Ein Backup ist eine Kopie dieses Ordners:</p>
        <code className="path">{folder}</code>
      </section>
    </>
  );
}
