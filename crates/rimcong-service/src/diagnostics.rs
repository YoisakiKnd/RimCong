use super::*;
use rimcong_diag::{Preset, TextureEncoderBackend, Todds};
use std::io::{Read, Seek, SeekFrom, Write};

impl Session {
    pub(crate) fn analyze_log(&self, path: &Path) -> Result<AppEvent> {
        let mut file = fs::File::open(path)?;
        let len = file.metadata()?.len();
        let start = len.saturating_sub(16 * 1024 * 1024);
        file.seek(SeekFrom::Start(start))?;
        let mut data = vec![];
        file.take(16 * 1024 * 1024).read_to_end(&mut data)?;
        let mut groups = HashMap::<String, (usize, usize)>::new();
        let mut total = 0;
        for (i, line) in String::from_utf8_lossy(&data).lines().enumerate() {
            let line = line.trim();
            let lower = line.to_lowercase();
            if ![
                "error",
                "exception",
                "warning",
                "failed to",
                "could not resolve",
                "fatal",
                "missing dependency",
            ]
            .iter()
            .any(|s| lower.contains(s))
            {
                continue;
            }
            total += 1;
            let key: String = line.chars().take(360).collect();
            let item = groups.entry(key).or_insert((0, i + 1));
            item.0 += 1;
        }
        let mut sorted: Vec<_> = groups.into_iter().collect();
        sorted.sort_by_key(|(_, (count, line))| (std::cmp::Reverse(*count), *line));
        let mut lines = vec![if start > 0 {
            "仅分析末尾 16 MiB，行号相对截取位置".into()
        } else {
            "按重复次数排列，模组匹配只代表日志中提到该包名。".into()
        }];
        for (message, (count, line)) in sorted.iter().take(300) {
            let lower = message.to_lowercase();
            let names = self
                .mods
                .iter()
                .filter(|m| lower.contains(m.id.as_str()))
                .map(|m| m.display_name())
                .take(3)
                .collect::<Vec<_>>()
                .join(" / ");
            lines.push(format!("×{count}  ·  L{line}  {names}  {message}"));
        }
        Ok(AppEvent::Report(
            format!("日志 · {total} 条 · {} 类 · 最多显示 300 类", sorted.len()),
            lines,
        ))
    }
    pub(crate) fn textures(&self, mode: Option<bool>) -> Result<AppEvent> {
        let mut pending = vec![];
        let mut lines = vec![];
        let mut total = 0u64;
        let mut existing = 0;
        let enabled: HashSet<_> = self.active.iter().collect();
        for m in self.mods.iter().filter(|m| {
            enabled.contains(&m.id)
                && m.source != Source::Official
                && !m.path.as_os_str().is_empty()
        }) {
            let before = pending.len();
            let mut dirs = vec![(fs::canonicalize(&m.path)?, false)];
            while let Some((dir, inside)) = dirs.pop() {
                for item in fs::read_dir(dir)? {
                    let item = item?;
                    let kind = item.file_type()?;
                    let path = item.path();
                    if kind.is_dir() {
                        dirs.push((
                            path,
                            inside || item.file_name().eq_ignore_ascii_case("textures"),
                        ));
                    } else if kind.is_file()
                        && inside
                        && path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                    {
                        if path.with_extension("dds").try_exists()?
                            || path.with_extension("DDS").try_exists()?
                        {
                            existing += 1;
                            continue;
                        }
                        total += item.metadata()?.len();
                        pending.push(path);
                    }
                }
            }
            if pending.len() > before {
                lines.push(format!(
                    "{} · {} 张",
                    m.display_name(),
                    pending.len() - before
                ));
            }
        }
        let title = format!(
            "{} 张待转换 · {:.1} MiB · 跳过 {existing} 张已有 DDS",
            pending.len(),
            total as f64 / 1048576.
        );
        if let Some(compact) = mode
            && !pending.is_empty()
        {
            let executable = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .filter(|p| p.is_absolute())
                .map(|p| p.join("todds"))
                .find(|p| p.is_file())
                .context("未找到 todds，请先安装到 PATH")?;
            let mut manifest = tempfile::Builder::new().suffix(".txt").tempfile()?;
            for path in &pending {
                let text = path.to_str().context("贴图路径编码无效")?;
                ensure!(!text.contains(['\r', '\n']), "贴图路径含换行");
                writeln!(manifest, "{text}")?;
            }
            manifest.flush()?;
            let result = Todds { executable }
                .command(
                    manifest.path(),
                    if compact {
                        Preset::Compact
                    } else {
                        Preset::Quality
                    },
                )?
                .output()?;
            ensure!(
                result.status.success(),
                "todds 执行失败 · {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let made = pending
                .iter()
                .filter(|p| p.with_extension("dds").exists() || p.with_extension("DDS").exists())
                .count();
            return Ok(AppEvent::Report(
                format!("已生成 {made} / {} 张 DDS", pending.len()),
                lines,
            ));
        }
        Ok(AppEvent::Report(title, lines))
    }
}
