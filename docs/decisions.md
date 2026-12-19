# 工程决策与验证记录

## 构建与边界

- 官方 `nsh init --template rust` 生成入口。根目录 `nsh.json` 指向 `apps/rimcong-desktop` 的 `App`。保留 Rust 原生入口，省略 TSX 测试样板。NSH CLI 和 crates 固定在同一版本，Cargo.lock 纳入版本控制。
- 服务线程运行 Tokio，串行处理编辑和 SQLite 操作。目录扫描由 Rayon 并行执行。NSH 主线程通过 `spawn` 等待事件并更新 Signal。桌面端、CLI 和 TUI 复用 Session。平台扩展独立于 UI，由服务调用，方便无头验证。
- macOS 使用 keyring 的 apple-native 后端、系统 open 和独立进程。Windows 目前支持手动指定路径，平台操作保留明确的错误提示。Linux 的路径探测和启动参数构造独立于系统调用，可在其他平台用临时目录测试。原生 Steam、Flatpak 和外接库按游戏根目录及配置文件去重，Native 和 Proton 可同时出现。
- Linux 有桌面时优先使用 FileManager1，再回退到 xdg-open。无图形会话时输出绝对路径或 URL，启动只允许预览。Secret Service 不可读时查找 `RIMCONG_<大写键名>`，无法写入时提示用户，不保存明文。启动器、包装器和附加参数作为独立 argv 传入。Proton 通过 Steam 启动，沙箱使用 Wine 的 Z 盘映射。
- 桌面原生宿主由 `rimcong-desktop/gui` 显式启用。CI 在 Linux、macOS 和 Windows 运行默认工作区检查和测试，Ubuntu 先检查 CLI 依赖树和 ELF 动态库，再安装 GTK 4.14+ 开发包验证桌面。

## 终端入口与实例

- 先在 macOS 用 NSH 0.10.1 生成 Rust TUI 宿主并在 80×24、120×36 的伪终端中试用。桌面三栏在 80 列下截断模组标识，现有鼠标交互无法用 j 和 q 完成选中与退出。`nsh.json` 保留 8×16 字符格设置，NSH 仍用于桌面。Linux 版 NSH TUI 打包未实测。
- `rimcong tui` 内置 Ratatui 和 Crossterm，直接接收解析好的 InstanceConfig，运行不依赖工程目录或 nsh 命令。110 列以上展示三栏，72 至 109 列将详情切到单独页面，更窄时只展示当前栏。演示使用内存数据库。搜索、排序、方案、存档提取和写盘调用同一套 Session 接口。重扫沿用原实例，有编辑时要求确认丢弃。
- 注册表使用 XDG 路径，显式路径优先于名称、环境变量、默认实例和唯一发现结果。有多个候选时不自动选择。CLI 对启用清单默认只预览，`--write` 提交修改，`--strict` 有告警时拒绝提交。方案和规则单独持久化。恢复只接受当前配置的已知备份编号或 latest，校验 XML 和 Core，非交互调用需 `--yes`。

## 数据一致性

- 每次扫描读取 About 和可选 LoadFolders 字节并计算 BLAKE3，按路径、版本和内容复用解析结果。同大小编辑也会失效。首版换取正确性，仍有目录和文件读取开销。FTS5 配合子串搜索兼容中文。冷启动 300 ms 和检索 16 ms 是待测目标。
- Kahn 排序只在入度为零的候选中应用层级、名称和 packageId 优先级。直接反向规则按用户、强制、社区、普通规则取舍。其余环通过 Tarjan SCC 报告来源，保留原顺序。无效规则目标告警并跳过。目录损坏隔离。
- 配置只替换 activeMods 并重新解析。缺失已启用项、重复启用项、来源歧义、环和缺少 Core 会阻止保存。缺少依赖、声明不兼容和版本不匹配会告警。写入采用目录内临时文件、同步、原子替换和 20 份备份。协作锁与两次字节比较降低外部修改风险，无法锁定游戏自己的写入。
- `.rws` 只读取开头的 meta，读取上限 8 MiB。遇到缺失或损坏的元数据报错。LoadFolders 只提取目标版本或 default 的目录声明，条件求值在 Phase 3 实现。

## v0.1 验证范围

- 一次 macOS Apple Silicon 开发构建测量使用 2,000 个刚生成的最小 About.xml 和 1,000 个启用项。首次建索引 220 ms，复扫 168 ms，命中 2,000 项。检索“医疗”返回 400 项，耗时 4.5 ms。计时取自 scan_ms 和 search_ms，未清空系统文件缓存。真实 Linux Workshop 和磁盘冷启动仍需单独测量。
- macOS 上用临时 HOME、XDG 和合成游戏目录测试实例、排序、备份、方案、BOM、大小写和链接。`python3 apps/rimcong-cli/tests/terminal.py target/debug/rimcong` 在 Unix 伪终端验证两种尺寸的中文输出、写入、终端状态还原与备份恢复。Ratatui TestBackend 另测中文筛选、折叠详情、滚动和编辑确认。
- x86_64 GNU/Linux 交叉编译的 CLI 及终端通过构建和 Clippy。Cargo 普通依赖、构建依赖和 ELF NEEDED 均未引入 GTK4。实际 Linux 桌面、SSH、tmux、Steam、Secret Service 和真实游戏数据按 [README 六步清单](../README.md) 验收。

## 后续验收

1. 用真实游戏的独立数据目录验证 DLC 顺序、Workshop 变体、预览图、Finder、Keychain 和启动参数。中文输入法需验证候选词、组合输入和取消。
2. 补齐桌面依赖树、方案 DiffView、可视化破环、社区规则网络更新和文件监听。测量冷启动、重复扫描、拖动与搜索延迟。
3. `rimcong-sync` 与 `rimcong-l10n` 保留后续阶段位置。`rimcong-diag` 目前构造独立 todds 命令。后续加入工具来源校验、任务取消、输出清单与安全回滚，通过 TextureEncoderBackend 扩展 imutate。
