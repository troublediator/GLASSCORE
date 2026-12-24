# Architecture

GLASSCORE is a Tauri 2 application. The interface is React, TypeScript, and Vite. The Windows integration is Rust. Four webviews share one process: `main` (the control center), `island` (the floating card), `topbar`, and `dock`. The top bar and Dock are separate transparent windows, disabled by default and positioned within the primary monitor work area.

## Process

```
React views
    |  invoke / events
Tauri commands
    |  channels
audio thread ── Core Audio (WASAPI)
media thread ── GSMTC (WinRT)
sampler thread ── sysinfo, PDH, optional WMI temperatures
hotkey thread ── RegisterHotKey
island thread ── cursor hit testing, position save\ndesktop overlay ── topbar and dock window placement
```

Commands that touch COM or WinRT run on a dedicated thread so the UI thread does not own the apartment. The command waits, with a timeout, for that thread to answer.

## Persistence

Settings live in `%APPDATA%\com.troublediator.glasscore\settings.json` (the Tauri app config directory). The file has a `version` field. Missing fields pick up defaults. A file that cannot be parsed is copied to `settings.json.corrupt` and replaced with defaults. The event log is `events.json` beside it. A local `glasscore.log` records failures. Nothing is sent off the machine.

Startup is a value named `GLASSCORE` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Polling

The sampler reads window visibility itself.

- Both windows hidden: no audio, media, or performance collection
- Island compact: slower CPU, memory, network, and media samples; no process list; no temperature query
- Performance page open: faster samples, top processes, and ACPI temperatures

Volume changes from GLASSCORE return immediately. Hardware keys are picked up on the next visible-window volume read (about twice a second).

## Security

The webview cannot open files, spawn shells, or call arbitrary URLs. The desktop overlay does not replace Explorer, hide the native taskbar, or modify Windows shell settings. System links are a fixed set: sound settings, display settings, the volume mixer, and Task Manager. Brightness and volume values are range-checked. Shortcut strings are parsed before they are registered. Tauri capabilities allow window dragging, events, and the GLASSCORE commands only.

## UI

Themes are CSS variables on `documentElement`. Glass is a translucent fill plus `backdrop-filter`. The fill stays readable if blur is unavailable. Motion uses `motion/react` and turns off when the user or the OS asks for reduced motion.
