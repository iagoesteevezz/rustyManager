<!-- Written by docs/readme/make.js -->
<p align="center">
  <b>English</b> ·
  <a href="docs/readme/README.es.md">Español</a> ·
  <a href="docs/readme/README.fr.md">Français</a> ·
  <a href="docs/readme/README.de.md">Deutsch</a> ·
  <a href="docs/readme/README.it.md">Italiano</a> ·
  <a href="docs/readme/README.pt-BR.md">Português (Brasil)</a> ·
  <a href="docs/readme/README.ja.md">日本語</a> ·
  <a href="docs/readme/README.zh-CN.md">简体中文</a> ·
  <a href="docs/readme/README.uk.md">Українська</a>
</p>

<a href="https://rustymanager.iagoestevez.com/"><img alt="RustyManager" src="docs/site/share.jpg" width="100%"></a>

<h1 align="center">Your PC, looked after in 2.1&nbsp;MB.</h1>

<p align="center"><b>An alternative to Microsoft PC Manager, written in Rust to use a fraction of the memory.</b></p>

<p align="center">It cleans the disk, frees memory, manages apps and watches over startup and protection. The rest of the time it waits next to the clock.</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>2.1 MB</h3>of memory while it waits<br><sub>PC Manager: 241 MB</sub></td>
    <td align="center" width="33%"><h3>1</h3>process<br><sub>PC Manager: 3 processes</sub></td>
    <td align="center" width="33%"><h3>1.9 MB</h3>on disk<br><sub>PC Manager: 207 MB</sub></td>
  </tr>
</table>

<p align="center"><sub>Measured at the same time on one Windows 11 PC, with no window open and RustyManager's automatic features off. PC Manager 3.23.5.</sub></p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/iagoesteevezz/rustyManager?label=Latest%20version&labelColor=101a3d&color=f0581f"></a>
  <a href="https://github.com/iagoesteevezz/rustyManager/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/iagoesteevezz/rustyManager/total?label=Downloads&labelColor=101a3d&color=2348e8"></a>
  <img alt="Windows 11, x64 and ARM64" src="https://img.shields.io/badge/Windows%2011-x64%20%7C%20ARM64-2348e8?labelColor=101a3d">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-2348e8?labelColor=101a3d&logo=rust">
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-2348e8?labelColor=101a3d"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/rustyManager/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download%20for%20Windows-f0581f?style=for-the-badge"></a>
  <a href="https://rustymanager.iagoestevez.com/"><img alt="rustymanager.iagoestevez.com" src="https://img.shields.io/badge/rustymanager.iagoestevez.com-2348e8?style=for-the-badge"></a>
  <br>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <a href="https://rustyard.store/apps/rustymanager/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <img alt="Home, Storage and Health check, with sample data" src="docs/site/home-en.webp" width="32%">
  <img alt="" src="docs/site/storage-en.webp" width="32%">
  <img alt="" src="docs/site/health-en.webp" width="32%">
</p>
<p align="center"><sub>Home, Storage and Health check, with sample data</sub></p>

## What it does

- **At a glance.** Memory in use and old temporary files, and what to do about them.<br><sub>Health check · Boost · Smart boost · Time in each app</sub>
- **Storage.** See what fills the disk and make room.<br><sub>Deep cleanup · What fills the disk · Large files · Duplicate files · Downloaded files</sub>
- **Apps.** What is open, what starts with Windows, and what you no longer use.<br><sub>Processes · Startup apps · Uninstall apps · What they leave behind</sub>
- **Protection.** The state of Windows, and why the Internet is not working.<br><sub>Virus scan · Windows Update · Connection check · Speed test · Drivers · Pop-ups · Taskbar</sub>
- **Tools.** Small things within reach.<br><sub>Capture the screen · Read text on the screen · Desktop bar · Tools for selected text · Your own links</sub>

In nine languages, light and dark. New versions are found, checked and installed from Settings.

## It looks. You decide.

- **You see it before it goes.** Health check and Deep cleanup show what can be deleted and how big it is. Nothing goes until you confirm.
- **Your files go to the Recycle Bin.** Large files, duplicates and downloads can be brought back from there.
- **Startup apps are switched off, not removed.** It uses the same switch as Task Manager, so you can turn them on again from either.
- **Windows is left alone.** It never offers to close Windows' own processes, and asks for an administrator only when an action needs one.
- **Plain words about memory.** Boost deletes old temporary files and takes back memory that apps are not using. Apps ask for it again when they need it, and RustyManager tells you so the first time.

## Download

1. Download `RustyManager-…-x64.exe` from the latest release, or the `arm64` one for a PC with an ARM processor.
2. Open it. There is nothing to install, and it does not ask for an administrator.
3. To have it there every day, turn on starting with Windows in Settings. New versions install from there too.

> [!NOTE]
> Windows may warn you about a new download: **More info › Run anyway**. No account, no ads, no telemetry.

> [!IMPORTANT]
> **Download RustyManager only from this repository's [Releases](https://github.com/iagoesteevezz/rustyManager/releases).** GitHub shows the SHA-256 of each file next to it.

GitHub builds every release from this code. To check yours:

```sh
gh attestation verify RustyManager-0.4.0-x64.exe -R iagoesteevezz/rustyManager
```

**To remove it:** switch off starting with Windows in Settings, right-click its icon and choose Exit, and delete the file. Nothing of it keeps running. What you chose is in `%LOCALAPPDATA%\RustyManager`, and you can delete that too.

Something does not work, or you have an idea? [Tell us](https://github.com/iagoesteevezz/rustyManager/issues/new/choose) in the language you prefer.

## Build it

Rust with the `stable-x86_64-pc-windows-gnullvm` toolchain and [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). In Git Bash:

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

---

[Changes](CHANGELOG.md) · [MIT](LICENSE)

<sub>MIT license. RustyManager is an independent project, not affiliated with Microsoft. Windows and PC Manager are trademarks of Microsoft. The pictures show sample data.</sub>
