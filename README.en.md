<div align="center">

<img src="rust-app/assets/icon.png" alt="Liquid Glass Todo Widget" width="84" height="84" />

# Liquid Glass Todo Widget

A minimalist frosted-glass desktop todo widget for Windows 10/11

[Русский](README.md) | **English**

![Windows 10/11](https://img.shields.io/badge/Windows-10%2F11-0078D6?style=flat-square&logo=windows&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-000000?style=flat-square&logo=rust&logoColor=white)
[![GitHub Release](https://img.shields.io/github/v/release/moonblxde/liquid-glass-todo-widget?style=flat-square&label=Release)](https://github.com/moonblxde/liquid-glass-todo-widget/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)

</div>

## About

Liquid Glass Todo Widget is a lightweight portable task list widget for Windows 10/11. It sits cleanly on your desktop without interrupting your workflow, keeps all data local, and requires no installer.

## Features

- **Frosted glass look**: independent, smooth sliders for background darkness and blur strength.
- **Desktop layer and pin mode**: keep the widget on the desktop layer behind regular windows or pin it always on top.
- **`Win + D` resilience**: stays visible when you show the desktop or minimize all windows.
- **Projects and tasks**: organize items into project folders with a shared counter and progress bar; empty projects are preserved.
- **Drag and drop**: reorder tasks and projects or drag a task directly onto a project folder.
- **View and edit**: work comfortably with both short and long multi-line tasks inline or in a dedicated view/edit popup.
- **Quick Add (`Alt + \``)**: global hotkey popup to create tasks from anywhere (customizable in Settings -> Hotkeys).
- **Undo deletion**: quick undo bar when deleting a task, project, or clearing completed items.
- **System tray and autostart**: hide or restore from the system tray, with optional launch at Windows startup.
- **Built-in auto-update**: automatic and manual checks for new versions via GitHub Releases with file integrity verification.

## Installation

1. Download `liquid-todo-widget.exe` from the [Releases](https://github.com/moonblxde/liquid-glass-todo-widget/releases/latest) page.
2. Place the file in a folder of your choice and run it.

No installation required — it ships as a single portable executable.

## Controls

| Action | Result |
| --- | --- |
| Left-click checkbox | Toggle task completion |
| Left-click project | Open or close the project window |
| Left-click long task | Open the task viewer |
| Double-click task | Edit the task |
| Right-click task or project | Open the context menu |
| Drag and drop (left button) | Reorder tasks/projects or move a task into a project |
| `Enter` / `Shift + Enter` | Save item / insert a new line |
| `Ctrl + Backspace` / `Ctrl + Delete` | Delete previous / next word |
| `Esc` | Close the active input, editor, or menu |
| `Alt + \`` | Toggle the Quick Add popup window |
| Drag header area / window edges | Move or resize the widget |

## Data & Privacy

All tasks, projects, settings, and window bounds are stored locally on your machine in `%APPDATA%\liquid-todo-widget\`. The app has no cloud sync, accounts, or telemetry. Its only network activity is checking for and downloading updates from GitHub Releases.

## Building from Source

Requirements: Windows 10/11 and Rust (`x86_64-pc-windows-msvc` toolchain).

```powershell
git clone https://github.com/moonblxde/liquid-glass-todo-widget.git
cd liquid-glass-todo-widget
cargo build --release --manifest-path rust-app/Cargo.toml
```

The compiled executable will be located at `rust-app/target/release/liquid-todo-widget.exe`.

## License

This project is licensed under the [MIT License](LICENSE).
The bundled `Nunito` font is distributed under the SIL Open Font License 1.1.
