# LLM → ArcGIS 成果工作台

用自然语言描述想要的地图或分析结果。模型生成一份可读的 JSON 方案，你确认数据、范围和输出，本机 ArcPy 创建真实的 ArcGIS 文件。

**[下载 Windows x64 版](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.3.0/ArcGIS-Outputs-0.3.0-win-x64.zip)**　·　[SHA-256](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.3.0/ArcGIS-Outputs-0.3.0-win-x64.zip.sha256)　·　[使用说明](outputs/README.md)　·　[源码 ZIP](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/archive/refs/tags/v0.3.0.zip)　·　[English](#english)

需要已授权的 **ArcGIS Pro 3.7** 及其默认 Python 环境。无需安装 MCP、插件或启动地图会话。桌面为简体中文，发布程序未签名，运行前请核对下载来源与校验值。

## 从一句话到一套成果

> 为每个示例街区生成 120 米缓冲区，不融合。用青绿色，保留可编辑工程、文件数据库、统计摘要、PDF 和 PNG。

![本机 ArcPy 实际导出的 120 米缓冲区布局，9 个虚构街区](outputs/sample.png)

上图来自内置合成示例。运行后可在 ArcGIS Pro 继续编辑工程和布局。输出内容有不同用途。

| 你已有的输入 | 可以要求模型规划的任务 | 本机生成 |
| --- | --- | --- |
| SHP 或文件 GDB 中的一个要素类 | 点、线、面分布图，或逐要素测地缓冲 | APRX、文件 GDB，可加 PDF、PNG、CSV |
| TIFF / GeoTIFF | 栅格分布图和尺寸、波段摘要 | APRX、TIFF 副本，可加 PDF、PNG、CSV |
| 已有 APRX 中的一个布局 | 指定分辨率，保留原始版式导出 | PDF、PNG 或两者 |
| 暂时没有数据 | 运行内置 9 个虚构面示例 | 一套可打开检查的示例成果 |

## 三步开始

1. **完整解压**，双击 `ArcGIS-Outputs.exe`。首次可保留合成示例、选择输出目录、预览并确认。这个演示不调用模型。
2. **换成自己的数据和需求**。点击“复制给任意 LLM”，把提示词交给常用模型，再粘贴返回的 JSON。也可以点“连接模型生成方案”，填写兼容 Chat Completions 的完整地址、模型名和可选密钥。确认后只发送一次，模型服务需自行准备。
3. **核对后生成**。在右侧检查操作、距离、配色、分辨率和交付格式。确认后创建全新目录，完成后在 `verified.json` 查看程序核验记录。请人工核对图面、单位和数据。

### 数据与额度

- 模型负责理解需求和拟定方案。本地程序校验参数、计算、制图、导出和核验，无需模型反复轮询。可复用同一方案处理其他输入。
- 模型接口仅收到提示词、数据类型、自己填写的需求和请求参数。请勿在需求里写入文件路径、敏感字段或密钥。启用直连后按自己的服务条款计费。复制粘贴和本地示例无需配置 API 密钥。
- 仅允许规定操作。模型不能指定本地路径、执行任意脚本或提交 SQL。已有 APRX 可能引用远程服务，仅打开可信资料。成果目录可能保留地理数据、属性和元数据，分享前请自行检查。
- 本版针对单图层制图、缓冲分析与已有布局导出。复杂叠加、任意地理处理、专项模型标定和科学验收没有自动化。CSV 为结构摘要，不能当作业务统计报告。

[终端入口与方案规范](outputs/README.md) · [示例 JSON](outputs/example.json) · [问题反馈](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/issues)

## 许可与其他组件

新增工作台和项目资料库的原创部分适用[非商业使用许可](LICENSE)。允许在许可范围内免费学习、研究、修改和分享，禁止商业内部生产、付费交付、销售及收费服务等。历史 MIT 授权与第三方许可继续有效，见[第三方说明](THIRD_PARTY_NOTICES.md)。仓库保留[项目资料库源码](library/)和原有[助手及桥接源码](src/)，它们不是新工作台的运行依赖。独立社区项目，与 Esri、OpenAI 无官方隶属关系。

## English

[Download the Windows x64 ZIP](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/releases/download/v0.3.0/ArcGIS-Outputs-0.3.0-win-x64.zip). Extract all files and open **ArcGIS-Outputs.exe**. Requires licensed ArcGIS Pro 3.7 with its default ArcPy environment. No MCP server or add-in is required. Try the built-in synthetic example, or ask your preferred LLM for a JSON plan. Review the plan before creating a new output folder.

Supported tasks include single-layer mapping from vector or raster inputs, per-feature geodesic buffers, and exporting an existing APRX layout. The app creates real project files and verifies outputs locally. The UI is in Simplified Chinese. Original additions are for **noncommercial use only**. Existing MIT grants and third-party licenses remain in effect.
