# RimCong v0.1.0 项目检查报告

检查基线为 `main` 分支的 `01f5e21`，覆盖 12 个 Rust 工作区包、三个交互入口、CI 配置和使用文档。检查前 Git 工作区干净。

## 结论

**建议继续沙箱试用，优先修复严格模式和部分写入问题，再用于现役配置的自动化管理。** 现有 21 项测试通过。补充复测发现 TUI 在严格模式下仍会写入带告警的清单，两条复合命令可能在部分写入后报告失败。另有两项涉及排序策略与启动路径的风险。

## 验证记录

本次在 Linux x86_64 上使用临时 Rust 1.100.1 工具链和 GTK 4.24.2。依赖从 crates.io 下载，逐包核对 `Cargo.lock` 校验和后，用临时 Cargo 目录离线构建。测试使用合成游戏目录和独立配置，未启动实际游戏。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check` | 通过 |
| `cargo build --locked -p rimcong-cli` | 开发构建通过 |
| `cargo test --locked --workspace` | 21 通过，0 失败，0 忽略 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | 通过，Cargo 清单仍有提示 |
| `cargo check --locked -p rimcong-desktop --features gui` | 通过，未验证真实桌面交互 |
| CLI 普通与构建依赖树、ELF 动态库检查 | 未发现 GTK、GDK 或 NSH 平台端依赖。无图形会话、空 HOME 下发现实例返回空列表和退出码 0 |
| `python3 apps/rimcong-cli/tests/terminal.py target/debug/rimcong` | 80×24 和 120×36 均通过中文显示、保存、终端状态还原和备份恢复 |

现有保护措施包括写前两次比较磁盘内容、协作锁、同目录临时文件替换、最近 20 份备份，以及对缺失 Core、重复启用项和循环依赖的写入拦截。单文件保护无法保证一条命令涉及的多个文件和数据库同时成功。

## 补充复测与建议

以下复测独立于仓库的 21 项测试。命令均省略临时实例选择参数。涉及写入的步骤仅适用于隔离目录。

### 1. 高优先级 · TUI 接受 `--strict` 后仍写入带告警的配置

在仅启用 Core 的实例中准备一个依赖 `missing.mod` 的 `test.mod`，不安装该依赖。

- `mods enable test.mod --strict --write` 返回 4，`written` 为 `false`，XML 字节不变。
- `tui --strict` 选中同一模组，按空格启用，再按 `w` 保存并退出。XML 中已出现 `test.mod`。

`apps/rimcong-cli/src/main.rs:96` 仅向 TUI 传入实例和颜色选项。`apps/rimcong-tui/src/lib.rs:320-324` 直接保存。`crates/rimcong-service/src/lib.rs:168-179` 拦截阻断冲突，未按严格模式检查扫描与排序告警。

**建议** 将写入策略统一到服务层，CLI 和 TUI 都传入严格选项。暂不支持时应显式拒绝 `tui --strict`。在伪终端测试中分别覆盖扫描告警和缺依赖告警，断言原文件与备份数量不变，并检查可见提示。

### 2. 中优先级 · `scan` 报告方案保存失败时 XML 已写入

让初始清单顺序与排序结果不同，执行 `scan --sort --write --profile ' '`。命令返回 1 和 `empty profile name`，但 Core 已被移到首位。JSON 错误对象没有告知脚本 XML 已改变。

`apps/rimcong-cli/src/catalog.rs:169-189` 先调用可能写盘的 `preview`，再保存方案和搜索。空名称到 `crates/rimcong-storage/src/lib.rs:65-66` 才被拒绝。

**建议** 在首次写入前校验方案名、执行搜索。若后续 SQLite 操作仍可能失败，应在错误输出中明确哪些操作已提交并给出备份编号。用空白方案名验证失败时 XML、备份与方案均不改变。

### 3. 中优先级 · 同时导入两份规则可能只更新一份

准备两份有效的待导入规则，令目标 `userRules.json` 是指向有效 JSON 文件的符号链接。执行 `rules import-rimsort DIR` 返回 1 和 `expected regular file`。随后 `rules list` 显示新的社区规则已经生效，用户规则仍为旧内容。

`crates/rimcong-service/src/management.rs:148-165` 先解析两份输入，再逐份提交。第二份的文件类型检查发生在第一份落盘后。

**建议** 保留对符号链接写入的拒绝，提前检查所有目标。为多文件提交增加失败恢复，或在错误结果中列出已更新、未更新的文件及恢复方法。测试应包含第二份目标不可写、并发改动和正常双文件导入。

### 4. 中优先级 · 反向规则覆盖显式依赖时，严格模式没有告警

让 `test.mod` 声明依赖 `ludeon.rimworld`，添加 `rules add-before test.mod ludeon.rimworld`，再执行 `sort --strict --write --explain`。实测退出码为 0，`warnings` 为空，`test.mod` 排在 Core 前。只有 `--explain` 显示依赖边被忽略。

`crates/rimcong-rules/src/lib.rs:144-150,178-183` 把依赖与普通排序声明都记为 `About`。用户规则优先符合 `docs/decisions.md` 的设计。这里的风险是用户无从通过告警判断覆盖的是依赖还是普通顺序偏好。未验证该顺序在真实游戏中的加载结果。

**建议** 单独标记依赖边，覆盖显式依赖时发出告警，使 `--strict` 能够拦截。对普通顺序偏好保留现有优先级，并为这两类规则分别加入测试。

### 5. 较低优先级 · 非标准配置路径可能使启动与编辑指向不同文件

使用 `--config /tmp/example/mydata/other/ModsConfig.xml` 进行 `launch --dry-run`，退出码为 0，生成的参数是 `-savedatafolder=/tmp/example/mydata`。根据项目文档约定，游戏应从该目录的 `Config/ModsConfig.xml` 读取配置。这里仅验证了启动参数，未启动游戏。

`apps/rimcong-cli/src/instances.rs:44-49` 接受自定义配置路径，`ext/rimcong-nshm/src/linux.rs:133-138,177` 固定使用上两级目录。README 已说明路径约定，但启动时未检查。

**建议** 在 `doctor` 和 `launch` 中核对目标文件，允许大小写变体和实际指向同一文件的路径。若不一致，显示编辑路径和预计读取路径，并阻止误启动。保留对任意路径的离线编辑能力。

## 维护与验收范围

- `Cargo.toml:18-20` 中的 `rimcong-diag`、`rimcong-sync`、`rimcong-l10n` 工作区依赖声明未被引用。默认构建还提示 `apps/rimcong-desktop/Cargo.toml:22` 的 `env_logger` 未使用，GUI 入口实际使用了它，可改为随 `gui` 功能启用。
- 本次未验证 macOS、Windows、真实 Steam、Proton、Flatpak、桌面交互、真实存档兼容性与大型 Workshop 性能。README 中的扫描和检索时间目标仍需真实数据测量。
- 修复前，要求严格拦截告警时使用非交互 CLI 的 `--strict --write`，另外检查 `sort --explain` 中被忽略的依赖。将配置写入与方案保存分开执行。规则导入失败后用 `rules list` 核对两份文件。
