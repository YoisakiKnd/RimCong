# RimCong v0.3.0

用 Rust 管理 RimWorld 模组、排序、方案和存档清单。`rimcong` 同时提供 CLI 和键盘 TUI。桌面端使用 Native Shell 0.10.1。Linux 桌面已在 Fedora 45 测试，实际启动游戏读取独立数据目录仍待验证。

## Linux 桌面版

0.3.0 对照 [RimCrow](https://github.com/Inky-Feather/RimCrow) 增加以下工作流。

- **模组库** 支持 Ctrl 多选、Shift 连选、双击启停。筛选面板可全选结果、切换显示顺序、查找暂存项、联锁和禁用项。标注支持别名、分组、标签、颜色和备注。联锁按选中顺序参与自动排序。暂存仅保留至重扫或退出。禁用限制当前实例内的启用和保存，不会修改游戏可见的文件。
- **方案** 可从剪贴板预览 RC、RMM1 码，或选择 XML、RML、JSON、TXT 和 RWS 文件。预览后点返回，再选择应用或另存。也可复制分享码，导出当前清单或 Markdown 推荐列表。
- **诊断** 增加本地日志聚合和贴图统计。转换需要 `todds`，会在共享的模组目录中生成 DDS。请先检查范围。
- **工坊** 支持公开合集解析、公开 GitHub / GitLab 仓库快照和 HTTPS ZIP 或本地 ZIP。联网使用 `curl`，解包需要 `python3`。只安装包含单个模组的可信压缩包。安装直接写入共享的游戏 `Mods` 目录，重新扫描后生效。

Fedora 45 x86_64 可安装本地 RPM 后从应用列表启动 RimCong。解压版进入目录后运行 `./rimcong-desktop`，演示模式使用 `RIMCONG_DEMO=1 ./rimcong-desktop`。同目录下的 `./rimcong` 提供 CLI 和 TUI。解压版依赖系统 GTK4 与 glibc，建议在构建发行版上运行。

0.2.0 新增规则、备份、工坊和设置页面，支持筛选后批量编辑、收藏、前置依赖补齐、查看差异和 50 步撤销。方案支持 JSON 导入导出、对比和删除。规则、收藏和偏好会直接保存到实例。恢复备份会立即替换配置，要求没有未保存的编辑。Ctrl+S 保存，Ctrl+R 重扫，Esc 返回或取消。

工坊可打开 Steam 官方页面。可选的 `steamcmd` 从 PATH 读取，接受 1 至 50 个数字 ID，使用匿名登录下载到 SteamCMD 自己的库。是否允许匿名下载取决于 Steam，下载完成后需要核对任务结果和实例的工坊路径。

0.1.3 桌面模组库按启用状态筛选，保留加载序号，拖动已启用项调整顺序。小于 740 像素宽时点选模组进入详情。方案、存档和诊断各有单独页面。TUI 会在两栏数量悬殊时上下排列，Tab 切栏，按 ? 查看快捷键。

0.1.2 增加 Linux 原生 `RimWorld` 程序识别，合并 Steam 目录别名，跳过原生安装的空 Proton 前缀，兼容 `modMetaData` 标签。排序优先完成 Core 的前置链。桌面显示配置文件路径和未保存标记，有编辑时重扫需再次确认。

0.1.1 修复了 TUI 严格模式和复合命令写入问题。`tui --strict` 遇到告警会拒绝保存。反向规则覆盖显式依赖会告警。启动前会检查配置是否对应数据目录里的 `Config/ModsConfig.xml`。离线编辑仍允许指定其他路径。方案和 XML 分开持久化，断电或提交失败时请核对备份与方案。规则导入会在两份文件写入前检查目标，后续写入失败时尝试恢复。

在 Fedora 上可用 `bash packaging/linux/build.sh` 生成压缩包和 RPM，另需 Python 3、rpmbuild 和 desktop-file-utils。设置 `RIMCONG_SIGN_KEY` 为签名密钥指纹并安装 `rpmsign` 后，构建脚本会在计算校验和前签署 RPM。

## 构建和试用

使用 Rust 1.97+ 和 C 编译工具链。Ubuntu 可安装 `build-essential`，macOS 14+ 使用 Xcode Command Line Tools。SQLite 随 Rust 依赖编译。CLI 和 TUI 无需 GTK4、NSH CLI 或图形会话。

```sh
cargo build --locked --release -p rimcong-cli
export PATH="$PWD/target/release:$PATH"
rimcong tui --demo
rimcong --help
rimcong completions zsh > _rimcong
```

迁移到 Linux 请同步源码和 `Cargo.lock`，然后在目标机编译。例如从开发机运行 `rsync -a --exclude target --exclude .local --exclude .nsh --exclude .git ./ host:rimcong/`。不要复制 `.local/bin/` 中的 macOS 二进制。

## Linux 真机六步验收

1. **核对实例并创建沙箱**。退出游戏，运行 `rimcong doctor` 和 `rimcong instance discover`。核对 Steam、Flatpak、外接库、Workshop、`linux-native` 与 `linux-proton` 的根目录、配置和日志。多个候选且无默认实例时，doctor 返回 2。下面示例使用原生 Steam 的标准路径。请把 `source_config` 改成选中实例的 Config 目录，把 `1` 换成对应的发现序号。沙箱要对游戏可见，Flatpak 需选择其可访问的目录。

   ```sh
   source_config="$HOME/.config/unity3d/Ludeon Studios/RimWorld by Ludeon Studios/Config"
   sandbox=$(mktemp -d "$HOME/rimcong-sandbox.XXXXXXXX") &&
     mkdir "$sandbox/Config" &&
     cp -L "$source_config/ModsConfig.xml" "$sandbox/Config/" &&
     rimcong instance add sandbox --from 1 --savedatafolder "$sandbox" &&
     export RIMCONG_INSTANCE=sandbox
   rimcong instance show sandbox
   rimcong --instance sandbox doctor
   ```

   示例只复制独立的 XML。需要其他设置时另外复制相应文件。确认所有命令成功，且 `config` 指向新目录，再继续。沙箱名称已存在时换一个新名称。`RIMCONG_INSTANCE` 仅在当前 shell 及其子进程生效。

2. **测扫描与检索**。连续两次执行 `rimcong --instance sandbox scan --json`，比较 `scan_ms`、`cache_hits` 和 `mods`。运行 `rimcong --instance sandbox mods search 医疗 --json` 查看 `search_ms`。冷扫描低于 300 ms、检索低于 16 ms 是目标，需用真实模组库测量。
3. **核对排序**。将 `communityRules.json` 放在独立的规则目录。运行 `rimcong --instance sandbox rules import-rimsort /path/to/rules`，再执行 `rimcong --instance sandbox sort --dry-run --explain`，检查 Harmony、Core、DLC 的顺序、边来源和循环。目录中若有 `userRules.json` 也会导入并替换相应规则。
4. **比较存档**。使用 `rimcong --instance sandbox save compare /path/to/save.rws` 查看增删、移动和未安装项。只读取开头的元数据，最多 8 MiB。
5. **测试终端**。在本地、SSH 和 tmux 下分别运行 `rimcong tui --instance sandbox`，用 80×24 和 120×36 试中文检索、启停、调序、排序和保存。用 `rimcong --instance sandbox backup list` 检查备份。
6. **沙箱启动**。先运行 `rimcong launch --instance sandbox --dry-run`，核对启动器、工作目录和 `-savedatafolder`。Proton 使用 `Z:` 映射，需核对 Steam 的兼容性设置。在图形会话中运行 `rimcong launch --instance sandbox`。核对沙箱的配置、日志和游戏加载结果，再决定是否应用到现役配置。

## 实例和命令行

注册表位于 `$XDG_CONFIG_HOME/rimcong/instances.toml`，默认 `~/.config/rimcong/instances.toml`。选择顺序为显式 `--root` 和 `--config` 或 `--savedatafolder`、`--instance`、`RIMCONG_INSTANCE`、默认实例、唯一发现结果。可单独覆盖所选实例的配置或 Workshop。使用 `--from` 保留发现的 Proton 或 Flatpak 启动信息。手动指定根目录时可使用包含 Data 和 Mods 的目录或 macOS 的 RimWorldMac.app。

```sh
rimcong instance add local --root /path/to/RimWorld --savedatafolder /path/to/sandbox --workshop /path/to/steamapps/workshop/content/294100
rimcong instance list
rimcong instance use sandbox
rimcong instance show
rimcong instance remove local
rimcong launch --dry-run --launcher direct --wrapper gamemoderun --wrapper mangohud -- -quicktest
```

启动器可选 `direct`、`steam`、`flatpak`。包装器每个参数传一次 `--wrapper`，不经过 shell。额外游戏参数放在 `--` 后。启动时用选中配置的上两级目录作为数据目录，请保持 `Config/ModsConfig.xml` 结构。

| 操作 | 子命令示例 |
| --- | --- |
| 模组 | `mods list --active`、`mods list --inactive`、`mods list --warnings`、`mods search 医疗`、`mods info ID`、`mods tree ID` |
| 编辑 | `mods enable A B`、`mods disable A`、`mods move A --after B`，也可用 `--before B` 或从 1 开始的 `--index N` |
| 排序和规则 | `sort --explain`、`rules list`、`rules add-before A B`、`rules add-after A B`、`rules remove A B`、`rules import-rimsort DIR` |
| 方案 | `profile list`、`profile save A`、`profile apply A`、`profile diff A [B]`、`profile export A FILE`、`profile import B FILE`、`profile delete B` |
| 存档与备份 | `save extract FILE`、`save compare FILE`、`save apply FILE`、`backup list`、`backup restore latest` 或 `backup restore ID` |
| 兼容入口 | `discover`、`extract FILE`、`scan --sort --search 医疗` |

编辑启用清单默认仅预览，确认后对同一条命令追加 `--write`。`--strict` 遇到告警时阻止该次写盘。注册实例、规则、方案和导出等命令直接操作各自文件，同名方案会覆盖。恢复备份需要确认，脚本或 JSON 模式需显式 `--yes`。请先退出游戏。配置旁的 `.rimcong/` 包含 `catalog.sqlite`、规则与最近 20 份配置备份。数据库也存放方案，请勿当作一次性缓存删除。

人类可读输出支持 `NO_COLOR`、`--no-color` 和非终端自动去色。`--json` 输出单个对象，含 `data`、`warnings`、`exit_code`，错误时含 `error` 和 `exit_code`。退出码 0 成功，1 运行失败，2 参数或实例无法解析，3 阻断冲突，4 严格模式告警。`completions` 支持 bash、zsh 和 fish。

## 终端快捷键

| 键 | 功能 |
| --- | --- |
| `j/k`、↑↓、Tab、Shift+Tab | 移动和切换可用、已启用、详情。窄屏按 Tab 打开详情 |
| 空格、Enter、`J/K` | 启停选中项，在已启用栏下移或上移 |
| `/`、Enter、Esc | 输入搜索、确认、取消或清除过滤 |
| `s`、`d`、`w` | 在内存排序并显示差异、查看告警和环、保存 XML |
| `p`、`e` | 方案页用 `n` 保存、`d` 对比、Enter 应用。`e` 输入 .rws 路径提取到内存 |
| `r`、`l`、`?`、`q` | 重扫、启动、帮助、退出。有未保存修改时按 `y` 确认丢弃 |

## NSH 桌面

Linux GUI 另需 GTK 4.14+ 开发包和 pkg-config，例如 Ubuntu 24.04 上的 `libgtk-4-dev` 和 `pkg-config`。直接使用 `RIMCONG_DEMO=1 cargo run --locked -p rimcong-desktop --features gui`，或安装 [NSH CLI 0.10.1](https://nsh.dev/docs/installation) 运行 `nsh run --target linux` 或 `nsh run --target macos`。桌面支持点击、拖动调序和方案操作，有未保存修改时重扫和关闭窗口会要求确认。可指定 `RIMCONG_INSTANCE`，或用 `RIMCONG_ROOT`、`RIMCONG_CONFIG` 和可选 `RIMCONG_WORKSHOP`。无安装及默认实例时提供 2,000 项演示数据。

[工程决策与验证](docs/decisions.md) · [MIT](LICENSE) · [第三方说明](THIRD_PARTY_NOTICES.md)
