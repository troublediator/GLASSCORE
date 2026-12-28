import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { api } from "./api";
import { appendSample } from "./history";
import { mergeMediaSnapshot } from "./mediaState";
import { defaultSettings } from "./defaults";
import { applyAppearance } from "./theme";
import { explain, isTauri } from "./tauri";
import type {
  AboutInfo,
  AppEvent,
  AudioSnapshot,
  BrightnessReport,
  MediaSnapshot,
  PageId,
  PerfSample,
  Settings,
  ShellVisibility,
  VolumeEvent,
} from "./types";
import { isPage } from "./types";

export type WindowLabel = "main" | "island" | "browser" | "topbar" | "dock";

interface DesktopContextValue {
  label: WindowLabel;
  tauri: boolean;
  ready: boolean;
  banner: string | null;
  toast: string | null;
  dismissToast: () => void;
  settings: Settings;
  audio: AudioSnapshot | null;
  media: MediaSnapshot | null;
  perf: PerfSample | null;
  history: PerfSample[];
  brightness: BrightnessReport | null;
  events: AppEvent[];
  about: AboutInfo | null;
  page: PageId;
  setPage: (page: PageId) => void;
  mainVisible: boolean;
  saveSettings: (settings: Settings) => Promise<Settings>;
  refreshAudio: () => Promise<void>;
  refreshMedia: () => Promise<void>;
  refreshBrightness: (recheck?: boolean) => Promise<void>;
  setVolume: (deviceId: string, volume: number) => Promise<void>;
  setMuted: (deviceId: string, muted: boolean) => Promise<void>;
  setSessionVolume: (sessionId: string, volume: number) => Promise<void>;
  setSessionMuted: (sessionId: string, muted: boolean) => Promise<void>;
  transport: (command: string, sessionId?: string) => Promise<void>;
  seek: (sessionId: string, positionMs: number) => Promise<void>;
  selectSession: (sessionId: string) => Promise<void>;
  setBrightness: (monitorId: string, percent: number) => Promise<void>;
  toggleIsland: () => Promise<void>;
  resetIsland: () => Promise<void>;
  openSystem: (target: "sound" | "display" | "volumeMixer" | "taskManager") => Promise<void>;
  openMain: (page: PageId) => Promise<void>;
  toggleDesktopOverlay: () => Promise<boolean>;
  lock: () => Promise<void>;
  minimize: () => Promise<void>;
  hideWindow: () => Promise<void>;
  restart: () => Promise<void>;
  quit: () => Promise<void>;
  clearEvents: () => Promise<void>;
  reportHitRect: (rect: { x: number; y: number; width: number; height: number }) => void;
  setIslandExpanded: (expanded: boolean) => void;
}

const DesktopContext = createContext<DesktopContextValue | null>(null);

async function retryStartup<T>(operation: () => Promise<T>, attempts = 10, delayMs = 250): Promise<T> {
  let lastError: unknown;
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    try {
      return await operation();
    } catch (error) {
      lastError = error;
      if (attempt + 1 < attempts) {
        await new Promise((resolve) => window.setTimeout(resolve, delayMs));
      }
    }
  }
  throw lastError;
}

