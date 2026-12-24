# Changelog

## Unreleased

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
