# Windows x64 release checklist · 发布清单

**Maintainers** — Build from a clean Git checkout on Windows x64. Use Node.js 24, stable MSVC Rust with Clippy and rustfmt, Windows SDK, WebView2, Chrome, PowerShell 7.3+ and full 7-Zip. See [build prerequisites](../CONTRIBUTING.md#build-on-windows). The commands below produce review files only. Never upload the entire artifacts or target directory.

## 首次公开之前

- 检查提交作者和邮箱。需要保护邮箱时，从 GitHub 邮箱设置复制帐号专属的 [noreply 地址](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address)，在首次提交前配置本仓库。检查暂存内容和将要公开的历史。
- 复核 [MIT](../LICENSE) 署名、山水插画和图标来源、[第三方声明](../src-tauri/THIRD-PARTY.txt)。依赖升级时使用锁文件重新收集声明，检查新增条款和源码获取方式。保留 MPL 组件对应版本源码的可用副本。
- 审阅中英文首页、全部截图和动图，以及公开测量报告中的型号、系统版本、时钟和任务栏。检查 [安全说明](../SECURITY.md)，在仓库设置中启用私密漏洞报告和可用的密钥扫描。不要把真实配置、未脱敏的诊断或签名证书提交到仓库。
- 同步 npm、Cargo、Tauri、锁文件、首页版本与安装包名称。历史测试记录保留原版本和原哈希。确认 GitHub 仓库地址和首个 Release 可访问后，再给两个首页添加直接下载链接。

## 构建与验证

在仓库根目录用 PowerShell 运行。每步成功后再继续。首次审查允许尚无提交的工作区，正式候选包应从干净的发布提交重建。

```powershell
npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
npm run preflight
npm run notices -- --check
npm audit
cargo audit --file src-tauri/Cargo.lock
npm run verify
npm run test:gallery
npm run release
.\scripts\bench.ps1 -Runs 5
.\scripts\package.ps1 -Versioned
```

- 依赖审计需要单独安装 cargo-audit。复核所有告警，可用 `cargo tree --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -e normal,build` 区分实际构建与其他平台依赖。更新依赖后执行 `npm run notices` 并审阅差异。
- 使用 `npm run release` 保留 Cargo 锁和路径映射。打包脚本支持 `-SevenZip` 指定完整版 `7z.exe`，会解包 NSIS、比对许可和主程序、扫描路径、验证两个模拟设备，并逐文件核对 ZIP。版本一致不保证二进制来自当前提交，发布前必须重新构建。
- 当前流程面向未签名构建。签名前请先按 [Tauri 签名指南](https://v2.tauri.app/distribute/sign/windows/) 配置受保护的签名环境，适配打包校验以验证两个主程序和安装程序的签名。签名后重新生成哈希。SHA-256 可核对下载内容，无法单独证明发布者身份。

## 手工验收与发布

1. 在干净 Windows 虚拟机中用普通用户测试安装、缺少 WebView2 时的提示、首次启动、托盘、控制中心、退出、卸载和重装。验证用户数据保留或清理行为。测试旧 LumaTray 升级时先关闭旧版自启动，检查旧快捷方式、重复安装项与设置迁移。
2. 解压免安装版，测试含中文和空格的路径、模拟双屏和退出。单独记录实机 DDC/CI、HDR 切换恢复、睡眠唤醒结果。不要将模拟结果当作硬件验证。
3. [Windows 工作流](../.github/workflows/windows.yml) 在 PR、main、版本标签和手动运行时检查构建。手动运行和匹配版本的标签会保存七天的审核附件。它没有发布权限。正式发布前复核同一提交的测试结果、依赖审计和人工验收。
4. 在与提交对应的 `vX.Y.Z` 标签建立草稿，说明 Windows x64、签名状态、旧版迁移、已知硬件限制和校验方法。只从同一批构建的 `artifacts/<version>/` 选择下表四个附件。不要把单独的 Raymere.exe 或调试文件上传。
5. 核对草稿附件和下载哈希，确认无误后再公开。在两个首页复查动图、语言跳转与下载入口，并保存发布提交、构建记录和 SHA-256。

| File | Purpose |
| --- | --- |
| `Raymere_X.Y.Z_x64-setup.exe` | Per-user NSIS installer |
| `Raymere_X.Y.Z_x64-portable.zip` | Executable, notices, instructions and utilities |
| `Raymere_X.Y.Z_source.zip` | Source, assets, tests, lockfiles and build scripts |
| `SHA256SUMS.txt` | SHA-256 for the three files above |
