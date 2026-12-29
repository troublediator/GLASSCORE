# Install and build

## Installer

`scripts/build-release.ps1` runs the frontend production build, `tauri build`, and copies the NSIS installer to `release/`. The installer is per-user and does not request administrator rights. WebView2 is downloaded by the installer bootstrapper if it is missing, so that step needs a network connection.

The package is unsigned. Windows SmartScreen can warn on first launch.

## From source

1. Install Node.js 22 and Rust stable (`rustup` default host `x86_64-pc-windows-msvc`).
2. Install Visual Studio 2022 Build Tools with the **Desktop development with C++** workload. The Rust linker needs MSVC.
3. Install the Evergreen WebView2 Runtime if `tauri dev` says it is missing.
4. In the repository:

```powershell
npm install
npm run tauri dev
```

## Checks

```powershell
npm run typecheck
npm test
npm run lint
cargo test --manifest-path src-tauri/Cargo.toml
```

`cargo test` includes a few live probes. They must not panic, and any volume or CPU value they return has to sit in a real range. Missing GPU counters or a display that rejects brightness are reported, not treated as failure.

On Linux or macOS the platform-independent Rust tests run with:

```sh
cargo test --locked --manifest-path src-tauri/portable-tests/Cargo.toml
```

The application itself builds only for Windows.

## Self-check

The built executable accepts `--self-check path.json`. It writes audio, media, brightness, and performance snapshots and exits. Release builds have no console; read the JSON file.
