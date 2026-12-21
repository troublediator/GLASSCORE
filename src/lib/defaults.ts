import type { Settings } from "./types";

export const defaultSettings: Settings = {
  version: 1,
  theme: "dark",
  appearance: { opacity: 0.72, reducedMotion: false },
  general: { startWithWindows: false, startMinimized: false },
  island: {
    enabled: true,
    startExpanded: false,
    clickThrough: true,
    x: null,
    y: null,
  },
  audio: { showSystemSounds: false },
  performance: { activeMs: 1000, compactMs: 2000, showProcesses: true },
  notifications: { enabled: true },
  shortcuts: { toggleIsland: "Ctrl+Alt+G", openCenter: "Ctrl+Alt+Shift+C" },
};

export const REPO_URL = "https://github.com/troublediator/GLASSCORE";
