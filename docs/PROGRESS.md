# GLASSCORE progress

Updated: 25 December 2026, Europe/Moscow.

## Status

Version 0.9.0 builds, tests, and packages. The NSIS installer is `release/GLASSCORE-setup.exe` and `installer/GLASSCORE-setup.exe`.

## Verified

- Frontend typecheck, 12 Vitest tests, ESLint
- `cargo test`: 23 passed, including live probes, shortcut registration, and a delivered hotkey
- Release build and NSIS bundle. `release/GLASSCORE-setup.exe` and `installer/GLASSCORE-setup.exe` are 2,562,737 bytes
- A second launch of the release build restored a hidden main window and made it the foreground window
- Release process stays running, writes `settings.json`, stores an island position, and logs startup
- Self-check on this VM: real CPU and RAM; audio, media, DDC, GPU counters, and ACPI temperatures reported as unavailable rather than invented
- Optional desktop overlay merged into `main`; Windows CI passed on the exact source tree (TypeScript, ESLint, frontend tests/build, Rust tests, and Tauri compile)

## Decisions

- Settings are a versioned JSON file, not SQLite
- Startup is the current-user Run key. Shortcuts are `RegisterHotKey`
- Missing hardware stays visible in the UI

## Desktop overlay

- Added separate topbar and Dock webview windows, both hidden by default.
- Added an opt-in Desktop section in Settings and a one-click tray toggle.
- The overlay does not hide the Windows taskbar or replace Explorer. Widgets share the existing CPU, memory, network and media data.
- The overlay is limited to the primary monitor. The Dock floats above the work-area boundary and can cover the lower edge of application windows.
- Automated Windows CI passed. Manual Windows QA remains required for multi-DPI positioning, focus behavior, taskbar overlap, and recovery after app restart.

## This round

- Media session ids stay on app and title. A duplicate pair gets a stable suffix, and transport uses that same id. A poll that omits album art keeps the art already shown
- Music shows a clearer empty state, marks the selected session, and drops a scrub position when the session changes
- A settings save keeps the island position that the window last stored. A settings file with a UTF-8 BOM still loads. Sample intervals are committed when the field blurs, and out-of-range values are rejected. Rapid edits wait for the previous save so an older snapshot cannot overwrite a newer one
- Brightness “Check again” clears the stop flag from a display that hung, and unsupported displays get a shorter explanation
- Performance history keeps an upload graph. A gap longer than six seconds starts a new series. Sampling still stops when both windows are hidden, and a compact island stays on the slower interval
- Dragging the island pauses click-through until the primary button is up, including when the webview never receives the pointer release
- A missing tray icon no longer aborts startup. Closing a window quits only when the tray is absent, so the app is not trapped with no way out
- A shortcut that fails to register is written to the event log and shown as a toast. Showing the island from the shortcut also focuses it
- Windows accepts Ctrl+Alt+Shift+F12, rejects a second claim of those keys, and a failed second shortcut releases the first. The keys themselves were not pressed
- A second launch brings the existing window forward instead of only calling the foreground API
- Tray and shortcut show paths use that same reveal. Hiding a window quits when the tray icon is missing
- Audio with no endpoint uses an empty state instead of an empty mixer. Notifications say when recording is off. Settings can restore factory values without moving the island
- A compact island reads volume on the quiet interval. The open control center, and an expanded island, still read it every 500 ms
- A drag that ends off the work area is pulled back when the position is saved
- Pressing Ctrl+Alt+Shift+F8 delivered the registered hotkey. The app’s own Ctrl+Alt+G binding was not pressed by hand
- A minimized control center was restored to the foreground by a second launch
- The event log still loads when the file starts with a UTF-8 BOM. Glass opacity is saved when the slider is released

## Residual

- The app shortcuts were not pressed by hand. A test chord delivered its own hotkey, and registration, conflict, and release were tested
- Default audio device changes still open Windows Settings
- The installer is unsigned
