<!-- Written by docs/readme/make.js -->
<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <a href="README.pt-BR.md">Português (Brasil)</a> ·
  <a href="README.ja.md">日本語</a> ·
  <b>简体中文</b> ·
  <a href="README.uk.md">Українська</a>
</p>

<a href="https://rustymanager.iagoestevez.com/?lang=zh-CN"><img alt="RustyManager" src="../../docs/site/share.jpg" width="100%"></a>

<h1 align="center">照看你的电脑，只需 2.1&nbsp;MB。</h1>

<p align="center"><b>用 Rust 编写的 Microsoft PC Manager 替代品，只占用极少的内存。</b></p>

<p align="center">它清理磁盘、释放内存、管理应用，并留意启动项和安全防护。其余时间，它就在时钟旁边待命。</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>2.1 MB</h3>待命时的内存<br><sub>PC Manager: 241 MB</sub></td>
    <td align="center" width="33%"><h3>1</h3>个进程<br><sub>PC Manager: 3 个进程</sub></td>
    <td align="center" width="33%"><h3>1.9 MB</h3>磁盘占用<br><sub>PC Manager: 207 MB</sub></td>
  </tr>
</table>

<p align="center"><sub>在同一台 Windows 11 电脑上同时测量，没有打开窗口，RustyManager 的自动功能处于关闭状态。PC Manager 3.23.5。</sub></p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC&labelColor=101a3d&color=f0581f"></a>
  <a href="https://github.com/iagoesteevezz/rustyManager/releases"><img alt="下载次数" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=%E4%B8%8B%E8%BD%BD%E6%AC%A1%E6%95%B0&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11, x64 and ARM64" src="https://img.shields.io/badge/Windows%2011-x64%20%7C%20ARM64-2348e8?labelColor=101a3d">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-2348e8?labelColor=101a3d&logo=rust">
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-2348e8?labelColor=101a3d"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="下载 Windows 版" src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD%20Windows%20%E7%89%88-f0581f?style=for-the-badge"></a>
  <a href="https://rustymanager.iagoestevez.com/?lang=zh-CN"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="赞助" src="https://img.shields.io/badge/%E8%B5%9E%E5%8A%A9-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="请我喝杯咖啡" src="https://img.shields.io/badge/%E8%AF%B7%E6%88%91%E5%96%9D%E6%9D%AF%E5%92%96%E5%95%A1-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="主页、存储和电脑体检（示例数据）" src="../../docs/site/home-zh-CN.webp" width="32%">
  <img alt="" src="../../docs/site/storage-zh-CN.webp" width="32%">
  <img alt="" src="../../docs/site/health-zh-CN.webp" width="32%">
</p>
<p align="center"><sub>主页、存储和电脑体检（示例数据）</sub></p>

## 功能

- **一目了然.** 正在使用的内存、旧的临时文件，以及如何处理。<br><sub>电脑体检 · 加速 · 自动加速 · 各应用使用时间</sub>
- **存储.** 看看是什么占满了磁盘，腾出空间。<br><sub>深度清理 · 磁盘占用 · 大文件 · 重复文件 · 下载的文件</sub>
- **应用.** 正在运行的、随 Windows 启动的，以及不再使用的。<br><sub>进程 · 启动应用 · 卸载应用 · 残留文件</sub>
- **防护.** Windows 的状态，以及为什么上不了网。<br><sub>病毒扫描 · Windows 更新 · 连接检查 · 网速测试 · 驱动程序 · 弹窗 · 任务栏</sub>
- **工具.** 触手可及的小工具。<br><sub>截取屏幕 · 识别屏幕文字 · 桌面工具栏 · 选中文字的工具 · 你自己的链接</sub>

支持九种语言，浅色和深色。可以在设置中查找、校验并安装新版本。

## 它来检查，你来决定。

- **删除之前先给你看.** 体检和深度清理会列出可以删除的内容及其大小。在你确认之前，什么都不会被删除。
- **你的文件会进回收站.** 大文件、重复文件和下载的文件都可以从那里恢复。
- **启动应用只是关闭，不会移除.** 它使用与任务管理器相同的开关，所以在两边都能重新打开。
- **不碰 Windows.** 它从不提供关闭 Windows 自身进程的选项，只有操作确实需要时才会请求管理员权限。
- **关于内存，实话实说.** 加速会删除旧的临时文件，并收回应用没有在用的内存。应用需要时会再次占用，第一次使用时 RustyManager 会向你说明。

## 下载

1. 从最新版本下载 `RustyManager-…-x64.exe`；如果电脑使用 ARM 处理器，请下载 `arm64` 文件。
2. 打开它。无需安装，也不需要管理员权限。
3. 如果想每天都用，请在设置中开启随 Windows 启动。新版本也可以在那里安装。

> [!NOTE]
> 对于新的下载，Windows 可能会发出提醒：**更多信息 › 仍要运行**。无需账户，没有广告，没有遥测。

> [!IMPORTANT]
> **请只从本仓库的[发布页](https://github.com/iagoesteevezz/rustyManager/releases)下载 RustyManager。** GitHub 会在每个文件旁显示其 SHA-256。

每个版本都由 GitHub 从这份代码构建。要验证你的文件：

```sh
gh attestation verify RustyManager-0.4.0-x64.exe -R iagoesteevezz/rustyManager
```

**如何移除：** 在设置中关闭随 Windows 启动，右键单击图标并退出，然后删除该文件。不会有任何东西继续运行。你的设置保存在 `%LOCALAPPDATA%\RustyManager`，也可以一并删除。

有问题或有想法？请用你喜欢的语言[告诉我们](https://github.com/iagoesteevezz/rustyManager/issues/new/choose)。

## 自行构建

需要 `stable-x86_64-pc-windows-gnullvm` 工具链的 Rust 和 [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw)。在 Git Bash 中：

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

---

[更新日志](../../CHANGELOG.md) · [MIT](../../LICENSE)

<sub>MIT 许可证。RustyManager 是独立项目，与 Microsoft 无关。Windows 和 PC Manager 是 Microsoft 的商标。图片中为示例数据。</sub>
