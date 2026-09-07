# GeoVault 本地保密模块：接入与扩展

本模块针对“本地源码已有其他模型新增功能”的情况交付。**不要用此分支替换你的本地项目，也不要直接覆盖本地调度器。** GitHub 参考基线为 `c119b9c679d0dae77f75c05a4c6343f077cdadae`；尚未读取、合并或测试你的本地新版源码。

## 已实现的边界

`ArcGISProAgent.GeoVault` 为独立 .NET 8 类库，不依赖 ArcGIS SDK、MCP SDK、Tauri、OpenAI 或特定云模型 SDK。它仅依赖现有 `ArcGISProAgent.Contracts` 和 Microsoft DPAPI 包。可由 .NET 10 的 ArcGIS 插件引用。

```mermaid
flowchart TD
  A["匿名 MCP 请求"] --> B["GeoVaultHost：项目与会话"]
  B --> C["输入校验与句柄恢复"]
  C --> D["你的现有 ArcGIS 调度器"]
  D --> E["分类脱敏与 Utility Guard"]
  E --> F["字段白名单与密文保存"]
  F --> G["匿名 MCP 返回值"]
  C -->|"未适配或句柄无效"| X["拒绝"]
  E -->|"失败"| X
  F -->|"失败"| X
```

入口在 ArcGIS 插件内部，原始 GIS 对象、真实 URI、字段名和映射不进入 MCP 进程。模型只持有 `H_` 加 48 位十六进制随机字符的句柄。服务端从已签发的映射中恢复对象，不接受模型提交真实 URI 或要求解密的自由文本。

原有 17 个 MCP 工具的方法签名保持不变。默认保密模式只放行以下 7 个底层操作；`connection.health` 的能力清单只声明这 7 项。MCP 工具清单仍有旧工具，调用其余工具会得到 `privacy_blocked`，不会执行原始查询。

| 操作 | 云端可见 | 留在本地 |
| --- | --- | --- |
| `connection.health` | 静态协议、受支持能力、连接状态 | 项目名、地图名、运行时版本细节 |
| `context.describe` | 项目/视图句柄、种类、是否活动/修改 | 真实名称、路径、坐标范围 |
| `layers.list` | 图层句柄、层级、受限类型、可见状态 | URI、名称、长名称 |
| `layers.describe` | 句柄、受限几何类别/连接状态 | 数据源、路径、CRS、精确要素数 |
| `layers.fields` | 字段句柄、受限字段类型、布尔属性 | 字段名、别名、Domain 名 |
| `map_view.activate` | 匿名视图句柄、成功状态 | 真实视图 URI |
| `map_view.zoom_to_layer` | 匿名图层句柄、成功状态 | 空间范围和坐标 |

属性查询、空间查询返回明细、计数、选择信息、按坐标缩放及未适配的新操作默认拒绝。它们仍可在本地 ArcGIS 中使用。仓库原版也尚未实现 buffer、栅格分析、导出等操作；GeoVault 不虚构这些功能。你本地新增的此类操作可以通过适配器逐个接入。

## 接入本地新版：最少改动

1. 先在**你本地最新源码**建立一个功能分支或备份；记录已有测试结果。
2. 从接入包添加 `src/ArcGISProAgent.GeoVault/`、`tools/GeoVault.Admin/`、`tests/ArcGISProAgent.GeoVault.Tests/`、`scripts/Test-GeoVault.ps1` 和本文档。已有同名文件时先比较内容，不覆盖。
3. 在你现有 Add-In 项目中添加一个项目引用：

```xml
<ProjectReference Include="..\ArcGISProAgent.GeoVault\ArcGISProAgent.GeoVault.csproj" />
```

4. 添加参考文件 `src/ArcGISProAgent.AddIn/GeoVaultDispatchBoundary.cs`，或将等价逻辑接到你当前的调度入口。若本地类名不同，只需调整该文件对调度器的调用。
5. 将命名管道服务中唯一的原始 `dispatcher.DispatchAsync` 替换为 `privacyBoundary.DispatchAsync`。保留你现有的日志、取消、状态和新增业务逻辑，并在服务真正退出后释放 boundary。参考分支对 `AgentModule.cs` 的 diff 展示了这一接线。
6. 查找所有其他输出通道：直连 HTTP、第二条命名管道、自定义 MCP、截图、导出文件、桌面端自动拼接上下文。它们必须经过同一边界或被禁用。**仅接入这一个入口，不能证明看不到的本地新出口都已覆盖。**
7. 如果本地修改过 Contracts 字段或类型，把结构转换放到适配器/边界文件中。不要回退或替换你本地的 Contracts 文件。
8. 运行安全测试与本地原有测试，再进行 Windows/ArcGIS 冒烟验收。只有通过后才生成生产秘密。

