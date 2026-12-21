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

## Residual

- Shortcut keypress, the startup toggle, and click-through were not exercised by hand on this VM
- Default audio device changes open Windows Settings
- The installer is unsigned
