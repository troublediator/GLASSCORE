# GLASSCORE progress

Updated: 22 December 2026, Europe/Moscow.

## Status

Version 0.9.0 builds, tests, and packages. The NSIS installer is `release/GLASSCORE-setup.exe` and `installer/GLASSCORE-setup.exe`.

## Verified

- Frontend typecheck, 10 Vitest tests, ESLint
- `cargo test`: 14 passed, including live probes
- Release build and NSIS bundle (about 2.4 MB)
- Release process stays running, writes `settings.json`, stores an island position, and logs startup
- Self-check on this VM: real CPU and RAM; audio, media, DDC, GPU counters, and ACPI temperatures reported as unavailable rather than invented

## Decisions

- Settings are a versioned JSON file, not SQLite
- Startup is the current-user Run key. Shortcuts are `RegisterHotKey`
- Missing hardware stays visible in the UI

## This round

- Island stays clickable until its hit target is known, then clicks outside the card pass through
- Placement uses each monitor’s work area and the monitor scale, and a saved position is pulled back onto the nearest work area
- The island window is marked as a tool window so it does not sit in the taskbar app list
- `--get-volume` and `--set-volume` write a `get_volume` report. With no playback device the report says it is unavailable
- Startup Run-key round trip is covered by a test that writes, reads, clears, and restores the previous value
- A failed shortcut registration is surfaced instead of ignored

## Residual

- The shortcut keys were not pressed by hand
- Default audio device changes still open Windows Settings
- The installer is unsigned
