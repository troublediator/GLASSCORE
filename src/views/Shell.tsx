import { AnimatePresence, motion } from "motion/react";
import {
  Activity,
  AudioLines,
  Bell,
  LayoutDashboard,
  Minus,
  Music2,
  Settings,
  SunMedium,
  X,
} from "lucide-react";
import { useDesktop } from "../lib/bridge";
import type { PageId } from "../lib/types";
import { AudioView } from "./AudioView";
import { DisplayView } from "./DisplayView";
import { NotificationsView } from "./NotificationsView";
import { Overview } from "./Overview";
import { PerformanceView } from "./PerformanceView";
import { SettingsView } from "./SettingsView";
import { MusicView } from "./MusicView";

const NAV: { id: PageId; label: string; icon: typeof LayoutDashboard }[] = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "music", label: "Music", icon: Music2 },
  { id: "audio", label: "Audio", icon: AudioLines },
  { id: "display", label: "Display", icon: SunMedium },
  { id: "performance", label: "Performance", icon: Activity },
  { id: "notifications", label: "Notifications", icon: Bell },
  { id: "settings", label: "Settings", icon: Settings },
];

export function Shell() {
  const desktop = useDesktop();
  const reduced = desktop.settings.appearance.reducedMotion;
  const page = {
    overview: <Overview />,
    music: <MusicView />,
    audio: <AudioView />,
    display: <DisplayView />,
    performance: <PerformanceView />,
    notifications: <NotificationsView />,
    settings: <SettingsView />,
  }[desktop.page];

  return (
    <div className="shell">
      <div className="panel glass">
        <header className="topbar">
          <div className="brand">
            <i className="core-dot" aria-hidden />
            GLASSCORE
          </div>
          <div className="drag" data-tauri-drag-region />
          <div className="win-actions">
            <button type="button" className="icon-btn" aria-label="Minimize" onClick={() => void desktop.minimize()}>
              <Minus size={16} />
            </button>
            <button type="button" className="icon-btn" aria-label="Close to tray" onClick={() => void desktop.hideWindow()}>
              <X size={16} />
            </button>
          </div>
        </header>
        <div className="frame">
          <nav className="rail" aria-label="Sections">
            {NAV.map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  type="button"
                  className="nav-btn"
                  aria-current={desktop.page === item.id ? "page" : undefined}
                  onClick={() => desktop.setPage(item.id)}
                >
                  <Icon size={16} />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>
          <main className="stage">
            {desktop.banner ? (
              <div className="banner" role="status">
                {desktop.banner}
              </div>
            ) : null}
            <AnimatePresence mode="wait">
              <motion.div
                key={desktop.page}
                className="stage-inner"
                initial={{ opacity: 0, y: reduced ? 0 : 8 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: reduced ? 0 : -6 }}
                transition={{ duration: reduced ? 0 : 0.18, ease: "easeOut" }}
              >
                {page}
              </motion.div>
            </AnimatePresence>
            {desktop.toast ? (
              <div className="toast" role="status">
                <span>{desktop.toast}</span>
                <button type="button" className="text-btn" onClick={desktop.dismissToast}>
                  Dismiss
                </button>
              </div>
            ) : null}
          </main>
        </div>
      </div>
    </div>
  );
}
