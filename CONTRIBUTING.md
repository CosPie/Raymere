# Contributing to Raymere

[English README](README.md) · [简体中文](#参与贡献)

## Report a display

Open an issue in English or Chinese. Reports of working hardware are welcome too, especially laptop panels, docks and mixed-DPI setups.

- Include your Raymere version, Windows build, monitor model and connection path (for example, laptop → USB-C dock → DisplayPort).
- Describe a single action, what you expected and what happened. Did the slider move? Did the actual backlight change? Were other displays affected?
- For a read-only check, run `.\Raymere.exe --Diagnose --json | Out-String | ConvertFrom-Json` from the app folder. Share just the relevant values or errors. Remove device IDs, serial numbers, personal paths and location data. Please keep full settings files private.

## Build on Windows

Use Windows x64 with the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/#windows), including MSVC C++ Build Tools, a Windows SDK, the Rust MSVC toolchain and WebView2. The tested toolchain used Rust 1.89.0, Node.js 24.8.0 and npm 11.6.0.

Run these commands from the source root. The desktop app detects real hardware. Use `npm run dev` for a simulation in your browser.

```powershell
npm ci
npm run desktop
```

## Verify a change

Run the checks relevant to the change. The full suite uses Chrome by default. To use Edge, set `$env:LUMATRAY_BROWSER = 'msedge'`.

```powershell
npm run verify
npm run test:gallery
```

The first command covers formatting, Svelte types, Clippy, Rust tests and Playwright. The second renders 12 Direct2D samples under `src-tauri/target/gallery`. For a release build and simulated benchmarks, run the following from the source root.

```powershell
npm run preflight
npm run release
.\scripts\bench.ps1 -Runs 5
.\scripts\package.ps1
```

The executable is in `src-tauri/target/release`. The installer is under `bundle/nsis` there. Packaging requires a clean Git checkout, PowerShell 7.3+ and full 7-Zip. See the [release checklist](docs/RELEASE.md). The script writes verified ZIPs and `SHA256SUMS.txt` to `artifacts`. In a portable package, run `.\scripts\bench.ps1 -Executable .\Raymere.exe -Runs 5` instead.

## Improve a translation

Open the globe menu in the sidebar or load a preview such as `/?lang=fr&page=settings`. Simplified Chinese and English are the two arguments to `t()`. The other languages use [JSON catalogs](src/i18n) keyed by the English text. Preserve `{value}` and any spaces at the edges. The native tray uses the same catalogs at build time.

Run `node scripts/check-i18n.mjs` to check keys and placeholders. For a new language, register its native name in `languages.json`, add a matching catalog, and check the minimum window size and native panel with `npm run test:gallery`.

## Send a pull request

Describe the behavior you changed, how to reproduce it and what you tested. Distinguish simulated devices from real hardware. For UI changes, include light and dark screenshots and your display scale. For performance changes, compare both versions on the same machine and state which part of the interaction you timed.

## 参与贡献

欢迎用中文或英文提交 Issue。支持正常的型号也值得记录，尤其是笔记本内屏、扩展坞和混合缩放多屏。

- 写明软件版本、Windows 版本、显示器型号与接线方式，以及 DDC/CI 和 HDR 是否开启。
- 描述一个可复现的操作。滑杆是否移动、背光是否改变、是否影响其他屏幕，这三点请分别说明。
- 如需补充信息，可按[只读诊断说明](README.zh-CN.md#兼容性与隐私)检查设备。只贴相关读数或错误，隐去设备 ID、序列号、个人路径和坐标。请勿直接上传配置文件。

### 改进翻译

在侧栏地球图标切换语言，也可以用 `/?lang=ja&page=settings` 预览。简体中文和英文直接写在 `t()` 中，其余语言使用[翻译文件](src/i18n)，键名和英文原文一致。请保留 `{value}` 和首尾空格，用 `node scripts/check-i18n.mjs` 核对条目。修改原生托盘用到的翻译后，需要重新构建桌面版。

### 在 Windows 上开发

准备好 [Tauri Windows 环境](https://v2.tauri.app/start/prerequisites/#windows)，包括 MSVC C++ 构建工具、Windows SDK、Rust MSVC、WebView2，再安装 Node.js 24 和 npm。在源码根目录运行以下命令。

```powershell
npm ci
npm run desktop
```

桌面版会检测真实设备。只预览模拟界面时，第二条命令改为 `npm run dev`。在浏览器中使用 `?lang=en`、`?theme=dark`、`?panel&count=1`、`?page=auto` 或 `?twins` 检查不同布局。

- 按改动范围运行[验证和打包命令](#verify-a-change)。`npm run verify` 默认使用 Chrome，可设置 `$env:LUMATRAY_BROWSER = 'msedge'`。原生窗口测试需要图形桌面。生成发行包还需要 PowerShell 7.3+ 和完整版 7-Zip，详见[发布清单](docs/RELEASE.md)。
- 图标和面板图集已随源码提供，可用 `npm run art` 重建。依赖变更后，先运行 `cargo fetch --locked --manifest-path src-tauri/Cargo.toml` 和 `npm ci`，再用 `npm run notices` 更新第三方声明。
- 提交 PR 时说明改动、复现步骤与验证结果，区分模拟测试和真实设备。界面改动建议附明暗主题截图和系统缩放。性能改动请注明设备、对照版本与计时范围。

[中文首页](README.zh-CN.md) · [架构与源码导航](docs/ARCHITECTURE.md) · [性能复测](docs/PERFORMANCE.md)
