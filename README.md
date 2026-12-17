# ArcGIS Pro 智能助手与项目资料库

**[下载 Windows x64 项目资料库 ZIP](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.2.0-preview.4/ArcGIS-Project-Library-0.2.0-preview.4-win-x64.zip)** · [校验文件](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.2.0-preview.4/ArcGIS-Project-Library-0.2.0-preview.4-win-x64.zip.sha256) · [下载本版源码](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/archive/refs/tags/v0.2.0-preview.4.zip) · [English](#english)

整理项目文件、保留独立备份、直接核查现有 APRX、文件 GDB 和 GeoTIFF。界面为简体中文，资料库在本机运行，无需模型账号。仅需 AI 操作地图的用户可前往[原版 MCP 助手发布页](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/tag/v0.2.0-preview.1)。

**许可范围**　新版资料库及本次新增原创内容[仅限非商业使用](LICENSE)。可免费学习、研究、修改和按许可分享。禁止转售、商业内部生产、付费交付、商业集成和收费服务。原有 MIT 代码、独立组件和第三方库保留各自许可，见[第三方声明](THIRD_PARTY_NOTICES.md)。

## 第一次使用

1. 下载 **Windows x64 项目资料库 ZIP**，完整解压到本机文件夹，双击 **ArcGIS-Project-Library.exe**。需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。源码 ZIP 需要自行编译。
2. 只检查现有成果时，直接点击“检查 APRX 或 TIFF”或“检查文件 GDB”。选择可信的文件或整个 .gdb 文件夹，等待页面显示摘要。此操作不要求先导入资料库。
3. 要整理整个项目时，先选择项目库和独立备份的存放位置，点击“＋ 选择项目，先备份再迁入”。建议用小型测试文件夹熟悉流程。先关闭占用文件的编辑程序，备份与库内副本约需两份额外空间。
4. 检查库内项目，填写分类、标签和说明。清理原位置、删除备份都需要单独确认。跨机器共享前检查工程引用，导出包可能包含原始资料和可编辑文件。

| 功能 | 本地执行内容 | 使用限制 |
| --- | --- | --- |
| 项目资料库 | 搜索、分类、说明、逐文件哈希校验、备份、恢复中断的迁入、导出 | 本地普通目录，单个项目最多 5 万个文件。锁文件、网络路径和重解析点可能阻止迁入 |
| APRX | 统计地图和失效数据源 | 工程可能访问外部数据源。检查不会修复或重写引用 |
| 文件 GDB | 遍历要素类和表，检查字段可读性 | 不做逐行质量检查 |
| TIFF / GeoTIFF | 读取尺寸和空间参考状态 | 不做像元统计或科学评价 |

**原生 GIS 检查**依赖自行安装并授权的 ArcGIS Pro 3.7 及默认 ArcPy 环境。程序通过注册表或标准安装位置检测 Pro。没有 Pro 也能整理、备份和导出普通项目。应用不附带 Esri 软件或许可。

## 优点与局限

- **直接检查，少走步骤**。选择单个成果即可查看摘要，无需复制整个工程。项目资料库和这三项检查不调用大模型，不消耗模型额度。
- **便于保留原件**。备份和库内副本分别核验，文件改变会阻止不安全的清理。大项目复制与核验仍受磁盘容量和速度影响。
- **适合多项目**。按项目保存资料说明和文件分类，不依赖特定区域参数。原生检查只说明部分结构和引用状态，无法代替专业验收。
- **当前限制**。Windows x64 中文预览版，未做发布者代码签名。未在其他 Pro 版本和全新电脑上验证。资料库和旧版 AI 助手独立运行，后者需要另外配置，在线服务可能计费。

## 校验与开发

运行前从同一发布页下载 .sha256 文件，在下载目录执行以下命令，对照哈希值。

```powershell
Get-FileHash .\ArcGIS-Project-Library-0.2.0-preview.4-win-x64.zip -Algorithm SHA256
```

资料库配置保存在 `%LOCALAPPDATA%\ArcGISProAgentCommunity\project-library.json`，资料与备份位于自行选择的目录。升级时将新版解压到新目录，并保留原有设置和资料。查看[资料库源码](library/)与[编译和测试说明](library/BUILD.md)。反馈问题时请使用虚构样例并移除真实路径、账号和业务文件。

## English

[Download Project Library for Windows x64](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.2.0-preview.4/ArcGIS-Project-Library-0.2.0-preview.4-win-x64.zip). Extract everything and run **ArcGIS-Project-Library.exe**. The Simplified Chinese desktop app needs WebView2. Organizing and backing up files requires no AI account. Native APRX, file geodatabase and TIFF checks require licensed ArcGIS Pro 3.7 with its default ArcPy environment. Open only trusted projects. Verify references before removing originals.

New original contributions are available for **noncommercial use only** under the [license](LICENSE). Pre-existing MIT rights and third-party terms are preserved. The [earlier AI assistant](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/tag/v0.2.0-preview.1) is a separate download.


## 原版 AI 助手开发资料

[原版使用与编译说明](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/blob/v0.2.0-preview.1/README.md) · [助手桌面端](apps/desktop/) · [MCP 和插件源码](src/)

独立开发的社区项目，与 Esri、OpenAI 无官方隶属关系。
