# Changelog

## Unreleased

- Record startup events before windows open, so the event log shows them on first launch.
- Put slider tracks in the wide column, style shortcut fields, and keep an interval error when leaving an untouched field.
- Fit the control center into small work areas and keep an untouched island below the top bar.
- Size the Dock to its content, let clicks pass around it, show overlay errors, and follow display changes.
- Open the repository link in the default browser.
- Without a tray icon, closing the control center quits and hiding the island only hides it.

- Update default-device sliders immediately, keep the island on the current output device, and coalesce brightness changes.
- Load artwork for new tracks, keep chart history at slow intervals, and show island and settings errors.
- Keep a hidden island hidden when other settings change, and roll back shortcuts and autostart if saving fails.
- Follow the selected player across tracks, sum GPU usage per engine, and run slow device calls off the UI thread.
- Write settings and events atomically and drain PowerShell output while it runs.

- Create windows only after app state is ready, and report a taken startup shortcut without stopping the shortcut service.
- Restart by relaunching directly and waiting for the old process; a failed tray restart keeps the app open.
- A second launch reveals the control center through Tauri, so it can be closed to the tray again.
- Fix GPU counter reading, scale per-process CPU to the whole machine, and remove stale duplicate process rows.
- Cache temperature probes and keep localized PowerShell messages.
- Show the correct volume in the desktop top bar and keep overlay metrics live when other windows are hidden.
- Stop pinning a stale media selection after play, pause, or skip.

- Add an opt-in desktop overlay with a translucent top bar, Dock and live CPU, memory, network and now-playing widgets.
- Keep the native Windows taskbar and Explorer untouched; overlay windows are separate, hidden by default, and can be disabled from Settings or the tray.
- Position the overlay on the primary monitor work area and reduce the Dock footprint when widgets are disabled.

## 0.9.0

First installable GLASSCORE build.

- Dark, light, pure, midnight, and system glass themes
- Floating island with drag, saved position, and click-through outside the card
- Control center for media, volume, brightness, performance, notifications, and settings
- Core Audio device and session control
- Windows media session transport
- DDC/CI and internal-panel brightness, with an explicit unsupported state
- Performance counters that slow down when the windows are hidden
- Tray menu, close-to-tray, current-user startup, and global shortcuts
- Current-user NSIS installer
- Media session ids stay with the player, and album art survives polls that omit it
- Settings saves keep the island position, accept a UTF-8 BOM, and apply one edit at a time
- Brightness can be checked again after a display stops answering
- Performance history includes upload, and a long gap starts a new series
- A drag ends click-through pause when the mouse button is up, even if the pointer release is missed
- A missing tray icon does not trap the process. Hiding a window quits in that case
- A second launch brings the existing window forward, including after it was minimized
- A compact island polls volume more slowly. A drag that leaves the work area is pulled back
- Glass opacity is saved when the slider is released
- Settings can be restored without moving the island
