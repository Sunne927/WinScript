# Changelog

## v2.0.0 — Pure Rust Native Rewrite
- Rebuilt the entire repository as a **100% Pure Rust** Cargo Workspace (`winscript-core`, `winscript-watcher`, `winscript-app`).
- Replaced WebView2 / HTML / CSS / JS frontend with a native Rust GUI powered by **iced 0.14** (`tiny-skia` + `crisp` + `cosmic-text` CJK shaping + smooth frame-interpolated transitions).
- Replaced PowerShell task/dialog glue with **native Windows COM (`ITaskService`)**, **Win32 Registry API**, and **`rfd` native Windows dialogs**.
- Removed all non-Rust auxiliary files (`web/`, `tools/gen_icons.py`, legacy `.ps1` helpers) for a clean 100% Rust codebase.
- Added MIT License, unit tests, and GitHub Actions CI workflow.

## v1.0.0 — Initial Release
- Decoupled standalone desktop manager (`win-script-hub.exe`) and background daemon (`blue-folder-watcher.exe`).
- Added Magpie-inspired minimalist interface, FolderPainter integration, scheduled task overview, and startup item inventory.
