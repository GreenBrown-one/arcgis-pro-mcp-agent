# 编译独立资料库

仓库根目录下的 `library/` 是 Windows x64 资料库。需要 Rust MSVC、Windows SDK、Visual Studio C++ Build Tools、Node.js 与 npm。请在 PowerShell 中从仓库根目录运行。

```powershell
Set-Location library
npm.cmd ci
npm.cmd run build
npm.cmd test
cargo test --release --locked --features tauri/custom-protocol --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --lib --test project_library
cargo build --release --locked --features tauri/custom-protocol --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
```

默认产物在 `src-tauri/target/x86_64-pc-windows-msvc/release/`。发布时将 `arcgis-pro-agent-desktop.exe` 重命名为 `ArcGIS-Project-Library.exe`，另附 `project-library-cli.exe`、START-HERE.txt、根目录的 README.md、LICENSE、THIRD_PARTY_NOTICES.md 和 licenses 目录。不要附带调试符号、真实工程、账户设置或第三方 GIS 运行库。

`src-tauri/src/check_gis.py` 由 Rust 直接嵌入，只在用户通过本机选择器选定文件后交给 ArcGIS Pro 3.7 的默认 Python 解释器。APRX、GDB 与 TIFF 的检查依赖 ArcPy。项目资料库基本功能没有此依赖。资料库的配置独立于 AI 助手。源项目清理和备份删除需要分别确认。

检查构建结果时可运行 `ArcGIS-Project-Library.exe --verify-embedded-ui` 并检查退出码。CLI 支持 configure、import、list、scan、update 和 classify，运行时可用 `--settings` 指向单独的设置文件。详细参数见 [CLI 入口](src-tauri/src/bin/project-library-cli.rs)。
