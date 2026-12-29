import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronDown, ChevronUp, Pause, Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Slider } from "../components/Slider";
import { api } from "../lib/api";
import { useDesktop } from "../lib/bridge";
import { initialOf } from "../lib/controls";
import { formatPercent } from "../lib/format";
import { isTauri } from "../lib/tauri";

export function Island() {
  const desktop = useDesktop();
  const [expanded, setExpanded] = useState(desktop.settings.island.startExpanded);
  const card = useRef<HTMLDivElement>(null);
  const current =
    desktop.media?.sessions.find((session) => session.id === desktop.media?.currentId) ??
    desktop.media?.sessions[0];
  const outputId = desktop.audio?.defaultOutputId;
  const display = desktop.brightness?.monitors.find((monitor) => monitor.supported);
  const ram = desktop.perf && desktop.perf.ramTotal > 0 ? (desktop.perf.ramUsed / desktop.perf.ramTotal) * 100 : null;

  useEffect(() => {
    setExpanded(desktop.settings.island.startExpanded);
  }, [desktop.settings.island.startExpanded]);

  useEffect(() => {
    desktop.setIslandExpanded(expanded);
  }, [expanded, desktop.tauri]);

  useEffect(() => {
    const node = card.current;
    if (!node) return;
    const send = () => {
      const rect = node.getBoundingClientRect();
      desktop.reportHitRect({ x: rect.x, y: rect.y, width: rect.width, height: rect.height });
    };
    send();
    const observer = new ResizeObserver(send);
    observer.observe(node);
    window.addEventListener("resize", send);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", send);
    };
  }, [expanded, desktop.tauri]);

  const drag = (event: React.PointerEvent) => {
    const target = event.target as HTMLElement;
    if (event.button !== 0 || target.closest("button, input, a")) return;
    if (!isTauri()) return;
    const stop = () => {
      api.islandSetDragging(false).catch(() => undefined);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
    };
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
    api.islandSetDragging(true).catch(() => undefined);
    getCurrentWindow().startDragging().catch(stop);
  };

  return (
    <div className="island-root">
      <section
        ref={card}
        className={expanded ? "island glass expanded" : "island glass"}
        onPointerDown={drag}
        aria-label="GLASSCORE island"
      >
        <div className="island-row">
          {current?.art ? (
            <img className="art small" src={current.art} alt="" />
          ) : (
            <div className="art-fallback small">{initialOf(current?.title, "G")}</div>
          )}
          <div>
            <h2>{current?.title || "GLASSCORE"}</h2>
            <p className="artist">{current?.artist || desktop.media?.detail || "Island"}</p>
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label={current?.status === "playing" ? "Pause" : "Play"}
            disabled={!current || !(current.canPlay || current.canPause)}
            onClick={() => current && void desktop.transport("toggle", current.id)}
          >
            {current?.status === "playing" ? <Pause size={16} /> : <Play size={16} />}
          </button>
          <button type="button" className="icon-btn" aria-label={expanded ? "Collapse" : "Expand"} onClick={() => setExpanded((value) => !value)}>
            {expanded ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
          </button>
        </div>
        {expanded ? (
          <div className="island-extra">
            <Slider
              label="Volume"
              value={desktop.audio?.outputVolume == null ? 0 : Math.round(desktop.audio.outputVolume * 100)}
              disabled={!outputId || desktop.audio?.outputVolume == null}
              display={
                desktop.audio?.outputVolume == null
                  ? "—"
                  : desktop.audio?.outputMuted
                    ? "Muted"
                    : undefined
              }
              onChange={(next) => {
                if (outputId) void desktop.setVolume(outputId, next / 100);
              }}
            />
            {display ? (
              <Slider
                label="Brightness"
                value={display.percent ?? 0}
                onChange={(next) => void desktop.setBrightness(display.id, next)}
              />
            ) : (
              <p className="note">{desktop.brightness?.detail || "Brightness is unavailable on the detected displays."}</p>
            )}
            <div className="mini-meters">
              <span>CPU {desktop.perf ? formatPercent(desktop.perf.cpuPercent) : "—"}</span>
              <span>RAM {ram == null ? "—" : formatPercent(ram)}</span>
            </div>
            <button type="button" className="text-btn" onClick={() => void desktop.hideWindow()}>
              Hide island
            </button>
          </div>
        ) : null}
        {desktop.toast ? (
          <div className="toast island-toast" role="status">
            <span>{desktop.toast}</span>
            <button type="button" className="text-btn" onClick={desktop.dismissToast}>
              Dismiss
            </button>
          </div>
        ) : null}
      </section>
    </div>
  );
}
