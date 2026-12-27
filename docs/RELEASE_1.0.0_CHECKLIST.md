# 1.0.0 Release Readiness

This checklist is a release gate. A passing CI build alone is not a stable desktop release.

## Automated gates

- [ ] Windows CI passes on the exact release commit, including Rust workspace tests.
- [ ] Tag-driven release workflow builds an NSIS installer from the tag and creates a draft release.
- [ ] SHA-256 manifest is generated and verified against the uploaded installer.
- [ ] Frontend typecheck, lint, tests, and production build pass.
- [ ] Product version is synchronized across package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json, and release notes.
- [ ] No known crash, startup failure, or data-loss regression remains.

## Manual Windows QA

- [ ] Fresh install and first launch on Windows 10 and Windows 11.
- [ ] Upgrade over the current 0.9.x build; confirm settings and app state are preserved.
- [ ] Install and uninstall as current user without administrator privileges.
- [ ] Tray menu actions: open, Control Center, settings, island toggle, desktop overlay toggle, restart, exit.
- [ ] Startup enable/disable on a fresh Windows profile where the per-user Run key is initially absent.
- [ ] Confirm startup command quoting and behavior when the install path contains spaces.
- [ ] Confirm second launch restores the hidden main window and does not create duplicate processes.
- [ ] Confirm the optional overlay is off by default and can always be disabled/recovered from the tray.
- [ ] Multi-monitor, mixed-DPI, primary-monitor changes, display sleep/wake, and monitor disconnect/reconnect.
- [ ] Taskbar overlap, Dock placement, topbar placement, window focus, click-through behavior, and recovery after restart.
- [ ] Audio device selection, mute/volume, per-app sessions, and device disconnect/reconnect.
- [ ] Brightness behavior on supported DDC/CI and laptop WMI hardware; unsupported controls must remain clearly unavailable.
- [ ] Media controls and now-playing metadata across supported GSMTC applications.
- [ ] Verify CPU, memory, network, GPU, and temperature readings against Windows tools; preserve documented limitations.
- [ ] Test shortcuts against common Windows/global shortcut conflicts.
- [ ] Verify notification/event log behavior and settings persistence after forced shutdown.

## Distribution

- [ ] Decide on and complete Authenticode signing, or explicitly approve unsigned distribution and SmartScreen implications.
- [ ] Publish installer, SHA256SUMS.txt, release notes, and known limitations.
- [ ] Confirm rollback and support/reporting instructions.

## Current known blockers

- The last baseline Windows CI failed: the autostart test assumed the HKCU Run registry key existed. The PR changes the implementation to create the key if absent; the PR's Windows CI must confirm this fix.
- Manual Windows QA remains outstanding, especially mixed-DPI/multi-monitor overlay placement, focus, taskbar overlap, and recovery.
- Installer is unsigned.
- Several hardware-dependent features are necessarily conditional: DDC/CI brightness, per-app audio sessions, GSMTC media integration, GPU engine reporting, and temperature sources.
- The release workflow is prepared to create a draft release only after a v* tag is pushed. No stable tag is created by this PR.
