export type ThemeName = "dark" | "light" | "pure" | "midnight" | "system";

export type PageId =
  | "overview"
  | "music"
  | "audio"
  | "display"
  | "performance"
  | "notifications"
  | "settings";

export interface Settings {
  version: number;
  theme: ThemeName;
  appearance: {
    opacity: number;
    reducedMotion: boolean;
  };
  general: {
    startWithWindows: boolean;
    startMinimized: boolean;
  };
  island: {
    enabled: boolean;
    startExpanded: boolean;
    clickThrough: boolean;
    x: number | null;
    y: number | null;
  };
  desktop: {
    enabled: boolean;
    topbar: boolean;
    dock: boolean;
    widgets: boolean;
  };
  audio: {
    showSystemSounds: boolean;
  };
  performance: {
    activeMs: number;
    compactMs: number;
    showProcesses: boolean;
  };
  notifications: {
    enabled: boolean;
  };
  shortcuts: {
    toggleIsland: string;
    openCenter: string;
  };
}

export interface AudioDevice {
  id: string;
  name: string;
  flow: "render" | "capture" | string;
  state: string;
  isDefault: boolean;
  volume: number | null;
  muted: boolean | null;
}

export interface AudioSession {
  id: string;
  name: string;
  volume: number;
  muted: boolean;
  pid: number;
  system: boolean;
}

export interface AudioSnapshot {
  outputVolume: number | null;
  outputMuted: boolean | null;
  inputVolume: number | null;
  inputMuted: boolean | null;
  defaultOutputId: string | null;
  defaultInputId: string | null;
  devices: AudioDevice[];
  sessions: AudioSession[];
  detail: string;
}

export interface AudioPeaks {
  output: number | null;
  input: number | null;
  detail: string;
}

export interface MediaSessionInfo {
  id: string;
  app: string;
  title: string;
  artist: string;
  album: string;
  status: string;
  positionMs: number;
  durationMs: number;
  canPlay: boolean;
  canPause: boolean;
  canNext: boolean;
  canPrevious: boolean;
  canSeek: boolean;
  art: string | null;
}

export interface MediaSnapshot {
  sessions: MediaSessionInfo[];
  currentId: string | null;
  detail: string;
}

export interface MonitorInfo {
  id: string;
  name: string;
  adapter: string;
  source: string;
  supported: boolean;
  percent: number | null;
  min: number | null;
  max: number | null;
  detail: string;
}

export interface BrightnessReport {
  monitors: MonitorInfo[];
  detail: string;
}

export interface TempReading {
  name: string;
  celsius: number;
  source: string;
}

export interface ProcUsage {
  name: string;
  cpuPercent: number;
  memory: number;
}

export interface PerfSample {
  cpuPercent: number;
  ramUsed: number;
  ramTotal: number;
  gpuPercent: number | null;
  gpuDetail: string;
  netDownBps: number;
  netUpBps: number;
  temperatures: TempReading[];
  tempsDetail: string;
  tempsChecked: boolean;
  processes: ProcUsage[];
  sampledAtMs: number;
}

export interface AppEvent {
  id: number;
  atMs: number;
  level: string;
  title: string;
  body: string;
}

export interface AboutInfo {
  version: string;
  name: string;
  os: string;
  arch: string;
  configDir: string;
  logPath: string;
  repo: string;
}

export interface ShellVisibility {
  mainVisible: boolean;
  islandVisible: boolean;
  islandExpanded: boolean;
  performanceOpen: boolean;
}

export interface VolumeEvent {
  volume: number | null;
  muted: boolean | null;
}

export interface UiReady {
  showMain: boolean;
  showIsland: boolean;
  showTopbar: boolean;
  showDock: boolean;
}

export interface HitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const PAGES: PageId[] = [
  "overview",
  "music",
  "audio",
  "display",
  "performance",
  "notifications",
  "settings",
];

export function isPage(value: string): value is PageId {
  return (PAGES as string[]).includes(value);
}
