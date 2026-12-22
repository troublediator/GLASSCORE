# GLASSCORE final report

22 December 2026, Europe/Moscow. Version 0.9.0.

GLASSCORE is an installable Tauri 2 app: a frameless control center and a floating island. The installer is `release/GLASSCORE-setup.exe` and `installer/GLASSCORE-setup.exe` (NSIS, current user, 2,562,737 bytes). The release binary is `src-tauri/target/release/GLASSCORE.exe`.

## What was run

- `npm run typecheck`, `npm test` (12 tests), `npm run lint`
- `cargo test` (23 tests), including live audio, media, brightness, and performance probes, shortcut registration, and a delivered hotkey
- `npx tauri build` produced the NSIS installer
- `GLASSCORE.exe --self-check` on this machine
- The release app was started. It stayed running, wrote settings, saved an island position, and recorded a startup event
- The main window was hidden, then a second launch showed it again and gave it the foreground

This machine is a Windows Server VM. It has no audio endpoint, no media session, no GPU performance counters, and no ACPI thermal zone. The one display is a Generic PnP monitor that rejects DDC/CI.

## 1. Done and verified

- Tauri 2, React, TypeScript, Vite, Motion, and the glass themes (dark, light, pure, midnight, system)
- Settings file with versioned defaults. A bad file is kept aside and replaced. Verified by unit tests and by the file the running app wrote
- Island placement uses the monitor work area and scale, and clamps a saved position onto the nearest work area
- `GLASSCORE.exe --get-volume <file>` writes a `get_volume` report. On a machine with no endpoint the report says volume is unavailable, and the island shows a dash instead of zero
- Close hides the window instead of quitting. The process stayed resident after launch
- Tray icon created. If tray setup fails, startup continues and closing a window quits, so the process is not left with no way out
- In-app event log. The first event was “GLASSCORE started”
- CPU and memory. Self-check reported about 45.7% CPU and 3.5 GB of 16.0 GB RAM while the machine was busy
- Network counters. The idle sample was 0 B/s, which is a real delta from Windows, not a placeholder
- Honest empty states for missing audio, media, brightness, GPU, and temperature
- Current-user NSIS installer

## 2. Done, needs other hardware or a live session

- Core Audio volume, mute, device list, and per-app sessions. The API ran and returned “Element not found” because this VM has no playback or recording endpoint
- GSMTC. The API ran and reported that no media session is active
- DDC/CI brightness. Windows listed `\\.\DISPLAY2` (“Generic PnP Monitor”) and the brightness call was rejected
- Internal-panel brightness. No WMI monitor brightness object was present
- GPU engine counters. PDH reported that the counters are not exposed
- ACPI thermal zones. WMI returned “not supported”

## 3. Partial

- Changing the Windows default audio device opens Settings. There is no stable public API to set it inside the app
- Global shortcuts are registered, and a failed registration is reported when settings are saved. A test registered Ctrl+Alt+Shift+F12, saw Windows reject a second claim, and confirmed a failed pair releases the first binding. Pressing Ctrl+Alt+Shift+F8 delivered that registered hotkey. The app’s own shortcuts were not pressed in this session
- “Start with Windows” writes and deletes the current-user Run key. A test enabled it, read `--autostart` back, cleared it, and restored whatever was there before
- Click-through is on after the island reports its card. Until that report arrives, and while the card is being dragged, the window accepts clicks. A second launch asks Windows to put the existing window in front
- Windows notification center is not read. The Notifications page is GLASSCORE’s own log, and it says so

## 4. Not done

- Code signing. SmartScreen can warn
- HDR brightness and night light
- A sensor driver for CPU or GPU temperature
- Per-monitor brightness on hardware that does not answer DDC/CI or the internal-panel class

## Limits worth knowing

Details are in `docs/KNOWN_LIMITATIONS.md`. The short version: audio sessions follow the default output, GPU percent is the peak 3D engine when the counter exists, and temperatures are only ACPI zones Windows already publishes.