接入包的 `integration/reference-wiring.patch` 只针对上述 GitHub 基线，用于阅读对照。必须先 `git apply --check`；失败时人工合并，禁止 `--reject` 后忽略冲突，更不要 reset 本地项目。

## 后续模型如何增加功能

公开扩展接口为 `IPrivacyOperationAdapter`，版本 `ContractVersion = 1`。接口包含：

| 接口 | 职责 |
| --- | --- |
| `Capability` | 声明一个确定的底层操作及风险信息 |
| `PublicOutputProperties` | 在代码中声明固定输出字段名，禁止用真实字段名生成键 |
| `Rehydrate` | 严格验证匿名输入，只从本地 Vault 恢复正确种类、父对象范围的句柄 |
| `Sanitize` | 将本地计算结果转换成最小公开结构 |
| `ValidateUtility` | 在本地比较原始与脱敏结果；失败返回 false 或抛出异常 |

将经过审核的适配器显式传给 `new GeoVaultHost(directory, adapters: [...])` 即可。**不需要改变原始业务调度器和 GeoVault 的分发 switch。** 不支持从模型输出、任意目录、反射或远程配置自动加载适配器。内置操作不允许被扩展覆盖，重复操作 ID、未知接口版本会被拒绝。

适配器输出仍经过统一的属性名白名单、字符串白名单/句柄检查、大小限制和密文写入检查。自由文本字符串默认不允许公开；需要实体语义时用本地审核的设计扩展，不要关闭最终检查。数值字段可以表达聚合结果，但适配器必须承担数值分类、组合查询和重新识别风险审核。

`TokenVault`、`ILocalKeyProvider` 是可信进程的内部扩展接口，**不是**模型可以调用的工具。没有 `dump_vault`、`get_master_key`、通用脚本执行或模型可控的“关闭保密”参数。

可以让后续模型读取 `src/ArcGISProAgent.GeoVault/AGENTS.md`，使用其中的维护约束。它们是开发规范，不是操作系统访问控制。

## 分类脱敏与科研可用性

`ClassifiedTableSanitizer` 是给后续本地分析适配器使用的组件，**当前没有自动开放成表格查询 MCP 工具**。它不会从字段名字猜测安全等级；字段分类由本地规则提供，未分类字段默认不释放。

| 分类 | 处理 |
| --- | --- |
| Entity | 192 位随机句柄，绑定数据集与字段范围 |
| Number | 默认不公开；本地明确允许后按精度取整，检查绝对误差及多列 Pearson 相关性变化 |
| Date | 默认不公开；明确允许后输出相对最早日期的天数 |
| Coordinate / Geometry / Raster | 直接从公开表格中删除，留待本地空间计算 |
| Path / Metadata / Secret / Unknown | 直接删除，没有通用外发路径 |

最小样本数只是一个保守发布门槛，**不是 k 匿名证明**。行级随机实体标识、数值模式、时间间隔、图层结构仍可能与外部信息关联。这里没有差分隐私预算、自动重新识别证明，也没有实现 Moran's I 或其他空间统计的 utility 检验。这样的任务必须在本地计算，或添加与任务对应且通过验证的专用适配器；不得把 Pearson 检查冒充空间统计验证。

连续查询、过滤查询、跨表联合、同一人多次出现可能泄漏信息。因此默认不开放任意过滤、分页属性表或按条件反复计数。数值/日期放行参数不接受模型输入，也没有在 UI 中自动调低安全等级的开关。

## 密码学与秘密点位

采用标准 .NET `RandomNumberGenerator`、`HKDF` 和 `AesGcm`：

- Master Key：32 字节，由本机 CSPRNG 生成，禁止设置为简单数字或手写弱口令。
- 配置与主密钥：Windows DPAPI `CurrentUser` 加密保存于固定用户目录；不放在仓库、环境变量或模型配置中。
- Vault Key：HKDF-SHA256 从 Master Key 与项目/模型端/会话域派生。域使用 JSON 数组编码，避免字符串拼接歧义。
- 密文：`GV01 | 12-byte nonce | 16-byte authentication tag | ciphertext`，AAD 绑定全部域；每次写入生成新 nonce。
- Vault：映射表先在内存序列化再加密，临时文件和目标文件均只有密文；密文写入失败则拒绝向 MCP 返回数据。
- 句柄：192 位随机数，在限定会话与对象种类/父对象范围内查表；过期、未知、跨范围、跨实例句柄被拒绝。
- 项目实例改变或关闭重开会撤销会话；请求过程中切换项目会丢弃返回包。已经开始的本地导航不能靠事后校验回滚，请在操作期间避免切换项目。

可替换的秘密接口：`ILocalKeyProvider`。默认实现为 DPAPI；TPM 或独立服务可以在以后实现该接口。目前没有实现 TPM 绑定，也没有额外设置一个弱 Token Seed；随机句柄无需由可猜参数生成。

