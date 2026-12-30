import { useEffect, useRef, useState } from "react";
import { Slider } from "../components/Slider";
import { Toggle } from "../components/Toggle";
import { intervalChanged, openExternally, parseInterval } from "../lib/controls";
import { defaultSettings, REPO_URL } from "../lib/defaults";
import { explain } from "../lib/tauri";
import { useDesktop } from "../lib/bridge";
import type { Settings, ThemeName } from "../lib/types";
import { validateSettings } from "../lib/validate";

const THEMES: ThemeName[] = ["dark", "light", "pure", "midnight", "system"];

type Section = "general" | "desktop" | "appearance" | "island" | "audio" | "performance" | "notifications" | "shortcuts" | "about";

const SECTIONS: { id: Section; label: string }[] = [
  { id: "general", label: "General" },
  { id: "desktop", label: "Desktop" },
  { id: "appearance", label: "Appearance" },
  { id: "island", label: "Island" },
  { id: "audio", label: "Audio" },
  { id: "performance", label: "Performance" },
  { id: "notifications", label: "Notifications" },
  { id: "shortcuts", label: "Shortcuts" },
  { id: "about", label: "About" },
];

export function SettingsView() {
  const desktop = useDesktop();
  const [section, setSection] = useState<Section>("general");
  const [draftShortcuts, setDraftShortcuts] = useState(desktop.settings.shortcuts);
  const [opacityDraft, setOpacityDraft] = useState<number | null>(null);
  const [intervals, setIntervals] = useState({
    active: String(desktop.settings.performance.activeMs),
    quiet: String(desktop.settings.performance.compactMs),
  });
  const [formError, setFormError] = useState<string | null>(null);
  const settings = desktop.settings;
  const latest = useRef(settings);
  const saveQueue = useRef(Promise.resolve());

  useEffect(() => {
    latest.current = settings;
  }, [settings]);

  useEffect(() => {
    setOpacityDraft(null);
  }, [settings.appearance.opacity]);

  useEffect(() => {
    setDraftShortcuts(settings.shortcuts);
  }, [settings.shortcuts.toggleIsland, settings.shortcuts.openCenter]);

  useEffect(() => {
    setIntervals({
      active: String(settings.performance.activeMs),
      quiet: String(settings.performance.compactMs),
    });
  }, [settings.performance.activeMs, settings.performance.compactMs]);

  const patch = (recipe: (current: Settings) => Settings) => {
    setFormError(null);
    const job = saveQueue.current.then(async () => {
      const next = recipe(latest.current);
      const problem = validateSettings(next);
      if (problem) throw new Error(problem);
      const saved = await desktop.saveSettings(next);
      latest.current = saved;
    });
    saveQueue.current = job.catch((error: unknown) => {
      setFormError(explain(error));
    });
    // Callers that ignore the result must not raise an unhandled rejection.
    job.catch(() => undefined);
    return job;
  };

  const commitInterval = (kind: "active" | "quiet") => {
    const showSaved = () =>
      setIntervals({
        active: String(latest.current.performance.activeMs),
        quiet: String(latest.current.performance.compactMs),
      });
    const saved = kind === "active" ? latest.current.performance.activeMs : latest.current.performance.compactMs;
    // Leaving an untouched field must not save again or clear another field's error.
    if (!intervalChanged(intervals[kind], saved)) {
      showSaved();
      return;
    }
    patch((current) => {
      const min = kind === "active" ? 500 : 1000;
      const max = kind === "active" ? 5000 : 30000;
      const fallback = kind === "active" ? current.performance.activeMs : current.performance.compactMs;
      const value = parseInterval(kind === "active" ? intervals.active : intervals.quiet, min, max, fallback);
      return {
        ...current,
        performance: {
          ...current.performance,
          activeMs: kind === "active" ? value : current.performance.activeMs,
          compactMs: kind === "quiet" ? value : current.performance.compactMs,
        },
      };
    }).then(showSaved, showSaved);
  };

  const saveShortcuts = () => {
    patch((current) => ({ ...current, shortcuts: draftShortcuts })).then(
      () => setDraftShortcuts(latest.current.shortcuts),
      () => undefined,
    );
  };

  return (
    <>
      <header className="page-head">
        <h1>Settings</h1>
        <p>Stored on this PC and restored the next time GLASSCORE starts.</p>
      </header>
      {formError ? <p className="note" role="alert">{formError}</p> : null}
      <div className="seg" role="tablist" aria-label="Settings sections">
        {SECTIONS.map((item) => (
          <button key={item.id} type="button" role="tab" aria-selected={section === item.id} onClick={() => setSection(item.id)}>
            {item.label}
          </button>
        ))}
      </div>
      {section === "general" ? (
        <section>
          <Toggle
            label="Start with Windows"
            description="Adds a current-user startup entry. No administrator prompt."
            checked={settings.general.startWithWindows}
            onChange={(checked) => patch((current) => ({ ...current, general: { ...current.general, startWithWindows: checked } }))}
          />
          <Toggle
            label="Start minimized"
            description="Opens the island only. The control center stays in the tray."
            checked={settings.general.startMinimized}
            onChange={(checked) => patch((current) => ({ ...current, general: { ...current.general, startMinimized: checked } }))}
          />
          <p className="note">Closing the window hides GLASSCORE when the tray icon is present. Without a tray icon, closing quits.</p>
          <button
            type="button"
            className="text-btn"
            onClick={() =>
              patch((current) => ({
                ...defaultSettings,
                island: { ...defaultSettings.island, x: current.island.x, y: current.island.y },
              }))
            }
          >
            Restore defaults
          </button>
          <p className="note">Factory settings, except the island stays where you left it.</p>
        </section>
      ) : null}
      {section === "desktop" ? (
        <section className="stack">
          <Toggle
            label="Enable Desktop Overlay"
            description="Adds an optional glass top bar, Dock and live widgets over the Windows desktop."
            checked={settings.desktop.enabled}
            onChange={(checked) => patch((current) => ({ ...current, desktop: { ...current.desktop, enabled: checked } }))}
          />
          {settings.desktop.enabled ? (
            <>
              <Toggle
                label="Show Top Bar"
                description="Clock, current media, CPU and output volume."
                checked={settings.desktop.topbar}
                onChange={(checked) => patch((current) => ({ ...current, desktop: { ...current.desktop, topbar: checked } }))}
              />
              <Toggle
                label="Show Dock"
                description="Quick access to Control Center pages."
                checked={settings.desktop.dock}
                onChange={(checked) => patch((current) => ({ ...current, desktop: { ...current.desktop, dock: checked } }))}
              />
              <Toggle
                label="Show Desktop Widgets"
                description="Live CPU, memory, network and now-playing cards above the Dock."
                checked={settings.desktop.widgets}
                onChange={(checked) => patch((current) => ({ ...current, desktop: { ...current.desktop, widgets: checked } }))}
              />
            </>
          ) : null}
          <p className="note">
            GLASSCORE never replaces Explorer, hides the Windows taskbar or changes the Windows shell.
            The native taskbar stays available. You can turn this overlay off from the GLASSCORE tray menu.
          </p>
        </section>
      ) : null}
      {section === "appearance" ? (
        <section className="stack">
          <div className="seg" aria-label="Theme">
            {THEMES.map((theme) => (
              <button key={theme} type="button" aria-pressed={settings.theme === theme} onClick={() => patch((current) => ({ ...current, theme }))}>
                {theme}
              </button>
            ))}
          </div>
          <Slider
            label="Glass"
            min={45}
            max={92}
            value={opacityDraft ?? Math.round(settings.appearance.opacity * 100)}
            display={`${opacityDraft ?? Math.round(settings.appearance.opacity * 100)}%`}
            onChange={setOpacityDraft}
            onCommit={(next) => {
              patch((current) => ({
                ...current,
                appearance: { ...current.appearance, opacity: next / 100 },
              })).catch(() => setOpacityDraft(null));
            }}
          />
          <Toggle
            label="Reduce motion"
            checked={settings.appearance.reducedMotion}
            onChange={(checked) => patch((current) => ({ ...current, appearance: { ...current.appearance, reducedMotion: checked } }))}
          />
        </section>
      ) : null}
      {section === "island" ? (
        <section>
          <Toggle
            label="Show the island"
            checked={settings.island.enabled}
            onChange={(checked) => patch((current) => ({ ...current, island: { ...current.island, enabled: checked } }))}
          />
          <Toggle
            label="Open expanded"
            checked={settings.island.startExpanded}
            onChange={(checked) => patch((current) => ({ ...current, island: { ...current.island, startExpanded: checked } }))}
          />
          <Toggle
            label="Click through empty glass"
            description="Clicks outside the island fall through to the desktop."
            checked={settings.island.clickThrough}
            onChange={(checked) => patch((current) => ({ ...current, island: { ...current.island, clickThrough: checked } }))}
          />
          <button type="button" className="text-btn" onClick={() => void desktop.resetIsland()}>
            Reset position
          </button>
          <p className="note">Dragging the island saves its place. Reset puts it back at the top of the primary monitor.</p>
        </section>
      ) : null}
      {section === "audio" ? (
        <Toggle
          label="Show system sounds"
          description="Include the Windows system-sounds session in the app list."
          checked={settings.audio.showSystemSounds}
          onChange={(checked) => patch((current) => ({ ...current, audio: { showSystemSounds: checked } }))}
        />
      ) : null}
      {section === "performance" ? (
        <section className="stack">
          <label className="field">
            Active interval (ms)
            <input
              type="number"
              min={500}
              max={5000}
              value={intervals.active}
              onChange={(event) => setIntervals((current) => ({ ...current, active: event.target.value }))}
              onBlur={() => commitInterval("active")}
              onKeyDown={(event) => {
                if (event.key === "Enter") commitInterval("active");
              }}
            />
          </label>
          <label className="field">
            Quiet interval (ms)
            <input
              type="number"
              min={1000}
              max={30000}
              value={intervals.quiet}
              onChange={(event) => setIntervals((current) => ({ ...current, quiet: event.target.value }))}
              onBlur={() => commitInterval("quiet")}
              onKeyDown={(event) => {
                if (event.key === "Enter") commitInterval("quiet");
              }}
            />
          </label>
          <Toggle
            label="List busy processes"
            description="Only while the performance page is open."
            checked={settings.performance.showProcesses}
            onChange={(checked) => patch((current) => ({ ...current, performance: { ...current.performance, showProcesses: checked } }))}
          />
        </section>
      ) : null}
      {section === "notifications" ? (
        <Toggle
          label="Keep an event log"
          description="Records GLASSCORE events on this PC. It does not read Windows notification center."
          checked={settings.notifications.enabled}
          onChange={(checked) => patch((current) => ({ ...current, notifications: { enabled: checked } }))}
        />
      ) : null}
      {section === "shortcuts" ? (
        <section className="stack">
          <label className="field">
            Toggle island
            <input
              type="text"
              value={draftShortcuts.toggleIsland}
              onChange={(event) => setDraftShortcuts({ ...draftShortcuts, toggleIsland: event.target.value })}
              onKeyDown={(event) => {
                if (event.key === "Enter") saveShortcuts();
              }}
            />
          </label>
          <label className="field">
            Open control center
            <input
              type="text"
              value={draftShortcuts.openCenter}
              onChange={(event) => setDraftShortcuts({ ...draftShortcuts, openCenter: event.target.value })}
              onKeyDown={(event) => {
                if (event.key === "Enter") saveShortcuts();
              }}
            />
          </label>
          <button
            type="button"
            className="text-btn"
            onClick={() => saveShortcuts()}
          >
            Save shortcuts
          </button>
          <p className="note">Use Ctrl, Alt, Shift, or Super with a letter, number, or F1–F12.</p>
        </section>
      ) : null}
      {section === "about" ? (
        <section className="stack">
          <p>GLASSCORE {desktop.about?.version ?? "0.9.0"}</p>
          <p className="note">{desktop.about?.os ?? "Windows"} · {desktop.about?.arch ?? ""}</p>
          <p className="note">Settings: {desktop.about?.configDir ?? "Available in the desktop app"}</p>
          <p className="note">Log: {desktop.about?.logPath ?? "Available in the desktop app"}</p>
          <p className="note">No telemetry. No account. MIT license.</p>
          <p>
            <a
              href={desktop.about?.repo ?? REPO_URL}
              onClick={(event) => openExternally(event, desktop.tauri, () => void desktop.openSystem("repo"))}
              onAuxClick={(event) => openExternally(event, desktop.tauri, () => void desktop.openSystem("repo"))}
            >
              {desktop.about?.repo ?? REPO_URL}
            </a>
          </p>
          <div className="actions">
            <button type="button" className="text-btn" onClick={() => void desktop.restart()}>Restart</button>
            <button type="button" className="text-btn" onClick={() => void desktop.quit()}>Quit</button>
          </div>
        </section>
      ) : null}
    </>
  );
}
