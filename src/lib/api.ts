import { invoke } from "@tauri-apps/api/core";
import type {
  AboutInfo,
  AppEvent,
  AudioPeaks,
  AudioSnapshot,
  BrightnessReport,
  HitRect,
  MediaSnapshot,
  Settings,
  UiReady,
} from "./types";
import { isTauri } from "./tauri";

export type SystemTarget = "sound" | "display" | "volumeMixer" | "taskManager" | "repo";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error("GLASSCORE is not connected to the Windows desktop bridge.");
  }
  return invoke<T>(command, args);
}

async function settingsGet(): Promise<Settings> {
  let lastError: unknown;
  for (let attempt = 0; attempt < 30; attempt += 1) {
    try {
      return await call<Settings>("settings_get");
    } catch (error) {
      lastError = error;
      if (!String(error).toLowerCase().includes("state not managed")) {
        throw error;
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  throw lastError ?? new Error("GLASSCORE state did not become ready.");
}

export const api = {
  settingsGet,
  settingsSet: (settings: Settings) => call<Settings>("settings_set", { settings }),
  uiReady: () => call<UiReady>("ui_ready"),
  audioSnapshot: () => call<AudioSnapshot>("audio_snapshot"),
  audioPeaks: () => call<AudioPeaks>("audio_peaks"),
  audioSetVolume: (deviceId: string, volume: number) =>
    call<void>("audio_set_volume", { deviceId, volume }),
  audioSetMute: (deviceId: string, muted: boolean) =>
    call<void>("audio_set_mute", { deviceId, muted }),
  audioSetSessionVolume: (sessionId: string, volume: number) =>
    call<void>("audio_set_session_volume", { sessionId, volume }),
  audioSetSessionMute: (sessionId: string, muted: boolean) =>
    call<void>("audio_set_session_mute", { sessionId, muted }),
  mediaSnapshot: () => call<MediaSnapshot>("media_snapshot"),
  mediaTransport: (command: string, sessionId?: string) =>
    call<MediaSnapshot>("media_transport", { command, sessionId: sessionId ?? null }),
  mediaSeek: (sessionId: string, positionMs: number) =>
    call<void>("media_seek", { sessionId, positionMs }),
  mediaSelect: (sessionId: string) => call<MediaSnapshot>("media_select", { sessionId }),
  brightnessList: () => call<BrightnessReport>("brightness_list"),
  brightnessRecheck: () => call<BrightnessReport>("brightness_recheck"),
  brightnessSet: (monitorId: string, percent: number) =>
    call<BrightnessReport>("brightness_set", { monitorId, percent }),
  setViewFlags: (flags: { performanceOpen?: boolean; islandExpanded?: boolean }) =>
    call<void>("set_view_flags", { flags }),
  islandSetHitRect: (rect: HitRect) => call<void>("island_set_hit_rect", { rect }),
  dockSetHitRects: (rects: HitRect[]) => call<void>("dock_set_hit_rects", { rects }),
  islandSetDragging: (dragging: boolean) => call<void>("island_set_dragging", { dragging }),
  islandResetPosition: () => call<void>("island_reset_position"),
  islandToggle: () => call<boolean>("island_toggle"),
  notificationsList: () => call<AppEvent[]>("notifications_list"),
  notificationsClear: () => call<AppEvent[]>("notifications_clear"),
  systemOpen: (target: SystemTarget) =>
    call<void>("system_open", { target }),
  systemLock: () => call<void>("system_lock"),
  windowMinimize: () => call<void>("window_minimize"),
  windowOpenMain: (page: string) => call<void>("window_open_main", { page }),
  desktopOverlayToggle: () => call<boolean>("desktop_overlay_toggle"),
  windowHide: () => call<void>("window_hide"),
  appRestart: () => call<void>("app_restart"),
  appQuit: () => call<void>("app_quit"),
  aboutInfo: () => call<AboutInfo>("about_info"),
};
