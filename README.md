<p align="center"><img src="assets/logo.svg" width="96" alt=""></p>
<h1 align="center">RustyManager</h1>

A Windows 11 app, written in Rust, that lives next to the clock and looks after the PC. One `.exe`, no installer, no telemetry.

![Home, Storage and Health check, with sample data](docs/images/panel.png)

## Download

Get the `.exe` from [Releases](https://github.com/iagoesteevezz/rustyManager/releases/latest) and open it. Its icon stays next to the clock. Windows may ask before opening it the first time: choose **More info** and **Run anyway**.

GitHub builds every release from this code. To check yours: `gh attestation verify RustyManager-0.2.0-x64.exe -R iagoesteevezz/rustyManager`.

## What it does

- **Health check:** looks at old files, startup apps and protection, and you choose what to do.
- **Boost:** deletes old temporary files and takes back memory that apps are not using. Windows gives it to them again when they need it.
- **Storage:** what fills the disk, deep cleanup, large files, duplicates and downloads.
- **Apps:** processes, startup apps and uninstalling.
- **Protection:** antivirus, updates, network, drivers, pop-ups and the taskbar.
- **Tools:** capture a part of the screen or its text, and a small bar for the desktop.

In English and Spanish, light and dark. New versions are found, checked and installed from Settings.

## What to expect

- **Light:** 2.1 MB of private memory while it waits next to the clock, measured on Windows 11.
- **Nothing is deleted by surprise:** Cleanup and Health check show what would go and ask first. What works on its own starts switched off.
- **Windows is left alone:** its processes are never offered for closing, and an administrator is asked for only when an action needs one.

More: [what Microsoft PC Manager does and how this differs](docs/PC-MANAGER.md), [how it is built](docs/PLAN.md) and [changes](CHANGELOG.md), the first two in Spanish. RustyManager is not made by Microsoft nor related to it.

## Build

Rust with the `stable-x86_64-pc-windows-gnullvm` toolchain and [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw). In Git Bash:

```sh
. ./env.sh
cargo build --release --locked
cargo test --locked
```

## License

[MIT](LICENSE)
