<h1 align="center">
  <img src="public/mark.svg" width="72" height="72" alt=""><br>
  映昼
</h1>

<p align="center">
  <strong>在 Windows 托盘调节多屏亮度</strong> · <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/CosPie/Raymere/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/CosPie/Raymere?logo=github&amp;color=d65b26"></a>
  <a href="https://github.com/CosPie/Raymere/releases"><img alt="累计下载量" src="https://img.shields.io/github/downloads/CosPie/Raymere/total?color=147d70"></a>
  <a href="https://github.com/CosPie/Raymere/actions/workflows/windows.yml"><img alt="主分支 Windows 构建与测试" src="https://img.shields.io/github/actions/workflow/status/CosPie/Raymere/windows.yml?branch=main&amp;label=Windows%20CI&amp;logo=githubactions&amp;logoColor=white"></a>
  <a href="https://github.com/CosPie/Raymere/stargazers"><img alt="GitHub 星标数" src="https://img.shields.io/github/stars/CosPie/Raymere?style=flat&amp;logo=github&amp;color=b67a13"></a>
  <a href="LICENSE"><img alt="MIT 许可证" src="https://img.shields.io/github/license/CosPie/Raymere?color=5867aa"></a>
  <br>
  <a href="#快速开始"><img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4"></a>
  <a href="src-tauri/Cargo.toml"><img alt="Rust 1.89 及以上" src="https://img.shields.io/badge/Rust-1.89%2B-b54b20?logo=rust&amp;logoColor=white"></a>
  <a href="src-tauri/tauri.conf.json"><img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-087e92?logo=tauri&amp;logoColor=24c8db"></a>
  <a href="package.json"><img alt="Svelte 5" src="https://img.shields.io/badge/Svelte-5-e44410?logo=svelte&amp;logoColor=ff6433"></a>
  <a href="src/i18n/languages.json"><img alt="8 种界面语言" src="https://img.shields.io/badge/languages-8-5867aa"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-setup.exe">下载安装版</a></strong> ·
  <strong><a href="https://github.com/CosPie/Raymere/releases/download/v0.2.6/Raymere_0.2.6_x64-portable.zip">下载免安装版</a></strong> ·
  <a href="https://github.com/CosPie/Raymere/releases/tag/v0.2.6">v0.2.6 更新说明</a>
</p>

| [控制中心](docs/images/raymere-header-zh-CN.gif) | [托盘快调](docs/images/raymere-tray-zh-CN.gif) |
| :---: | :---: |
| ![映昼控制中心展示两台模拟显示器的独立亮度滑杆和四个快捷场景](docs/images/raymere-header-zh-CN.gif) | ![在托盘快调中绑定两台模拟显示器，将亮度同步到 72%，再切换到明亮场景](docs/images/raymere-tray-zh-CN.gif) |

## 托盘常驻轻，滑杆跟手

- **[3.80 MiB](docs/measurements/tray-0.2.0.json)**　仅启动托盘、未打开控制中心时，连续采样 60 秒的平均私有内存占用（v0.2.0）。
- **[0.635 ms](docs/measurements/drag-0.2.6.json)**　原生快调滑杆从输入到提交绘制的耗时，取 120 Hz 下五轮测试的 P95 中位数，不含显示器背光响应（v0.2.6）。

两项测试均在 Windows 11 上使用模拟显示器完成。[测试方法与完整数据](docs/PERFORMANCE.md)

## 让多块屏幕按比例调光

笔记本调到 40%，外接屏调到 60%，看起来刚好一样亮。打开**亮度绑定**，两块屏的亮度都不会跳变。把外接屏拖到 **75%**，笔记本就跟到 **50%**。

想让所有屏幕显示同一个百分比？点一下 **＝**，就能按主屏亮度同步一次，绑定开关保持原状。

## 快速开始

1. 运行安装程序，或解压免安装包后打开 `Raymere.exe`。控制中心支持八种语言，点击侧栏的地球图标即可切换。
2. 点击托盘图标，拖动滑杆调节每块屏幕。关掉控制中心后，托盘快调照常可用。
3. 鼠标悬停在托盘图标上，滚动滚轮即可调光。按住 **Shift**，每次微调一个百分点。

**v0.2.6** 尚未签名。[SHA-256 校验值](https://github.com/CosPie/Raymere/releases/download/v0.2.6/SHA256SUMS.txt) · [旧版升级说明](https://github.com/CosPie/Raymere/releases/tag/v0.2.6)

## 日常使用

- **快捷场景**　给每块屏幕分别设好亮度，在工作、阅读和观影之间一键切换。
- **自动调节**　按时间、日出日落或前台应用切换场景，电脑空闲时自动调暗屏幕。
- **显示器控制**　在支持的显示器上单独开关 Windows HDR，调节对比度和音量。
- **个性化**　给屏幕改名、排序，为每块屏幕[选一张山水画](docs/images/display-picker-zh.png)，还可以校准亮度曲线。
- **从 Twinkle Tray 迁移**　在「设置 → 本地数据 → 导入」选择 1.x 的 `settings.json`，预览屏幕匹配结果，再勾选要导入的项目。

## 兼容性与隐私

外接屏无法调光时，请检查显示器菜单中的 **DDC/CI** 是否开启。控制中心使用 [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)。设置保存在本机，映昼没有遥测。[兼容性与只读诊断](docs/COMPATIBILITY.md) · [隐私说明](SECURITY.md)

## 项目资料

[使用指南](docs/GUIDE.zh-CN.md) · [反馈显示器兼容性](https://github.com/CosPie/Raymere/issues/new?template=display-report.md) · [参与贡献](CONTRIBUTING.md#参与贡献) · [MIT 许可](LICENSE) · [第三方声明](src-tauri/THIRD-PARTY.txt)

映昼（Raymere）受 [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) 启发，使用 Rust 和 Tauri 独立开发。
