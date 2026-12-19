# RimCong 0.3.0 本机验收与 RimCrow 兼容范围

参考 [RimCrow 用户文档](https://github.com/Inky-Feather/RimCrow/tree/90740602c47d4fa62136237b253346716832dced/doc) 和 [分享码 v1 格式](https://github.com/Inky-Feather/RimCrow/blob/90740602c47d4fa62136237b253346716832dced/backend/load_order/share_code.py)。本次验证环境为 Fedora 45 x86_64、GTK4 和 Niri。

## 已验证

- 工作区 45 项测试、格式检查、Clippy、桌面 GUI 检查和 Release 构建通过。
- 独立 Python 生成的 RC 与 RMM1 样例通过导入测试，校验错误的分享码被拒绝。使用 133 个真实模组和隔离配置副本，从桌面复制 RC 分享码。独立解码得到 131 个启用项，其中 125 个带工坊 ID。逐项比对 XML 顺序一致。从剪贴板导回预览显示 0 项变化、0 项缺失。
- 使用上述版本的 RimCrow `parse_load_order_file` 和 `parse_share_code` 在隔离的 Python 进程中回读本机导出结果。`ModsConfig.xml`、`ModList.xml`、`RimCong.rml`、纯文本包名清单和 `RC-` 分享码均还原 131 项，顺序与原始 XML 逐项相同。`ModList.xml`、RML 和分享码各保留 125 个工坊 ID。另测 RimSort 风格 JSON 导入。外部清单默认只预览。未运行完整 RimCrow 客户端。
- 标注检索、暂存撤销与重做、实例禁用、联锁排序和依赖冲突、日志聚合、贴图只读扫描、合集响应解析及本地 ZIP 安装通过自动测试。安装使用临时游戏目录，重复安装和包含越界路径的压缩包被拒绝。
- 在 Xvfb 实测 838 × 1009 窗口，查看筛选、方案、诊断和工坊页面，另测 560 × 700 窄窗。截图使用 OCR 辅助核对，未完成人工视觉验收。
- 独立窗口取消关闭后保留编辑，确认放弃后退出且磁盘 XML 不变。tar.gz 与 RPM 解包后分别通过桌面排序、保存、CLI 恢复与 XML 逐字节比较。终端通过 80 × 24 和 120 × 36 中文测试及严格模式重扫测试。
- `dist/SHA256SUMS` 校验通过。RPM 仅用临时测试密钥签名，指纹 `3A8A3DED8E44D44457E8AF78BD935E1B211CCEB8`。独立 RPM 数据库验签通过，测试私钥已删除。
- 已从用户菜单启动 0.3.0，连接 `test-sandbox/Config/.rimcong/catalog.sqlite`。现役配置与沙箱 `ModsConfig.xml` 的哈希保持不变。

## 与 RimCrow 的区别和使用边界

| 功能 | 当前范围 |
|---|---|
| 整理模组 | Ctrl 多选、Shift 连选、筛选后全选、批量分组与标签、别名、颜色、备注。暂存仅保留到重扫、切换实例或退出。禁用按包名限制当前实例内的启用和保存，游戏仍可看到文件。 |
| 联锁 | 自动排序保持已启用成员相邻，冲突时保留原顺序并提示。手工拖动和启停按单项处理。 |
| 清单交换 | 支持 RC、旧版 RMM1 和常见 XML、RML、JSON、TXT、RWS 样例。纯工坊 ID 需已安装。推荐列表可导出 Markdown。未提供完整软件数据包、实体包迁移或跨实例备份浏览。 |
| 安装与订阅 | Steam 订阅交给官方页面处理。公开合集解析只取直接子项。公开仓库采用默认分支 ZIP 快照，尚无仓库订阅或自动更新。联网依赖 curl，ZIP 依赖 Python 3。仅接受单模组压缩包。 |
| 排错与优化 | 日志在本地聚合，最多读末尾 16 MiB。未接入 AI 服务。贴图转换依赖可选的 todds。 |

沙箱隔离配置文件、备份、方案和整理数据。确认安装会写入共享的游戏 `Mods` 目录。确认转换会在本地和工坊模组目录生成 DDS。验收没有改动真实模组文件、Steam 订阅或现役配置。尚未实测联网下载、真实合集请求、SteamCMD、todds 转换和实际游戏启动。