export function DesktopProvider({ label, children }: { label: WindowLabel; children: ReactNode }) {
  const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [audio, setAudio] = useState<AudioSnapshot | null>(null);
  const [media, setMedia] = useState<MediaSnapshot | null>(null);
  const [perf, setPerf] = useState<PerfSample | null>(null);
  const [history, setHistory] = useState<PerfSample[]>([]);
  const [brightness, setBrightness] = useState<BrightnessReport | null>(null);
  const [events, setEvents] = useState<AppEvent[]>([]);
  const [about, setAbout] = useState<AboutInfo | null>(null);
  const [page, setPage] = useState<PageId>("overview");
  const [banner, setBanner] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [ready, setReady] = useState(false);
  const [tauri, setTauri] = useState(false);
  const [mainVisible, setMainVisible] = useState(false);

  useEffect(() => {
    document.documentElement.dataset.window = label;
  }, [label]);

  useEffect(() => {
    applyAppearance(settings.theme, settings.appearance.reducedMotion, settings.appearance.opacity);
    const theme = window.matchMedia("(prefers-color-scheme: dark)");
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const onChange = () =>
      applyAppearance(settings.theme, settings.appearance.reducedMotion, settings.appearance.opacity);
    theme.addEventListener("change", onChange);
    motion.addEventListener("change", onChange);
    return () => {
      theme.removeEventListener("change", onChange);
      motion.removeEventListener("change", onChange);
    };
  }, [settings.theme, settings.appearance.reducedMotion, settings.appearance.opacity]);

  useEffect(() => {
    const unlisten: UnlistenFn[] = [];
    let cancel = false;
    (async () => {
      if (!isTauri()) {
        setBanner(
          "This window has no Windows desktop bridge. Volume, media, brightness, and performance read live data when GLASSCORE is running as the desktop app.",
        );
        setReady(true);
        return;
      }
      setTauri(true);
      try {
        const loaded = await retryStartup(() => api.settingsGet());
        if (cancel) return;
        setSettings(loaded);
        applyAppearance(loaded.theme, loaded.appearance.reducedMotion, loaded.appearance.opacity);
        const ui = await retryStartup(() => api.uiReady());
        if (cancel) return;
        setMainVisible(ui.showMain);
        setReady(true);
        const [snap, playing, notes, info] = await Promise.all([
          api.audioSnapshot().catch(() => null),
          api.mediaSnapshot().catch(() => null),
          api.notificationsList().catch(() => [] as AppEvent[]),
          api.aboutInfo().catch(() => null),
        ]);
        if (cancel) return;
        setAudio(snap);
        setMedia(playing);
        setEvents(notes);
        setAbout(info);
        api.brightnessList().then(setBrightness).catch((error: unknown) => {
          setBrightness({ monitors: [], detail: explain(error) });
        });
        unlisten.push(
          await listen<PerfSample>("metrics", (event) => {
            setPerf(event.payload);
            setHistory((current) => appendSample(current, event.payload));
          }),
        );
        unlisten.push(
          await listen<VolumeEvent>("volume", (event) => {
            setAudio((current) =>
              current
                ? { ...current, outputVolume: event.payload.volume, outputMuted: event.payload.muted }
                : current,
            );
          }),
        );
        unlisten.push(
          await listen<MediaSnapshot>("media", (event) => {
            setMedia((current) => mergeMediaSnapshot(current, event.payload));
          }),
        );
        unlisten.push(await listen<AppEvent[]>("notifications", (event) => setEvents(event.payload)));
        unlisten.push(
          await listen<Settings>("settings-updated", (event) => {
            setSettings(event.payload);
            applyAppearance(
              event.payload.theme,
              event.payload.appearance.reducedMotion,
              event.payload.appearance.opacity,
            );
          }),
        );
        unlisten.push(
          await listen<ShellVisibility>("shell-visibility", (event) => {
            setMainVisible(event.payload.mainVisible);
          }),
        );
        unlisten.push(
          await listen<string>("navigate", (event) => {
            if (label === "main" && isPage(event.payload)) setPage(event.payload);
          }),
        );
        unlisten.push(await listen<string>("toast", (event) => setToast(event.payload)));
      } catch (error) {
        setBanner(explain(error));
        setReady(true);
      }
    })();
    return () => {
      cancel = true;
      unlisten.forEach((stop) => stop());
    };
  }, [label]);

  useEffect(() => {
    if (!tauri || label !== "main") return;
    api.setViewFlags({ performanceOpen: page === "performance" }).catch(() => undefined);
  }, [page, tauri, label]);

  useEffect(() => {
    if (!tauri || label !== "main" || !mainVisible) return;
    const timer = window.setInterval(() => {
      api.audioSnapshot().then(setAudio).catch(() => undefined);
    }, 4000);
    return () => window.clearInterval(timer);
  }, [tauri, label, mainVisible]);

  const fail = (error: unknown) => setToast(explain(error));

  const value = useMemo<DesktopContextValue>(() => {
    const refreshAudio = async () => {
      const snap = await api.audioSnapshot();
      setAudio(snap);
    };
    const refreshMedia = async () => setMedia(await api.mediaSnapshot());
    const refreshBrightness = async (recheck = false) =>
      setBrightness(await (recheck ? api.brightnessRecheck() : api.brightnessList()));
    return {
      label,
      tauri,
      ready,
      banner,
      toast,
      dismissToast: () => setToast(null),
      settings,
      audio,
      media,
      perf,
      history,
      brightness,
      events,
      about,
      page,
      setPage,
      mainVisible,
      saveSettings: async (next) => {
        if (!tauri) {
          setSettings(next);
          setToast("Theme changes on this screen are not saved. Open the desktop app to keep them.");
          return next;
        }
        const saved = await api.settingsSet(next);
        setSettings(saved);
        return saved;
      },
      refreshAudio,
      refreshMedia,
      refreshBrightness,
      setVolume: async (deviceId, volume) => {
        setAudio((current) => {
          if (!current) return current;
          if (deviceId === current.defaultOutputId) return { ...current, outputVolume: volume };
          if (deviceId === current.defaultInputId) return { ...current, inputVolume: volume };
          return {
            ...current,
            devices: current.devices.map((device) => (device.id === deviceId ? { ...device, volume } : device)),
          };
        });
        try {
          await api.audioSetVolume(deviceId, volume);
        } catch (error) {
          fail(error);
          refreshAudio().catch(() => undefined);
        }
      },
      setMuted: async (deviceId, muted) => {
        try {
          await api.audioSetMute(deviceId, muted);
          await refreshAudio();
        } catch (error) {
          fail(error);
        }
      },
      setSessionVolume: async (sessionId, volume) => {
        setAudio((current) =>
          current
            ? {
                ...current,
                sessions: current.sessions.map((session) =>
                  session.id === sessionId ? { ...session, volume } : session,
                ),
              }
            : current,
        );
        try {
          await api.audioSetSessionVolume(sessionId, volume);
        } catch (error) {
          fail(error);
          refreshAudio().catch(() => undefined);
        }
      },
      setSessionMuted: async (sessionId, muted) => {
        try {
          await api.audioSetSessionMute(sessionId, muted);
          await refreshAudio();
        } catch (error) {
          fail(error);
        }
      },
      transport: async (command, sessionId) => {
        try {
          setMedia(await api.mediaTransport(command, sessionId));
        } catch (error) {
          fail(error);
        }
      },
      seek: async (sessionId, positionMs) => {
        try {
          await api.mediaSeek(sessionId, positionMs);
          await refreshMedia();
        } catch (error) {
          fail(error);
        }
      },
      selectSession: async (sessionId) => {
        try {
          setMedia(await api.mediaSelect(sessionId));
        } catch (error) {
          fail(error);
        }
      },
      setBrightness: async (monitorId, percent) => {
        try {
          setBrightness(await api.brightnessSet(monitorId, percent));
        } catch (error) {
          fail(error);
        }
      },
      toggleIsland: async () => {
        try {
          await api.islandToggle();
        } catch (error) {
          fail(error);
        }
      },
      resetIsland: async () => {
        try {
          await api.islandResetPosition();
        } catch (error) {
          fail(error);
        }
      },
      openMain: async (targetPage) => {
        try {
          await api.windowOpenMain(targetPage);
        } catch (error) {
          fail(error);
        }
      },
      toggleDesktopOverlay: async () => {
        try {
          return await api.desktopOverlayToggle();
        } catch (error) {
          fail(error);
          return false;
        }
      },
      openSystem: async (target) => {
        try {
          await api.systemOpen(target);
        } catch (error) {
          fail(error);
        }
      },
      lock: async () => {
        try {
          await api.systemLock();
        } catch (error) {
          fail(error);
        }
      },
      minimize: async () => {
        try {
          await api.windowMinimize();
        } catch (error) {
          fail(error);
        }
      },
      hideWindow: async () => {
        try {
          await api.windowHide();
        } catch (error) {
          fail(error);
        }
      },
      restart: async () => {
        try {
          await api.appRestart();
        } catch (error) {
          fail(error);
        }
      },
      quit: async () => {
        try {
          await api.appQuit();
        } catch (error) {
          fail(error);
        }
      },
      clearEvents: async () => {
        try {
          setEvents(await api.notificationsClear());
        } catch (error) {
          fail(error);
        }
      },
      reportHitRect: (rect) => {
        if (!tauri) return;
        api.islandSetHitRect(rect).catch(() => undefined);
      },
      setIslandExpanded: (expanded) => {
        if (!tauri || label !== "island") return;
        api.setViewFlags({ islandExpanded: expanded }).catch(() => undefined);
      },
    };
  }, [
    label,
    tauri,
    ready,
    banner,
    toast,
    settings,
    audio,
    media,
    perf,
    history,
    brightness,
    events,
    about,
    page,
    mainVisible,
  ]);

  return <DesktopContext.Provider value={value}>{children}</DesktopContext.Provider>;
}

export function useDesktop(): DesktopContextValue {
  const value = useContext(DesktopContext);
  if (!value) throw new Error("DesktopProvider is missing.");
  return value;
}
