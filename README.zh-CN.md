# 映昼

**从 Windows 托盘调节每块屏幕的亮度。**　[English](README.md)

| [控制中心](docs/images/raymere-header-zh-CN.gif) | [托盘快调](docs/images/raymere-tray-zh-CN.gif) |
| :---: | :---: |
| ![映昼控制中心的日光主题，金色光影掠过山脊，湖面泛起涟漪](docs/images/raymere-header-zh-CN.gif) | ![Windows 右下角的快速面板中，两块屏幕按比例联动，随后同步到 72%，再切换到明亮场景](docs/images/raymere-tray-zh-CN.gif) |

[![Windows x64](https://img.shields.io/badge/Windows-x64-36536b)](#快速开始) [![版本 0.2.6](https://img.shields.io/badge/version-0.2.6-b74c20)](docs/ITERATION.md) [![MIT 许可证](https://img.shields.io/badge/license-MIT-347463)](LICENSE)  
[快速开始](#快速开始) · [托盘快调](#托盘快调) · [性能实测](#性能实测) · [参与贡献](#参与贡献)

*两段动图均录自映昼的简体中文桌面版，使用两台模拟显示器。头图在支持硬件加速的设备上使用 WebGL 2，条件不满足时显示静态山水。*

## 为什么做映昼

笔记本调到 48%，外接屏调到 72%，看起来可能刚好一样亮。到了晚上，直接把两块屏都设成 50%，反而打破了平衡。

打开「亮度绑定」，当前亮度保持不变。把外接屏从 72% 拖到 54%，笔记本就从 48% 跟到 36%。两块屏继续保持原来的亮度比例。

## 快速开始

**下载 Windows x64 版** · [安装版](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-setup.exe) · [免安装版](https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-portable.zip) · [SHA-256 校验值](https://github.com/CosPie/Raymere/releases/download/v0.2.6/SHA256SUMS.txt) · [发布说明](https://github.com/CosPie/Raymere/releases/tag/v0.2.6)

**开始使用**　解压免安装包，运行 `Raymere.exe`。也可以用 `Raymere_0.2.6_x64-setup.exe` 安装到当前用户。映昼的英文名是 Raymere。本次发布的程序和安装包均未签名，控制中心需要 [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)。侧栏左下角的地球图标可以切换八种语言。

下载后，用 PowerShell 核对文件的 SHA-256，与同一 Release 的 `SHA256SUMS.txt` 对应行比较。校验失败请停止运行。免安装包也会在用户目录保存设置。

```powershell
Get-FileHash .\Raymere_0.2.6_x64-setup.exe -Algorithm SHA256
```

**从旧版升级**　如果曾开启登录启动，请先在旧版关闭该选项。退出旧版后运行新版，再按需开启。旧配置会继续使用，桌面快捷方式和脚本需指向新文件。

**从源码构建**　先准备好 [Windows 开发环境](CONTRIBUTING.md#在-windows-上开发)，然后在仓库根目录执行以下命令。

```sh
npm ci
npm run release
```

安装程序会生成在 `src-tauri/target/release/bundle/nsis`。在 PowerShell 中运行以下命令，可用两台模拟显示器体验桌面版。

```powershell
.\src-tauri\target\release\raymere.exe --Demo --Panel
```

只体验界面时，安装依赖后运行 `npx vite`，在浏览器打开终端给出的本地地址即可。浏览器预览只使用模拟设备。

要调节真实屏幕，正常启动应用即可。请在外接显示器的实体菜单中开启 **DDC/CI**。关闭控制中心后，仍可通过托盘调节亮度。

## 托盘快调

| 操作 | 效果 |
| --- | --- |
| 左键点击托盘图标 | 打开原生快速面板。 |
| 在图标上滚动 | 调节亮度。按住 **Shift** 时，每次微调一个百分点。 |
| 点击链条 | 开关「亮度绑定」。默认按比例联动，也能在「快捷键」中选择「保留亮度差」。 |
| 点击 **＝** | 以主屏为准同步一次亮度。主屏不可调时使用第一块可调屏，绑定开关保持原状。 |
| 中键或右键点击图标 | 中键打开控制中心，右键打开包含退出选项的托盘菜单。 |

## 常用功能

- **场景和自动调节**　为每台显示器保存独立亮度，排在最前面的四个场景会出现在托盘里。按时间、日出日落或前台应用切换场景，空闲时自动调暗。
- **显示器管理**　重命名、排序，给每块屏幕[选一张山水画](docs/images/display-picker-zh.png)。还可以校准亮度曲线，开启写入后回读，核对显示器实际接受的值。
- **硬件控制**　在支持的设备上调整对比度和音量，逐屏确认切换 Windows HDR。切换期间若亮度通道中断，映昼会自动重试，其他屏幕仍可调节。
- **从 Twinkle Tray 迁移**　在「设置 → 本地数据 → 导入」选择 1.x 的 `settings.json`，预览设备匹配结果后勾选需要的项目。快捷键、计划和启动设置保持独立。

## 命令行

在可执行文件所在目录运行以下命令，只读检查显示器。

```powershell
.\Raymere.exe --List --json | Out-String | ConvertFrom-Json
.\Raymere.exe --Diagnose --json | Out-String | ConvertFrom-Json
```

体验模拟调光时，每条命令都要保留 `--Demo`。去掉它就会操作真实设备。

```powershell
.\Raymere.exe --Demo --Primary --Set=65
.\Raymere.exe --Demo --All --Offset=-5 --Overlay
.\Raymere.exe --Demo --Preset=read --Panel
```

## 性能实测

托盘快调用 Direct2D 和 DirectWrite 绘制，控制中心使用 Tauri 2、Svelte 5 和 WebView2。每台显示器有独立的 Rust 工作线程。显示器还在处理上一次写入时，队列只保留最新的待写亮度。

| 测量项 | 结果 | 测试条件 |
| --- | ---: | --- |
| [仅托盘常驻](docs/measurements/tray-0.2.0.json) | 3.80 MiB | v0.2.0 演示模式，约 60 秒平均私有提交量 |
| [动态头图首页](docs/measurements/memory-0.2.0.json) | 266.45 MiB | v0.2.0 演示模式，整个进程树的平均私有提交量 |
| [原生滑杆输入至绘制提交](docs/measurements/drag-0.2.6.json) | 0.635 ms | v0.2.6，120 Hz 下五次 P95 的中位数 |

以上结果来自同一台 Windows 11 电脑，内存数据来自 v0.2.0。v0.2.6 每轮模拟拖动产生 240 次输入，每台屏幕收到 41 次写入，每次写入延迟 50 毫秒。绘制提交耗时不包含实体背光响应时间。[测量方法](docs/PERFORMANCE.md) · [复现测试](CONTRIBUTING.md#verify-a-change)

## 兼容性与隐私

外接屏使用 DDC/CI 或 Windows 亮度接口，内屏可通过 WMI 调光。扩展坞、KVM 和显示器固件可能限制控制能力。HDR 下调节 SDR 内容亮度属于实验功能。[显示器兼容性与 HDR](docs/COMPATIBILITY.md)

为沿用旧版配置，偏好设置仍保存在 `%APPDATA%\app.lumatray.desktop`。映昼没有遥测。日出日落计划使用手动输入的坐标，应用规则会读取前台程序的可执行文件名。

[本地数据与私密漏洞反馈](SECURITY.md) · [发布核对清单](docs/RELEASE.md)

## 路线图

接下来重点验证同型号多屏、扩展坞、KVM，以及休眠唤醒和 HDR 切换后的调光恢复。[使用指南](docs/GUIDE.zh-CN.md) · [更新记录](docs/ITERATION.md) · [测试记录](docs/QA.md)

## 参与贡献

欢迎在 GitHub Issues 与社区分享你的显示器配置。请按[显示器反馈模板](.github/ISSUE_TEMPLATE/display-report.md)反馈兼容情况或复现步骤，写明显示器型号、连接方式和实际表现。请隐去序列号、设备 ID 与个人路径。也欢迎[提交代码或改进翻译](CONTRIBUTING.md#参与贡献)。

## 致谢与许可

映昼受 [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) 启发，独立实现。山水插画为本项目生成。第三方代码、字体和图标沿用各自许可。[MIT 许可证](LICENSE) · [第三方声明](src-tauri/THIRD-PARTY.txt)
