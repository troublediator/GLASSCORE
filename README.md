# GLASSCORE

GLASSCORE is a Windows control center with a floating island and an optional macOS-inspired desktop overlay. The overlay adds a glass top bar, Dock and live CPU, memory, network and now-playing widgets. It is disabled by default and talks to Windows directly. Controls that the machine cannot perform say so.

## What it controls

- Master volume, mute, playback and recording devices, and per-app sessions on the default output (Core Audio)
- Now playing, artwork, and transport through Windows media sessions (GSMTC)
- Monitor brightness through DDC/CI, and internal panels through WMI when Windows exposes them
- CPU, memory, network, GPU engine counters, and ACPI thermal zones when they exist
- A tray icon, current-user startup, and two global shortcuts
- An optional top bar and Dock on the primary monitor, with a one-click tray recovery toggle
- Settings kept in your user profile

Closing the window hides GLASSCORE. Quit from the tray. The overlay never replaces Explorer or hides the native Windows taskbar; if GLASSCORE exits unexpectedly, the native shell remains available.

## Requirements

- Windows 10 or Windows 11, 64-bit
- [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) (the installer can download it)
- For a from-source build: Node.js 22, Rust stable, and the Visual Studio 2022 Build Tools with the Desktop development with C++ workload

No administrator account is required to install or run GLASSCORE.

## Install

The NSIS installer is produced by `scripts/build-release.ps1` and copied to `release/`. It installs for the current user.

SmartScreen may warn because the package is not code-signed.

## Run from source

```powershell
npm install
npm run tauri dev
```

Checks:

```powershell
npm run typecheck
npm test
npm run lint
cargo test --manifest-path src-tauri/Cargo.toml
```

A release build:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

## Shortcuts

- `Ctrl+Alt+G` shows or hides the island
- `Ctrl+Alt+Shift+C` opens the control center

Change them in Settings. Windows will refuse a shortcut another program already owns.

## More

- [Install and build notes](docs/INSTALL.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Known limitations](docs/KNOWN_LIMITATIONS.md)
- [Progress](docs/PROGRESS.md)
- [Release notes](CHANGELOG.md)