可调整的非秘密参数：`PrivacyParameters.Audience`、`HandleLifetimeMinutes`；表格发布组件的 `TableReleasePolicy`。参数仍应在可信本地配置中维护，修改后重新测试 utility。Audience 是本地选定的域标签，**不是云端提供商身份的自动认证**。当前桌面客户端只支持 Codex；多提供商部署需在可信 IPC 会话层分开 Host、目录和认证，不能相信模型传来的 provider 名称。

快照提供会话内密文持久化能力，不自动恢复已退出的旧会话。跨重启重新列举图层获取新句柄；这是主动撤销设计。没有静默密钥重置、密钥丢失恢复或抗管理员回滚保证。生产密钥轮换/恢复需要另行设计完整迁移；不要删除配置冒充“无损轮换”。

## 本地初始化：Agent 退出以后

先完成构建与审核，在可信 Windows 账户运行：

```powershell
dotnet run --project tools/GeoVault.Admin/GeoVault.Admin.csproj --configuration Release -- init codex 30
```

这条命令只在固定目录 `%LOCALAPPDATA%\ArcGISProAgent\GeoVault` 新建 `settings.dpapi`。不打印主密钥、明文配置或映射。已有配置时拒绝覆盖；非 Windows 平台拒绝创建，不退回明文。

初始化后重新启动 ArcGIS Pro。未初始化、配置损坏、密钥不可用等情况默认返回 `privacy_blocked`。这个接入版本没有降级成原始 MCP 数据模式的开关。

ArcGIS 安装包应包含新增类库及其依赖。请检查 `.esriAddInX` 的内容和你本地打包规则；新的项目引用会参与 SDK 的依赖复制，但当前环境没有 ArcGIS SDK，尚未验证实际插件安装包。

## 对 Agent 的实际隔离限制

**当前桌面客户端与 ArcGIS 插件仍运行在同一个 Windows 用户体系内。此模块已实现应用数据出口保护和加密，但不等于你要求的完整 OS 隔离。**

DPAPI CurrentUser 可以被同一用户的其他进程调用。具有同等用户权限、管理员权限、调试权限或可修改生产二进制的 Agent，仍可能读取真实 GIS 文件、进程内存或调用密钥接口。`.gitignore`、提示词、沙箱名称都不能提供这样的保证。

要达到“云端 Agent 不能读取生产秘密”，生产部署必须另加真正的隔离：

1. 开发 Agent 只能接触开发账户/虚拟机中的源码与假数据；可信 ArcGIS 账户不向它共享真实 GIS、配置、密文、内存转储或生产二进制写权限。
2. 可信计算进程限制出网；云端进程不获得可信账户凭据。仅通过经认证、受限且输出已处理的 IPC/代理连接。现有 `CurrentUserOnly` 管道不自动支持跨用户隔离部署，需要专门的代理与 ACL 设计和测试。
3. 生产运行前结束 Agent 开发权限，审核构建并部署到其不可写位置，最后生成/绑定秘密。之后不能让同权限 Agent 在线修改已持有秘密的生产代码。
4. 在 Windows 实测另一个 Agent 身份无法打开数据/密钥目录、修改二进制、调试可信进程、访问原始端点，也无法通过截图、剪贴板、崩溃日志和导出绕过限制。

本交付没有替你配置 Windows 账户/VM、防火墙或跨用户 IPC，因此**还不能标记为“满足最高保密要求的生产部署”**。本地新版源码和实机均不可见，也不能声称所有旁路已排除。

用户自己输入到聊天的真实地址、坐标、文档和图片，不经过 ArcGIS 返回值网关；不要把它们直接粘贴给云端模型。其他工具、屏幕截图和旧版日志也不在本模块自动清理范围内。

## 验证与验收

```powershell
powershell -ExecutionPolicy Bypass -File scripts/Test-GeoVault.ps1
```

测试程序使用独立临时目录和假数据，无需 ArcGIS、云端 API 或生产密钥。检查 AES 篡改/域隔离、Vault 密文与过期、句柄恢复、未知操作与错误泄漏、扩展规则、分类脱敏、数值 utility、主密钥用后清零、项目切换等。当前结果见 `docs/geovault-validation.md`。

实机验收必须单独记录：初始化后列图层→匿名句柄→本地缩放；未初始化/篡改配置时拒绝；重开项目拒绝旧句柄；已有新增功能的回归；新增 DLL 打包；另一个 Agent 身份实际无权访问秘密。

参考：Microsoft [AesGcm](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.aesgcm?view=net-8.0)、[HKDF](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.hkdf?view=net-8.0)、[ProtectedData](https://learn.microsoft.com/en-us/dotnet/api/system.security.cryptography.protecteddata?view=net-8.0)。
