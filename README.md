# Omni Manager

Pure-Rust Windows desktop app. First module: **CPUI** — a CPU monitoring UI that lives in the
system tray and is always accessible.

- No C++, no Electron, no WebView: only `sysinfo` (CPU sampling) + the official `windows` crate
  (Win32 shell).
- Single static binary, no runtime dependencies.

## Features (CPUI v0.1)

- System-tray icon with a live tooltip (`Omni Manager - CPU 37.2%`)
- Dashboard window: total CPU + per-core text bars, color-coded (green < 50 %, amber < 80 %, red >= 80 %)
- 1-second refresh via a `WM_TIMER` loop; first sample is primed so numbers are real from tick 2
- Tray left-click toggles the dashboard, right-click opens Show / Pause / Exit menu
- Closing the dashboard only hides it — the app keeps running in the tray (WM_CLOSE hides, Exit quits)
- Pause monitoring from the tray menu (menu item shows a checkmark)

## Installers

Every push to `main` runs [.github/workflows/release.yml](.github/workflows/release.yml) on
`windows-latest`, which:

1. builds the release binary and runs the test suite,
2. packs `Omni-Manager-<version>-x64-portable.zip` (portable exe),
3. builds `Omni-Manager-<version>-x64-setup.exe` with NSIS (Start Menu + Desktop shortcuts,
   Add/Remove Programs entry, uninstaller),
4. publishes a **prerelease** tagged `dev-latest` with both artifacts (previous `dev-latest` is
   replaced on every push).

Pushing a version tag (`v0.1.0` style) publishes a **stable release** instead.

Get the latest installers from the [Releases page](https://github.com/traineechandangupta-spec/Omni-Manager/releases).

### Installer contents

| Item | Value |
| --- | --- |
| Install dir | `%ProgramFiles%\Omni Manager` |
| Shortcuts | Start Menu + Desktop |
| Uninstaller | `uninstall.exe`, registered in Add/Remove Programs |
| Binary | `omni-manager.exe` (statically linked Rust release build) |

## Build from source

```powershell
cargo build --release          # Windows: produces target/release/omni-manager.exe
cargo test                     # unit tests (run on any OS)
```

Cross-checking the Windows code path from Linux (what CI-adjacent dev flow uses):

```bash
rustup target add x86_64-pc-windows-gnu
cargo check --target x86_64-pc-windows-gnu
```

## Project layout

```
src/main.rs      entry point; Windows GUI or headless sampler fallback
src/sampler.rs   cross-platform CPU sampling + bar formatting (unit-tested on every OS)
src/gui.rs       Win32 shell: tray icon, dashboard painting, menu, timer (windows-only)
installer.nsi    NSIS installer script consumed by CI
.github/workflows/release.yml  build + test + package + release pipeline
```

## Roadmap

- Custom application/tray icon (embed .ico resource)
- Memory / process modules under the Omni umbrella
- "Start with Windows" toggle (HKCU Run key)
- Settings file (poll interval, colors)
