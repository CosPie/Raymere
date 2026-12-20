# Raymere · 映昼

## Windows x64

Extract the entire ZIP, then open `Raymere.exe`. The control center requires Microsoft Edge WebView2 Runtime. Close the window to keep the tray icon. Right-click the icon to exit. If brightness is unavailable, check DDC/CI in the monitor menu. To preview two simulated displays, run the command below in PowerShell.

解压全部文件后打开 `Raymere.exe`。控制中心需要 Microsoft Edge WebView2 运行时。关闭窗口后仍会驻留托盘，右键托盘图标可退出。外接屏无法调光时请检查显示器菜单中的 DDC/CI。可在 PowerShell 运行下方命令体验模拟双屏。

```powershell
.\Raymere.exe --Demo --Panel
```

Portable mode still saves settings in `%APPDATA%\app.lumatray.desktop`. Before moving the executable, disable launch at login and quit the app. For a compatibility report, run the following read-only command and review the output before sharing.

免安装版仍会在上述目录保存设置。移动程序前请关闭登录启动并退出。以下只读命令可生成兼容性报告，分享前请检查内容。

```powershell
.\scripts\compatibility.ps1 -Executable .\Raymere.exe
```

See the included `SECURITY.md`, `LICENSE` and `THIRD-PARTY.txt` for privacy, license terms and dependency sources. 隐私、许可和依赖源码说明随包附带。
