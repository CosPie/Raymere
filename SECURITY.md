# Security and privacy · 安全与隐私

## Report a vulnerability

Please use **Security → Report a vulnerability** on the GitHub repository when available. If the button is missing, ask for a private reporting channel in an issue without disclosing details. Include the Raymere version, Windows build, impact and minimal steps using simulated data. Do not post secrets, personal files, or a working exploit in a public issue.

## Local data

- Raymere has no telemetry service. The control center uses local assets. Windows, WebView2 and its runtime installer have their own network behavior. Setup may download WebView2 if it is missing.
- Both installed and portable copies keep data under `%APPDATA%\app.lumatray.desktop`. The legacy identifier preserves older settings. `settings.json` may include aliases, display identifiers, coordinates entered for solar schedules, hotkeys and application rules. Foreground matching uses executable names.
- `display-anchors.json`, `display-art.json` and `levels.json` can connect hardware identities with a display image or saved levels. Treat backups and exports as private. Quit the app before backing up or removing its data. Disable launch at login first if retiring a copy.
- For compatibility reports, use the filtered `scripts/compatibility.ps1` with a real device and review the output. It still lists model, connection, resolution, refresh rate and OS build. Never paste raw `--List` or `--Diagnose` output, configuration files, EDID, serial numbers or absolute paths. Check screenshots for notifications, usernames, window titles and location data.

## 漏洞反馈与本地数据

如 GitHub 仓库已开启私密报告，请从 **Security → Report a vulnerability** 提交版本、系统、影响范围和最小复现步骤。没有入口时，可在 Issue 中只询问私密联系方式。请勿公开漏洞细节、真实密钥或私人文件。

映昼没有遥测服务，控制中心使用本地资源。Windows 与 WebView2 有各自的联网行为，系统缺少 WebView2 时安装程序可能下载运行时。安装版与免安装版共用 `%APPDATA%\app.lumatray.desktop`。配置与备份可能关联设备标识、别名、显示器图片、亮度、坐标、快捷键和前台应用规则。清理前请先关闭登录启动、退出程序并按需备份。

反馈兼容性时可使用 `scripts/compatibility.ps1` 筛选信息。设备型号、连接、分辨率、刷新率和系统版本仍会显示，请先核对。不要公开原始诊断、配置、EDID、序列号或个人路径。发布截图前检查通知、账户、窗口标题和位置。
