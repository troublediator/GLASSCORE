# Known limitations

- **Default device.** GLASSCORE changes volume and mute on each endpoint it can open. Choosing a new Windows default device opens Settings. That switch has no stable public API.
- **Per-app audio.** Sessions are the ones on the current default output, which is how the Windows audio session manager works.
- **GPU.** The percentage is the peak 3D engine from PDH, not a sum of every engine. Virtual machines and remote sessions often have no GPU counters. The page says so.
- **Temperature.** Only ACPI thermal zones that Windows already exposes, and only values in a plausible range. There is no kernel sensor driver.
- **Brightness.** DDC/CI depends on the monitor, cable, and driver. If a call stops responding, further direct monitor commands stop until Display → Check again. Internal panels use `WmiMonitorBrightness`. HDR and night light are not controlled.
- **Media.** Playback, artwork, and seeking only exist when the player publishes a GSMTC session and accepts the command. A rejection is shown.
- **Notifications.** The list is GLASSCORE’s own event log. The Windows notification center is not available to an unpackaged desktop app.
- **Shortcuts.** Another program may already own the binding. The error is returned and the previous binding is kept when registration fails.
- **Desktop overlay.** Opt-in and limited to the primary monitor. The Dock floats above the work-area boundary and can cover the lower edge of application windows. The native taskbar remains visible; the overlay does not replace Explorer or the Windows shell.\n- **Widgets.** CPU, memory and network values depend on the existing sampler; they are not a full system monitor or a replacement for Task Manager.\n- **Installer.** Unsigned. SmartScreen can warn.
