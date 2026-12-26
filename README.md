# WinScript

**100% Pure Rust** Windows-native script, independent background daemon, and scheduled task manager — built with `iced 0.14` (`wgpu` low-power DX12 GPU + `tiny-skia` fallback + native Windows 11 DWM rounded corners), native Win32 COM (`ITaskService`), and Win32 Registry APIs. Zero WebView2, zero JavaScript/HTML/CSS, zero Python, zero PowerShell glue.

> **Core philosophy**: strict decoupling between the **manager UI** and **background scripts**. Closing `WinScript` exits the manager cleanly (0 MB RAM by default) without affecting any independent background daemon or Windows Scheduled Task.

## Highlights

- **100% Pure Rust GUI (`iced 0.14` + `tiny-skia`)**: Magpie-inspired airy neutral minimalism, frameless 46px titlebar, grouped sidebar, crisp Lucide vector icons, Light & Dark themes, `HarmonyOS Sans SC` + `JetBrains Mono` typography, and smooth frame-interpolated drawer/modal transitions (0% idle CPU).
- **Independent Background Daemon (`blue-folder-watcher.exe`)**: Standalone ~340 KB Rust binary (~1.4 MB private RAM) watching configured directories via `notify` (`ReadDirectoryChangesW`) and automatically applying your FolderPainter icon/preset to newly created folders.
- **Native Windows System Inspection (Zero Subprocess Glue)**:
  - **Scheduled Tasks**: Enumerated, enabled/disabled, triggered, and registered via native Windows COM (`ITaskService` / `windows` crate).
  - **Startup Items**: Read directly via Win32 Registry API (`RegOpenKeyExW` / `RegEnumValueW`) and Startup folders (`< 1ms`).
  - **File & Folder Pickers**: Native Windows Common Item Dialog via `rfd`.
- **Daily Script Workflow**: Unified scripts directory with one-click scan & import, slide-over detail drawer (run output, auto-refreshing log tail with clear, source preview), keyboard shortcuts (`Ctrl+N`, `Ctrl+R`, `Ctrl+,`, `Esc`), and an optional minimalist 3-item system tray (`打开` / `桌面补蓝` / `退出`).

## Workspace Architecture

```text
crates/
├── winscript-core/     # Reusable native Windows management library
│   ├── engine.rs       # High-level ScriptEngine facade
│   ├── store.rs        # JSON / JSONL persistence (settings, scripts, watcher, runs)
│   ├── models.rs       # Strongly typed domain models
│   ├── win_tasks.rs    # Native Windows Task Scheduler COM (ITaskService)
│   ├── win_registry.rs # Direct Win32 Registry & Startup folder scanner
│   ├── win_process.rs  # Win32 process inspection, termination & script runner
│   └── folder_painter.rs # FolderPainter CLI integration
├── winscript-watcher/  # Standalone blue-folder-watcher.exe daemon
└── winscript-app/      # Pure Rust iced 0.14 desktop UI & system tray
```

## Build from Source (Windows MSVC)

Requirements: Rust 1.88+ (`x86_64-pc-windows-msvc`) with Visual Studio C++ Build Tools.

```powershell
# Run tests & clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build optimized release binaries
cargo build --workspace --release

# Copy executables to workspace root
Copy-Item target\release\win-script-hub.exe .\win-script-hub.exe -Force
Copy-Item target\release\blue-folder-watcher.exe .\blue-folder-watcher.exe -Force
```

Run `.\win-script-hub.exe` to open WinScript.

## License

[MIT](./LICENSE)
