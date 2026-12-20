---
name: "Display compatibility · 显示器兼容性"
about: "Report a working setup or a control issue · 反馈可用设备或调节问题"
title: "[Display] "
---

English and Chinese reports are welcome. Remove serial numbers, device IDs, paths and personal data.

欢迎用中文或英文反馈。请勿粘贴完整配置文件或未经脱敏的诊断报告。

## Setup · 设备环境

- Raymere version / 映昼版本
- Windows build / 系统版本
- Monitor model / 显示器型号
- Cable, adapter, dock or KVM / 连接方式
- DDC/CI and HDR status / DDC/CI 与 HDR 开关
- Real display or demo / 实机或演示

## What happened? · 操作与结果

1. What did you try? / 做了什么操作？
2. Did the slider move? Did the backlight change? / 滑杆和背光分别有什么变化？
3. Were other displays affected? / 其他屏幕是否受影响？

## Optional · 可选

Relevant error or reading from Displays → Diagnostics / 「显示器 → 诊断」中的相关错误或读数

For a read-only report, run `./scripts/compatibility.ps1 -Executable ./Raymere.exe` in PowerShell. Review model names before posting. List checks separately, including failures and tests skipped.

可选用上面的只读脚本，发布前核对型号。请分别记录读取、实际写入与回读、休眠唤醒、重插后的成功次数 / 尝试次数，注明有无误配。未测项请留空。
