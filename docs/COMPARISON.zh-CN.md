# 映昼与 Twinkle Tray 对比报告

2026 年 12 月 20 日 · Windows x64 · 映昼 0.1.3 与 [Twinkle Tray 1.17.2 稳定版](https://github.com/xanderfrangos/twinkle-tray/releases/tag/v1.17.2) · [测试数据](measurements/comparison-0.1.3.json)

> 0.2.0 进度见[性能复测](PERFORMANCE.md)和[硬件兼容性记录](COMPATIBILITY.md)。下文保留 0.1.3 的对照条件。两版映昼的交替测试不能代替与 Twinkle Tray 的同条件对照。

**建议以公开预览版首发。** 映昼最值得展示的是日常调光路径。用户可以在单进程原生面板里调节多台显示器、保留亮度差和切换场景。完整控制中心用完即关，后台继续工作。现阶段最需要补足的是实机写入验证和有相同测试条件的性能对比。

## 01　用户为什么换，为什么留

| 典型需求 | 映昼 0.1.3 | Twinkle Tray 1.17.2 |
| --- | --- | --- |
| 经常调光，偶尔改设置 | Rust 常驻，Direct2D / DirectWrite 绘制默认快调。控制中心和可访问的备用面板按需创建 WebView2 | Electron 应用，面板融入 Windows 10 / 11 风格，可跟随系统个性化设置。[项目介绍](https://github.com/xanderfrangos/twinkle-tray) |
| 两块屏幕亮度不同，下午想一起调暗 | 可同步到同值，或保留拖动起点的百分比差。端点截断后，同次拖动拉回能恢复 | 提供亮度联动与逐屏归一化，作者建议用校准匹配不同屏幕。[联动讨论](https://github.com/xanderfrangos/twinkle-tray/discussions/675) |
| 办公、阅读、观影反复切换 | 保存当前各屏数值，最多 32 组，前四组常驻快调。支持快捷键、前台应用和命令行 | 已有应用配置和托盘右键预设，可按应用路径触发、覆盖提示层行为。[稳定版界面文案](https://github.com/xanderfrangos/twinkle-tray/blob/v1.17.2/src/localization/en.json) |
| 内外屏与进阶控制 | DDC/CI、WMI、五点曲线、自定义亮度 VCP、对比度、音量、输入源。HDR 下调 SDR 内容亮度仍属实验功能 | 同样支持 DDC/CI、WMI 和高级控制。1.17.2 已增加校准点、自定义亮度 VCP、仅支持 HDR 时的 SDR 滑杆。[版本说明](https://github.com/xanderfrangos/twinkle-tray/releases/tag/v1.17.2) |
| 自动调节与脚本 | 日出日落、定时插值、空闲调暗、应用规则。支持 CLI 和 JSON 诊断，可手动暂停。无远程控制服务 | 已有时段、空闲、应用规则、CLI 及可选网络控制，另有更新检查。[稳定版实现](https://github.com/xanderfrangos/twinkle-tray/blob/v1.17.2/src/electron.js) |
| 从现有配置迁移 | 手选原版 settings.json，预览设备匹配、校准和滚轮等选项。热键、自动化、设备指令及凭据不导入。[迁移边界](GUIDE.zh-CN.md#从-twinkle-tray-迁移) | 继续使用原应用可保留完整设置。复杂的应用规则或脚本应先逐项验证 |
| 安装、语言与社区 | 本地 x64 安装包和免安装包，八种界面语言，尚未签名。提供浏览器演示和模拟显示器 | 官网列出超过 20 种语言、GitHub 和 Microsoft Store 下载，另有 WinGet 等渠道。[官网](https://twinkletray.com/) · [安装说明](https://github.com/xanderfrangos/twinkle-tray#install-via-package-manager) |

**最能说明差异的演示** 是将 A 屏 72%、B 屏 48% 一起调暗。按住 A 屏滑杆拖到 6%，B 屏会停在 0%。手指不松开，拖回 72%，B 屏恢复为 48%。这体现了拖动起点的记忆，百分比差也不代表两台面板的实际亮度差。可核对[交互测试](../tests/desktop.spec.ts)和[原生快调代码](../src-tauri/src/quick/interaction.rs)。

## 02　性能证据到哪一步

**安装包下载量**　映昼的 x64 NSIS 安装包为 **2.63 MiB**，Twinkle Tray 1.17.2 的 GitHub 安装包为 **88.13 MiB**，前者小约 97.0%。用字节数计算，映昼未捆绑完整 WebView2 运行时。这个比例只描述两份下载文件，无法推算运行内存、安装后体积或执行速度。[上游发布资产](https://api.github.com/repos/xanderfrangos/twinkle-tray/releases/tags/v1.17.2) · [文件大小与哈希](measurements/comparison-0.1.3.json)

**同机内存观测**　下表给出整个进程树的平均私有提交量。空白数据没有参与计算。

| 状态 | 映昼私有内存 | Twinkle Tray 私有内存 | 进程数（映昼 / 对方） | 采样时长（秒） |
| --- | ---: | ---: | ---: | ---: |
| 静默启动，未打开窗口 | 3.86 MiB | 未测 | 1 / — | 14.41 |
| 原生快调展开 | 21.55 MiB | 未测 | 1 / — | 11.81 |
| 设置页打开 | 413.49 MiB | 486.16 MiB | 7 / 6 | 16.51 / 16.48 |
| 关闭控制中心回托盘 | 6.64 MiB | 未测 | 1 / — | 14.99 |

- **可公开的结论**　这次测试中，映昼原生快调保持单进程。关闭控制中心后，进程树由 7 个进程降回 1 个。要进一步节省内存，优先排查完整控制中心的资源保留。
- **比较限制**　设置页是唯一同期采集的相似状态。两者相差 72.67 MiB。映昼使用新配置，先打开首页再进入设置，并连接 WebView2 调试器。Twinkle Tray 沿用已运行约 23 小时的用户会话。运行历史、焦点、窗口尺寸和配置未统一。首轮发生页面变化，已废弃，第二轮复核了页面状态。这组数据只作现场记录。
- **采样口径**　Windows 11 Pro 22635、RTX 4080、3840 × 2160、120 Hz、175% 缩放。使用 [measure.ps1](../scripts/measure.ps1) 汇总根进程及所有子进程的 PrivatePageCount，按 1,048,576 字节换算。每秒请求一次，快调 10 次，其余 12 次。所列短时间内均未观察到累计 CPU 时间增加。未测独立显存、功耗或长期 CPU 占用。
- **仍然未知**　对方的纯托盘及快调成本、两款软件同条件下的鼠标到画面延迟、真实背光变化时间。不能宣称「比 Twinkle Tray 快 100 倍」「常驻内存少 99%」或「后台零开销」。

**拖动实测**　映昼在两台模拟屏上以 120 Hz 输入，每次模拟写入耗时 50 ms。五轮原生面板从处理输入到 Direct2D 提交绘制的 P95 分别为 **1.162、1.054、1.117、1.076、1.105 ms**，五个 P95 的中位数为 **1.105 ms**。每轮每屏 240 次提交，合并 199 次，实际发出 41 次模拟写入，最终值均为 83，失败和重试均为 0。[五轮原始数据](measurements/drag-0.1.3.json) · [基准实现](../src-tauri/src/quick/benchmark.rs)

测试使用隐藏的 672 × 765 像素窗口和 Direct2D 软件绘制。另测引擎，停止输入后清空两屏队列仍需 58.4–61.4 ms。界面跟手和显示器响应需要分别测量。本轮没有向真实显示器写入亮度。

## 03　下一版优先解决什么

Twinkle Tray 也在迭代。[1.18.0 beta 1](https://github.com/xanderfrangos/twinkle-tray/releases/tag/v1.18.0-beta1) 引入环境光传感器、先加载亮度、探测异常后的安全回退及重连改进。[beta 2](https://github.com/xanderfrangos/twinkle-tray/releases/tag/v1.18.0-beta2) 增加可选 Gamma 软件调光、亮度功能键和内屏控制改进。这些属于预发布能力。下列 Issue 只提供测试场景，不能用于推算故障率，也不能证明映昼已经解决它们。

| 优先级 | 值得做的改进 | 建议验收标准 |
| --- | --- | --- |
| P0 · 调光可靠性 | 在诊断页区分「目标值」「已提交」「设备回读」。选配松手后延迟回读，避免与拖动抢占 DDC。参考[空闲后首次调节回跳](https://github.com/xanderfrangos/twinkle-tray/issues/1354) | 在慢屏、休眠唤醒和并发调节下记录目标值、最终回读、超时与重试。旧回读不覆盖新操作，失败时只提示受影响的屏幕 |
| P0 · 真实兼容性 | 建立型号、连接路径和实测范围表。优先验证同型号双屏、笔记本加外屏、扩展坞与 KVM。参考[同型号排序反馈](https://github.com/xanderfrangos/twinkle-tray/issues/1342) | 分列检测、读取、写入、唤醒和重插。每种拓扑至少做 10 次重连，记录失败次数与设备是否误配。无法唯一匹配时提示用户确认 |
| P0 · 可比性能 | 两款产品使用相同硬件与配置，分别冷启动、展开快调、打开设置、关闭回托盘。参考[内存讨论](https://github.com/xanderfrangos/twinkle-tray/issues/1361) | 交替顺序至少 5 轮，统一预热和 60 秒采样，附版本、开关、测量脚本、原始结果。快调若自动收起则单列实际时长 |
| P1 · 窗口内存和响应 | 拆分控制中心首页、设置、动效关闭和返回托盘四阶段的资源占用。对驱动耗时不同的显示器独立调整提交节奏 | 重复开关 20 次，检查进程、GPU 资源和私有提交是否持续增长。对快慢两屏记录最终值、回读率和各自 P95 |
| P1 · 工作流 | 让 SDR 与 HDR 分开记忆亮度，检查睡眠、切换输入、系统主题及读屏操作。[HDR 切换反馈](https://github.com/xanderfrangos/twinkle-tray/issues/1357) · [读屏反馈](https://github.com/xanderfrangos/twinkle-tray/issues/1331) | 模式来回切换不覆盖另一组数值。使用 Narrator 或 NVDA 从托盘完成指定屏调光、输入精确值和退出 |
| P2 · 扩展硬件 | 评估环境光传感器、亮度功能键及可选软件调暗 | 软件调暗明确标注对画面与色彩的影响，验证退出恢复、ICC 和 HDR 共存后再开放 |

## 04　GitHub 首发建议

**命名更新**　v0.2.6 已采用 Raymere，中文沿用映昼。以下为当时的调研记录。

 GitHub 已有 [SamNm89/LumaTray](https://github.com/SamNm89/LumaTray) 和 [MateuszPeczek/LumaTray](https://github.com/MateuszPeczek/LumaTray)，两者也做 Windows 屏幕调光。搜索、下载和故障反馈很容易串到另一个项目。建议保留「映昼」，为英文产品名、仓库和安装包选择同一个易检索的名称，候选名先查重。改名时为旧配置目录和自动启动项设计迁移。

**把首屏做成一次可验证的演示。** README 首屏先放 Windows x64 下载、12 秒双屏拖动演示、测试数据与已知限制。动效山水可作为第二幅品牌展示。首屏演示依次呈现 72 / 48、6 / 0、72 / 48，再一键切到阅读场景。标题可采用下面的英文介绍。

> A Windows brightness controller that keeps the gap between your displays. Adjust both screens from a native tray panel, save per-display scenes, and close the control center when you’re done.

**让第一个陌生用户能下载、验证和贡献。**

1. 用仓库外的干净 Windows 环境验证安装、升级、卸载和免安装运行。发布带版本号的预览版，提供校验值、签名状态、WebView2 要求和回退说明。将 README 下载按钮直接指向真实 Release。
2. 添加 Windows CI，至少覆盖干净检出、依赖安装、翻译键、类型检查、Rust 测试和 Playwright。发布前验证源码包能重建。后续再接入 WinGet、签名与更新渠道。
3. 提供一键脱敏的诊断摘要，默认移除序列号、设备路径、应用名和坐标。复用[设备反馈模板](../.github/ISSUE_TEMPLATE/display-report.md)，把成功与失败样本都写进兼容表。首月优先跟踪可复现的设备报告、独立贡献者和修复后复测结果。
4. 若要公开延迟对比，分开记录输入到滑杆变化、到设备读回、到实际发光变化。前两项可用录屏和诊断日志，实际发光需用高速摄影或光传感器。对比结果应附失败样本，避免只展示最快的一次。

## 05　如何复核

在 Windows x64 的源码目录中运行。以下基准使用模拟屏幕，内存命令读取已运行的目标进程。替换示例中的进程号后再采样。

```powershell
.\scripts\bench.ps1 -Executable .\artifacts\0.1.3\LumaTray.exe -Runs 5
Get-Process -Name 'LumaTray','Twinkle Tray' -ErrorAction SilentlyContinue |
  Select-Object Id, ProcessName, MainWindowTitle
.\scripts\measure.ps1 -RootId 12345 -Samples 12 -IntervalMs 1000 -Label settings
```

检查 Electron 根进程时可通过 Win32_Process 的 ParentProcessId 排除同名子进程。请勿在两个应用中同时开启亮度自动化。更多资料见[架构说明](ARCHITECTURE.md)、[验证范围](QA.md)和[历史性能记录](PERFORMANCE.md)。
