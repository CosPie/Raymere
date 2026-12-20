# Raymere

**Adjust monitor brightness from the Windows tray.**　[简体中文](README.zh-CN.md)

| [Control center](docs/images/raymere-header.gif) | [Tray panel](docs/images/raymere-tray.gif) |
| :---: | :---: |
| ![Golden light moves across the mountain ridges and ripples spread across the lake in the Raymere control center.](docs/images/raymere-header.gif) | ![The Windows tray panel links two displays, matches both to 72% and switches to the Bright scene.](docs/images/raymere-tray.gif) |

[![Windows x64](https://img.shields.io/badge/Windows-x64-36536b)](#quick-start) [![Version 0.2.6](https://img.shields.io/badge/version-0.2.6-b74c20)](docs/ITERATION.md) [![MIT license](https://img.shields.io/badge/license-MIT-347463)](LICENSE)  
[Quick start](#quick-start) · [Tray controls](#tray-controls) · [Performance](#performance) · [Contribute](#contributing)

*Both recordings show the Windows desktop app in Demo mode. The two displays are simulated. The landscape uses WebGL 2 on supported GPUs and falls back to a still image.*

## Why Raymere?

A laptop at 48% and an external monitor at 72% can look equally bright. Setting both to 50% throws that balance off. **Link brightness** keeps their ratio as you drag. Move the monitor from 72% to 54% and the laptop follows from 48% to 36%. Turning on the link leaves the current values alone.

## Quick start

**Download for Windows x64** · [Installer](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-setup.exe) · [Portable ZIP](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-portable.zip) · [SHA-256](https://github.com/CosPie/Raymere/releases/download/v0.2.6/SHA256SUMS.txt) · [Release notes](https://github.com/CosPie/Raymere/releases/tag/v0.2.6)

**Run the app.** Extract the portable ZIP and run `Raymere.exe`, or use `Raymere_0.2.6_x64-setup.exe` for a per-user install. The Windows binaries in this release are unsigned. The control center uses [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). The globe menu in the sidebar switches between eight languages.

Before opening a download, compare its SHA-256 with the matching line in `SHA256SUMS.txt` from the same release. Stop if they differ. The portable app also saves preferences in your Windows profile.

```powershell
Get-FileHash .\Raymere_0.2.6_x64-setup.exe -Algorithm SHA256
```

**Upgrading from v0.2.5 or earlier?** If you use launch at login, turn it off in the old app. Quit that version before launching Raymere and re-enabling the option. Update any shortcuts or scripts to point to the new executable. Your display settings carry over.

**Building from source?** Install the [Windows build prerequisites](CONTRIBUTING.md#build-on-windows), then run these commands at the repository root.

```sh
npm ci
npm run release
```

The installer goes into `src-tauri/target/release/bundle/nsis`. To try the app with two simulated displays, run this in PowerShell.

```powershell
.\src-tauri\target\release\raymere.exe --Demo --Panel
```

For UI development, run `npx vite` after installing dependencies and open the local URL. The browser preview uses simulated devices.

To control real displays, launch the executable normally. Enable **DDC/CI** in the on-screen menu of each external monitor. Closing the control center leaves the tray controls available.

## Tray controls

| Gesture | Result |
| --- | --- |
| Left-click the tray icon | Open the native quick panel. |
| Scroll over the icon | Adjust brightness. Hold **Shift** for one-point steps. |
| Click the chain | Toggle proportional linking. Choose **Keep differences** in Shortcuts for equal percentage-point changes. |
| Click **＝** | Copy the primary display’s percentage once. If unavailable, use the first adjustable display. The link setting stays unchanged. |
| Middle-click / right-click | Open the control center / open the tray menu, including Quit. |

## Features

- **Scenes and schedules.** Save different levels per display. Pin favorites by placing them first. Schedule changes by time, sunrise or sunset, dim when idle, or apply a scene when an app takes focus.
- **Per-display controls.** Rename, reorder and [choose a landscape](docs/images/display-picker-en.png) for each screen. Calibrate its brightness curve or enable readback to check what the hardware accepted.
- **Hardware controls.** Adjust contrast and volume where supported. Switch Windows HDR per display with confirmation. If the brightness channel drops during a switch, Raymere retries while the other displays remain usable.
- **Moving from Twinkle Tray?** Import a 1.x `settings.json` under **Settings → Local data**. Preview the matched displays and select what to keep. Hotkeys, schedules and startup settings stay separate.

## Command line

From the folder containing the executable, inspect devices without writing to them.

```powershell
.\Raymere.exe --List --json | Out-String | ConvertFrom-Json
.\Raymere.exe --Diagnose --json | Out-String | ConvertFrom-Json
```

Keep `--Demo` on every command while experimenting. Removing it targets real hardware.

```powershell
.\Raymere.exe --Demo --Primary --Set=65
.\Raymere.exe --Demo --All --Offset=-5 --Overlay
.\Raymere.exe --Demo --Preset=read --Panel
```

## Performance

The tray panel uses Direct2D and DirectWrite. The control center uses Tauri 2, Svelte 5 and WebView2. A Rust worker per display keeps the latest pending slider value while the monitor processes the previous command.

| Measurement | Result | Scope |
| --- | ---: | --- |
| [Idle tray](docs/measurements/tray-0.2.0.json) | 3.80 MiB | v0.2.0 demo, mean private bytes over 60 seconds |
| [Animated control center](docs/measurements/memory-0.2.0.json) | 266.45 MiB | v0.2.0 demo, mean private bytes across the process tree |
| [Native slider input to drawing submission](docs/measurements/drag-0.2.6.json) | 0.635 ms | v0.2.6, median of five P95s at 120 Hz |

Measurements come from one Windows 11 PC. Memory numbers are from v0.2.0. In each v0.2.6 run, 240 inputs led to 41 writes per simulated monitor at 50 ms per write. It measures drawing submission, excluding the physical backlight response. [Methodology](docs/PERFORMANCE.md) · [Reproduce the benchmark](CONTRIBUTING.md#verify-a-change)

## Compatibility and privacy

External displays use DDC/CI or Windows brightness APIs. Laptop panels use WMI when available. Docks, KVMs and firmware can limit control. Adjusting SDR content brightness in HDR mode is experimental. [Display compatibility matrix](docs/COMPATIBILITY.md)

Preferences stay in `%APPDATA%\app.lumatray.desktop` so earlier installations keep their settings. Raymere has no telemetry. Solar schedules use coordinates you enter. App rules check the foreground executable name.

[Local data and private vulnerability reports](SECURITY.md) · [Release checklist](docs/RELEASE.md)

## Roadmap

Next hardware checks cover identical monitors, docks, KVMs and recovery after sleep or HDR changes. [Changelog](docs/ITERATION.md) · [Test notes](docs/QA.md)

## Contributing

Have a working setup or a reproducible issue? Open a GitHub issue using the [display report template](.github/ISSUE_TEMPLATE/display-report.md). Include your model, connection path and what happened on the screen. Remove serial numbers, device IDs and personal paths. [Build, test or contribute a translation](CONTRIBUTING.md)

## License

[MIT](LICENSE) · [Third-party notices](src-tauri/THIRD-PARTY.txt). Raymere is an independent project inspired by [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray). The landscape illustrations were generated for this project. Third-party libraries, fonts and icons retain their respective licenses.
