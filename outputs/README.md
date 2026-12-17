# LLM → ArcGIS 成果工作台

输入自然语言需求，由模型生成结构化方案，用户在本地核对后交给 ArcPy 运行。桌面版与终端版共享方案校验、数据指纹和生成流程。不需要 MCP、Add-In、云端文件中转或常驻服务。

## 使用

Windows x64。需要可用的 ArcGIS Pro 3.7 授权、默认 arcgispro-py3 环境与 Tk。下载包完整解压后双击 ArcGIS-Outputs.exe。源码用户可在 ArcGIS Pro Python 命令提示符中切换到本目录，运行 `python -I -B -X utf8 desktop.py`。

1. 初次体验保留“合成示例”，选择输出位置，检查右侧内置示例，点击“预览范围并确认生成”。演示会在本地创建 9 个虚构面和 120 米测地缓冲区，不发送模型请求。
2. 使用自己的资料时，在左侧选择 SHP、文件型 GDB、TIFF 或 APRX。GDB 填要素类名或 `数据集名/要素类名`，APRX 填一个完整的布局名。只打开可信的本机文件。工程可能含外部数据源，文件选择不代表对外部连接的安全审计。
3. 具体写出成果类型、距离、标题、配色、格式和分辨率。修改需求会清空旧方案。没有主动请求模型时，右侧显示或载入的是本地示例。
4. **已有对话工具**可点“复制给任意 LLM”，检查内容后发给模型，将回复粘贴回来。**直连接口**可点“连接模型生成方案”，填写完整的 Chat Completions 兼容 URL、模型名和可选密钥，检查并确认本次请求。默认 URL 指向回环服务，需要自行准备模型。只允许 HTTPS 和本机 HTTP，不跟随重定向。单次发送，不自动重试，不自动猜测其他接口。
5. 选择输出位置。核对方案中的操作、单位、格式、数据源和新目录，再确认本次生成。只有写出 verified.json 的任务通过了程序核验。已有目录不会覆盖，失败的部分文件留在本机供检查。再次点击将创建新任务。

## 让模型做什么

模型收到必要的方案约束、数据类型和你填写的需求。请勿在需求中写入敏感信息、文件路径、密钥或原始数据。直连接口还收到模型名与生成参数，认证密钥仅用于本次请求头，不存盘。模型服务商可按其条款保留或计费。用户自行选择的本机路径、图层与布局名称、原文件和分析结果不会由程序自动发给模型。

可把这句话和程序生成的约束一起交给模型。

> 为每个点生成 500 米测地缓冲区，不融合。标题为服务半径示意图。用靛蓝色，保留可编辑工程、数据库、摘要表和 300 dpi PDF。

```json
{"title":"服务半径示意图","action":"buffer","meters":500,"theme":"blue","dpi":300,"outputs":["aprx","gdb","csv","pdf"]}
```

| 输入 | 允许的动作 | 输出 |
| --- | --- | --- |
| 合成示例、SHP、文件 GDB 内的点线面 | map 原要素制图，buffer 逐要素测地缓冲，不融合 | 新建 map.aprx 及 data.gdb，可选 PDF、PNG、CSV |
| TIFF 或 GeoTIFF | map 单栅格制图，颜色主题用于版面，栅格使用默认渲染 | map.aprx 及 raster.tif 副本，可选 PDF、PNG、CSV |
| APRX 内的指定布局 | export 按已有布局导出，保留图面与标题 | PDF、PNG，可任选其一或两者 |

- 只接受表中动作和 [example.json](example.json) 中六个键。buffer 的 meters 为 1 至 100000 的整数米，其他任务为 0。dpi 可选 150、200、300。theme 可选 jade、blue、clay。已有布局使用 jade 占位。短标题用中英文、空格、数字和括号，最多 24 个字符。
- 模型不能提交磁盘路径、代码、SQL、任意工具名或变更源工程的指令。生成新地图时自动包含 APRX 与数据副本，完整清单见最终预览。新建 A4 布局的比例数字对应导出时的地图范围，后续人工缩放需要更新。CSV 为要素数、几何类型或栅格尺寸、波段数与坐标系等摘要。
- 专业评价、分类阈值推断、跨图层叠加、批量出图和修复失效引用不在本版范围内。工作台不提供像元级或科学结论验收。输入要素需有可用的空间参考。布局含失效数据源时停止导出。
- 工程目录可能含 .atbx、GDB、栅格附属文件、原字段及地理处理元数据。避免只移动 APRX，分享前请检查数据、路径和敏感内容。已有工程的文件指纹只绑定 APRX 本身，外部图层仍可能变化。运行时请关闭其他编辑会话。
- 输出默认在所选目录的新子目录中。程序会重开新建 APRX，核对布局、图层引用及主要成果格式和文件指纹。已有布局导出不生成新工程。核验通过后仍需人工检查图面、单位、来源、统计含义和精度。

## 本地终端与其他客户端

将模型回复保存为 UTF-8 JSON。用 ArcGIS Pro Python 命令提示符进入本目录，指定已存在的本地输出目录。首次仅打印方案和指纹，不写成果。实际执行需要在交互式终端核对并输入当次验证码。不要让模型代替人确认或接管终端。

```powershell
python -I -B -X utf8 cli.py --kind demo --plan example.json --output "C:\GIS\out"
python -I -B -X utf8 cli.py --kind demo --plan example.json --output "C:\GIS\out" --run
python -I -B -X utf8 cli.py --kind vector --input "C:\GIS\city.gdb" --member stops --plan work.json --output "C:\GIS\out"
```

## 开发与验证

`plans.py` 负责 LLM 协议和严格解析，`desktop.py` 与 `cli.py` 为入口，`session.py` 仅启动固定的 `worker.py`，`engine.py` 负责 ArcPy 生成与核验。独立子进程消除跨项目图层锁和环境残留。没有后台外发或遥测。模型接口不兼容时，可使用复制粘贴方式。

在本目录运行 `python -B -X utf8 -m unittest test_outputs`。测试只使用临时数据和本机模拟接口。Windows 发布结构为根目录 EXE、许可和说明，以及 app 文件夹中的程序源文件和空白地图模板。编译启动器时从本目录运行以下 PowerShell 命令。

```powershell
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /codepage:65001 /optimize+ /r:System.Windows.Forms.dll /out:ArcGIS-Outputs.exe launcher.cs
```

`ArcGIS-Outputs.exe --self-test` 使用隐藏窗口加载示例、检查 ArcPy 和桌面环境，退出码 0 表示通过。不会执行模型请求或创建成果。需要 .NET Framework 4.x 与本机 Pro 安装注册信息或标准安装位置。程序未签名，运行前请核对分发来源与校验值。
