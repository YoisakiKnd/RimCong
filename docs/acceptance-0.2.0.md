# RimCong 0.2.0 本机验收

目标环境为 Fedora 45 x86_64、GTK4、Niri Wayland。对照 [RimSort 用户指南](https://rimsort.github.io/RimSort/user-guide/) 和 [RimPy 排序说明](https://github.com/rimpy-custom/RimPy/wiki/Autosorting) 中的模组管理工作流。本次没有逐项验证与这两款产品的功能等价性。

## 已验证范围

- `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、桌面 GUI 编译检查和 39 项工作区测试通过。
- 使用真实游戏和工坊目录，隔离配置副本。在 Xvfb 中按 838 × 1009 窗口依次进入模组库、方案、存档、规则、诊断、备份、工坊、设置。另测 1180 × 760 和 560 × 700。通过文字识别检查部分布局，未人工审阅全部画面。
- 无头界面测试覆盖拖动、搜索、窄窗详情、收藏、撤销、重做、方案创建、删除确认和切页。服务层测试覆盖规则生效、方案 JSON 往返、存档差异、严格保存、前置补齐、偏好持久化、备份恢复及外部改动保护。
- tar.gz 和 RPM 分别解包，用合成游戏目录执行桌面排序、保存、CLI 恢复，并逐字节比较 XML。终端通过 80 × 24、120 × 36 中文测试及严格模式重扫测试。
- 发布文件位于 `dist/`，校验清单位于 `dist/SHA256SUMS`。RPM 使用临时本地测试密钥，指纹 `754F4C460312D01BFD8772E54E0B5C319BEA748A`。在独立 RPM 信任库验签，已销毁测试私钥。
- 在独立 Xvfb 会话中向有未保存编辑的窗口发送关闭请求。取消后窗口保留未保存标记，再次关闭并确认放弃后窗口退出。逐字节比较测试副本，磁盘 XML 不变。
- 用户菜单 `org.rimcong.test.desktop` 启动用户目录下的 0.2.0。通过进程打开的数据库确认使用 `test-sandbox/Config/.rimcong/catalog.sqlite`。现役和沙箱的 ModsConfig.xml 均通过运行前后校验。

## 使用边界

- 方案、收藏、规则和偏好直接持久化。撤销历史只包含当前会话的清单编辑，最多 50 步。恢复备份会直接替换配置。切换实例后保存目标也会切换。
- 本机缺少 `steamcmd`，只验证了参数构造与输入校验。订阅由 Steam 官方页面处理。可选的匿名下载使用 SteamCMD 的库，未测试联网下载和自动安装。
- 未实际启动游戏核对独立数据目录，未测试其他操作系统。RPM 签名仅用于本地测试。
