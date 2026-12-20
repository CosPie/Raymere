# Raymere

**Adjust brightness from the Windows tray** · [简体中文](README.zh-CN.md)

**Windows x64** · [Installer](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-setup.exe) · [Portable ZIP](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-portable.zip) · [v0.2.6](https://github.com/CosPie/Raymere/releases/tag/v0.2.6)

| [Control center](docs/images/raymere-header.gif) | [Tray panel](docs/images/raymere-tray.gif) |
| :---: | :---: |
| ![Raymere’s control center with separate brightness sliders for two simulated displays and four saved scenes.](docs/images/raymere-header.gif) | ![The tray panel links two simulated displays, matches both to 72% and switches to the Bright scene.](docs/images/raymere-tray.gif) |

## Lightweight in the tray, responsive as you drag

- **[3.80 MiB](docs/measurements/tray-0.2.0.json)** average private memory over 60 seconds with only the tray running, before opening the control center (v0.2.0).
- **[0.635 ms](docs/measurements/drag-0.2.6.json)** from slider input to drawing submission in the native tray panel at 120 Hz. Median of five P95s, excluding monitor response (v0.2.6).

Both benchmarks used simulated displays on Windows 11. [Test setup and results](docs/PERFORMANCE.md)

## Keep your screens in balance

Your laptop at 40% and your monitor at 60% can look equally bright. Turn on **Link brightness** and neither value changes. Drag the monitor to **75%** and the laptop follows to **50%**.

Want the same percentage on every screen? Click **＝** to match the primary display once. Your link setting stays as it was.

## Quick start

1. Run the installer or extract the ZIP and open `Raymere.exe`. The control center supports eight languages. Use the globe in the sidebar to switch.
2. Click the tray icon to adjust each display. You can close the control center and keep using the tray.
3. Scroll over the icon to change brightness. Hold **Shift** to adjust one percentage point at a time.

**v0.2.6** is unsigned. [Verify the download with SHA-256](https://github.com/CosPie/Raymere/releases/download/v0.2.6/SHA256SUMS.txt) · [Upgrade notes](https://github.com/CosPie/Raymere/releases/tag/v0.2.6)

## Everyday controls

- **Scenes** — Save a brightness level for each screen and switch the whole desk from work to reading in one click.
- **Automation** — Schedule changes by time, sunrise or sunset, dim idle screens, or switch scenes when an app takes focus.
- **Display controls** — Toggle Windows HDR, adjust contrast and control speaker volume on supported displays.
- **Personalization** — Rename and reorder monitors, [choose a landscape](docs/images/display-picker-en.png) for each one and fine-tune its brightness curve.
- **Twinkle Tray import** — Open **Settings → Local data** and select your 1.x `settings.json`. Preview display matches and choose what to import.

## Compatibility and privacy

If an external monitor doesn't respond, enable **DDC/CI** in its on-screen menu. The control center uses [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/). Preferences stay on your PC. Raymere has no telemetry. [Privacy details](SECURITY.md)

## Project

[Report a display](https://github.com/CosPie/Raymere/issues/new?template=display-report.md) · [Build or contribute](CONTRIBUTING.md) · [MIT license](LICENSE) · [Third-party notices](src-tauri/THIRD-PARTY.txt)

Raymere is an independent Rust and Tauri project inspired by [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray).
