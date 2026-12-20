# 显示器兼容性与 HDR

2026-12-20 · 映昼 0.2.0 x64 · Windows 11 22635 · RTX 4080 · [脱敏查询结果](measurements/compatibility-0.2.0.json)

| 型号与连接 | 检出 | 亮度读取 | 额外可读 VCP | Windows HDR | 写入及回读 | 唤醒 | 重插 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| GM001J · HDMI · 3840 × 2160 · 120 Hz | 是 | DDC | 12 / 60 / 62 | 支持，当前 SDR | 未测 | 未测 | 未测 |
| 27M2N5810 · DP · 2160 × 3840 · 120 Hz | 是 | DDC | 12 / 60 / 62 | 支持，当前 SDR | 未测 | 未测 | 未测 |

在接线不变时，[10 次独立启动查询](measurements/scan-0.2.0.json)全部读到两台显示器，型号、接口和标识对应关系稳定。此项不覆盖物理重连。

VCP 按十六进制记录，12 对应对比度，60 对应输入源，62 对应音量。两块屏幕均能按序列号指纹区分，系统与 EDID 共同报告可尝试切换 HDR。这里只验证读取响应。固件可能返回固定值，也可能接受写入却不改变背光。

## Windows HDR

在「显示器 → 常规 → Windows HDR」查看所选屏幕。0.2.2 起还可以直接点击亮度首页或托盘快调中对应屏幕的 HDR 按钮。只有能确定能力和目标、系统允许时，才会出现切换按钮。确认框会显示屏幕名称，切换可能短暂黑屏。操作后应用查询系统状态并重新检测。系统拒绝时请检查 [Windows HDR 设置](https://support.microsoft.com/en-gb/windows/hardware/display-graphics/hdr-settings-in-windows)、显卡驱动、当前连接、复制显示和供电状态。

- 软件请求 Windows 改变该输出的 HDR 信号。显示器可能随信号自动切换，也可能要求先在机身菜单启用对应输入模式。应用不改厂商私有菜单，不提升面板能力。
- 优先查询 [Windows SDK 的 DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2](https://github.com/microsoft/win32metadata/blob/main/generation/WinSDK/RecompiledIdlHeaders/um/wingdi.h)，分开处理 HDR 支持位、策略限制和当前颜色模式。按显示路径向 [DisplayConfigSetDeviceInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-displayconfigsetdeviceinfo) 提交 SET_HDR_STATE。旧接口下同时要求高级颜色可用、EDID 声明 PQ，再使用 SET_ADVANCED_COLOR_STATE。只有宽色域或只有 EDID 信息时不提供切换。
- HDR 输出、HDR 下 SDR 内容的白点亮度、DDC 硬件亮度相互独立。没有自动开启 HDR 的日程、快捷键或后台轮询。演示模式禁止向真实设备发送切换。
- 本次未对实机执行 HDR 切换。测试覆盖状态解析和界面确认、取消、重连失效。不同系统版本和驱动的写入行为仍需验证。

## 增加一条兼容性记录

解压免安装包，在 PowerShell 执行下列只读命令。脚本只输出选定字段，忽略设备 ID、别名、序列号、校准和当前亮度。提交前请核对型号及连接方式。请勿公开原始诊断文件。

```powershell
./scripts/compatibility.ps1 -Executable ./Raymere.exe
```

1. 记录系统版本、显示器固件、连接类型、扩展坞或 KVM、DDC/CI 开关、复制或扩展模式。分别填报每台屏幕。
2. 自愿测试背光时，先记住原值并暂停其他调光软件。只在目标屏开启「诊断 → 写入后回读」，小幅调节，核对目标、回读、屏幕实际变化和其他屏幕，最后恢复原值。三者有差异时分别记录。
3. 每种拓扑分别测试唤醒与重插，目标各 10 次。记录成功数 / 总数、超时、误配、交换接口后别名与校准是否跟随。序列号重复或缺失时按接口匹配，换线后请核对设置再恢复自动调节。
4. 同型号双屏、内屏与外屏、扩展坞和 KVM 仍缺实机记录。程序的模拟换线用例不能计入表格。可用仓库的 Display compatibility 模板反馈。
