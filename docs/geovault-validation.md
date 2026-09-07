# GeoVault 验证记录

- 参考仓库基线：`c119b9c679d0dae77f75c05a4c6343f077cdadae`。
- 环境：Linux，.NET 8.0.25 runtime，Roslyn C# 12 编译器（SDK 8.0.419）。
- 分别编译 Contracts、GeoVault、GeoVault.Tests、GeoVault.Admin 四个程序集，启用 nullable 和 warnings-as-errors，全部成功。
- 安全回归：49/49 通过；全部使用临时目录、假数据和测试密钥。
- 管理工具在 Linux 运行 `init` 返回 1，明确拒绝 DPAPI 初始化，不生成明文备用密钥。
- 当前运行环境的 `/proc` 进程信息不支持正常 dotnet CLI/MSBuild 启动，因此使用 SDK 自带 Roslyn 编译器直接编译各独立程序集并运行测试 DLL；没有将此报告表述为完整 `dotnet build`/NuGet restore 通过。
- 尚未验证 Windows DPAPI 实际初始化/解密、ArcGIS Pro 3.7 SDK 构建、`.esriAddInX` 打包、桌面 UI 端到端操作和用户本地未上传的新增功能。
- 尚未实施或验收 Windows 跨用户/VM 权限、调试权限、出网限制及跨用户受限 IPC。

## 测试输出

```text
PASS AES roundtrip
PASS fresh nonce
PASS tamper every envelope region
PASS reject wrong master
PASS project audience session key isolation
PASS truncated unknown version and oversized envelope
PASS invalid master length
PASS disposed cipher rejects
PASS token roundtrip stable within scope
PASS token type and parent isolation
PASS forged token rejected
PASS expiry enforced without reissue
PASS expired session rejects handles
PASS vault encrypted durable roundtrip
PASS vault tamper rejects restore
PASS vault capacity fails closed
PASS context strips path names and coordinates
PASS layer handle local zoom roundtrip
PASS raw URI blocked before dispatch
PASS wrong handle kind blocked before dispatch
PASS unknown and sensitive operations denied
PASS unknown request keys blocked
PASS duplicate and wrong-case request keys blocked
PASS field names aliases domain and free-text type hidden
PASS describe suppresses count geometry CRS and source
PASS local errors never echo details
PASS local exceptions never echo details
PASS vault write failure blocks egress
PASS health exposes only reviewed capabilities
PASS extension output secret value blocked
PASS extension output secret key blocked
PASS extension utility failure blocks output
PASS reviewed extension works without editing dispatcher gateway
PASS duplicate adapter and built-in override rejected
PASS invalid extension version rejected
PASS bad policy values rejected
PASS missing provisioning blocks without calling ArcGIS
PASS host revokes handles on project switch
PASS host suppresses concurrent project switch response
PASS host zeros provided master after derivation
PASS numeric utility rejects precision destruction
PASS numeric utility rejects nonfinite
PASS correlation utility rejects collapsed and reversed relationships
PASS correlation utility preserves accepted relationship
PASS table defaults suppress all sensitive classes
PASS table rejects insufficient rows
PASS explicit numeric and relative date release
PASS table rejects utility failure
PASS cancellation is propagated
49/49 passed; Windows DPAPI and ArcGIS SDK integration require Windows acceptance.
```

这是加密/保密模块的工程回归记录，不是第三方安全审计或生产隔离认证。接入用户本地新版后必须重新执行原有项目测试和上述实机验收。
