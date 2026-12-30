import { useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import { formatBps, formatBytes, formatLevel, formatPercent } from "../lib/format";
import { useDesktop, type WindowLabel } from "../lib/bridge";
import type { PageId } from "../lib/types";

const ITEMS: { page: PageId; icon: string; label: string }[] = [
  { page: "overview", icon: "⌂", label: "Home" },
  { page: "music", icon: "♫", label: "Music" },
  { page: "audio", icon: "◖", label: "Audio" },
  { page: "display", icon: "▣", label: "Display" },
  { page: "performance", icon: "◉", label: "System" },
  { page: "settings", icon: "⚙", label: "Settings" },
];

export function DesktopOverlay({ label }: { label: Extract<WindowLabel, "topbar" | "dock"> }) {
  const desktop = useDesktop();
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const dockRoot = useRef<HTMLDivElement>(null);
  const { ready, tauri, toast, dismissToast } = desktop;
  const widgets = desktop.settings.desktop.widgets;

  useEffect(() => {
    const root = dockRoot.current;
    if (!root || !tauri) return;
    const nodes = Array.from(root.children);
    const send = () => {
      const rects = nodes.map((node) => {
        const { x, y, width, height } = node.getBoundingClientRect();
        return { x, y, width, height };
      });
      api.dockSetHitRects(rects).catch(() => undefined);
    };
    send();
    const observer = new ResizeObserver(send);
    nodes.forEach((node) => observer.observe(node));
    window.addEventListener("resize", send);
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", send);
    };
  }, [ready, tauri, widgets, toast]);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(dismissToast, 6000);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const currentMedia = desktop.media?.sessions.find(
    (session) => session.id === desktop.media?.currentId,
  );
  const cpu = desktop.perf ? formatPercent(desktop.perf.cpuPercent) : "n/a";
  const ram = desktop.perf
    ? `${formatBytes(desktop.perf.ramUsed)} / ${formatBytes(desktop.perf.ramTotal)}`
    : "Waiting for metrics";
  const volume = desktop.audio?.outputVolume;
  const clock = new Date(now).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const date = new Date(now).toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });

  if (!desktop.ready) return <div className={label === "topbar" ? "desktop-topbar booting" : "desktop-dock-window booting"} />;

  if (label === "topbar") {
    return (
      <header className="desktop-topbar">
        <button className="desktop-brand" type="button" onClick={() => void desktop.openMain("overview")} aria-label="Open GLASSCORE">
          <span className="desktop-brand-mark">G</span>
          <span>GLASSCORE</span>
        </button>
        {toast ? (
          <div className="desktop-topbar-media desktop-error" role="alert" title={toast}>
            <span>{toast}</span>
          </div>
        ) : (
          <div className="desktop-topbar-media">
            <span className="desktop-live-dot" />
            <span>{currentMedia?.title || "Desktop"}</span>
            {currentMedia?.artist ? <span className="desktop-muted">· {currentMedia.artist}</span> : null}
          </div>
        )}
        <div className="desktop-topbar-status">
          <span title="CPU usage">CPU {cpu}</span>
          <span title="Output volume">{volume === null || volume === undefined ? "VOL n/a" : `VOL ${formatLevel(volume)}`}</span>
          <span>{date}</span>
          <strong>{clock}</strong>
          <button type="button" className="desktop-control-button" onClick={() => void desktop.openMain("overview")} aria-label="Open Control Center">⌘</button>
        </div>
      </header>
    );
  }

  return (
    <div className="desktop-dock-window" ref={dockRoot}>
      {widgets ? (
        <div className="desktop-widget-strip">
          <div className="desktop-widget">
            <span className="desktop-widget-label">Processor</span>
            <strong>{cpu}</strong>
            <span className="desktop-widget-detail">Live usage</span>
          </div>
          <div className="desktop-widget">
            <span className="desktop-widget-label">Memory</span>
            <strong>{desktop.perf ? formatPercent((desktop.perf.ramUsed / Math.max(1, desktop.perf.ramTotal)) * 100)  : "n/a"}</strong>
            <span className="desktop-widget-detail">{ram}</span>
          </div>
          <div className="desktop-widget">
            <span className="desktop-widget-label">Network</span>
            <strong>↓ {desktop.perf ? formatBps(desktop.perf.netDownBps) : "n/a"}</strong>
            <span className="desktop-widget-detail">↑ {desktop.perf ? formatBps(desktop.perf.netUpBps) : "—"}</span>
          </div>
          <div className="desktop-widget desktop-widget-media">
            <span className="desktop-widget-label">Now Playing</span>
            <strong>{currentMedia?.title || "Nothing playing"}</strong>
            <span className="desktop-widget-detail">{currentMedia?.artist || "Media sessions appear here"}</span>
          </div>
        </div>
      ) : null}
      {toast ? (
        <button type="button" className="desktop-dock desktop-dock-error desktop-error" role="alert" title={toast} onClick={dismissToast}>
          {toast}
        </button>
      ) : (
        <nav className="desktop-dock" aria-label="GLASSCORE Dock">
          {ITEMS.map((item) => (
            <button key={item.page} type="button" className="desktop-dock-item" onClick={() => void desktop.openMain(item.page)} title={item.label}>
              <span className="desktop-dock-icon">{item.icon}</span>
              <span className="desktop-dock-label">{item.label}</span>
            </button>
          ))}
          <span className="desktop-dock-divider" />
          <button type="button" className="desktop-dock-item desktop-dock-close" onClick={() => void desktop.toggleDesktopOverlay()} title="Turn off Desktop Overlay">
            <span className="desktop-dock-icon">×</span>
            <span className="desktop-dock-label">Hide</span>
          </button>
        </nav>
      )}
    </div>
  );
}
