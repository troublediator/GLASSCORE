import { useEffect } from "react";
import { Slider } from "../components/Slider";
import { useDesktop } from "../lib/bridge";

export function DisplayView() {
  const desktop = useDesktop();

  useEffect(() => {
    if (!desktop.tauri || desktop.brightness) return;
    desktop.refreshBrightness().catch(() => undefined);
  }, [desktop.tauri]);

  const monitors = desktop.brightness?.monitors ?? [];

  return (
    <>
      <header className="page-head">
        <h1>Display</h1>
        <p>Brightness uses DDC/CI when the monitor answers, and the laptop panel API when Windows exposes one.</p>
      </header>
      {desktop.brightness?.detail ? <p className="note">{desktop.brightness.detail}</p> : null}
      {monitors.length === 0 ? <div className="empty">No displays reported yet.</div> : null}
      <div className="stack">
        {monitors.map((monitor) => (
          <article key={monitor.id} className="device">
            <div className="meta">
              <h3>
                {monitor.name || monitor.adapter || "Display"}
                <span className="badge">{monitor.source}</span>
                {!monitor.supported ? <span className="badge">Unsupported</span> : null}
              </h3>
              <p className="note">{monitor.detail}</p>
              {monitor.supported ? (
                <Slider
                  label={`${monitor.name} brightness`}
                  value={monitor.percent ?? 0}
                  display={monitor.percent == null ? "—" : `${monitor.percent}`}
                  onChange={(next) => void desktop.setBrightness(monitor.id, next)}
                />
              ) : null}
            </div>
          </article>
        ))}
      </div>
      <button type="button" className="text-btn" onClick={() => void desktop.refreshBrightness(true)}>
        Check again
      </button>
    </>
  );
}
