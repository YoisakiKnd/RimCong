//! Optional SteamCMD adapter. Downloads stay in SteamCMD's own library.
use super::*;
use std::process::{Command, Stdio};

pub(crate) fn command(raw: &str) -> Result<Command> {
    let mut ids = std::collections::BTreeSet::new();
    for word in raw
        .split(|c: char| c.is_whitespace() || c == ',' || c == '，')
        .filter(|s| !s.is_empty())
    {
        let id = word
            .parse::<u64>()
            .context("请填写数字工坊 ID，以空格或逗号分隔")?;
        ensure!(id > 0, "无效的工坊 ID");
        ids.insert(id);
    }
    ensure!(
        (1..=50).contains(&ids.len()),
        "每次请输入 1 至 50 个不同的工坊 ID"
    );
    let mut cmd = Command::new("steamcmd");
    cmd.stdin(Stdio::null()).args(["+login", "anonymous"]);
    for id in ids {
        cmd.args(["+workshop_download_item", "294100"])
            .arg(id.to_string());
    }
    cmd.arg("+quit");
    Ok(cmd)
}
pub(crate) fn run(raw: &str) -> Result<Vec<String>> {
    let output = command(raw)?
        .output()
        .context("无法执行 steamcmd，请安装 SteamCMD 并将其加入 PATH")?;
    let mut lines = vec![format!(
        "SteamCMD 退出状态 {} · 请核对每个项目的结果",
        output.status
    )];
    for bytes in [output.stdout, output.stderr] {
        let text = String::from_utf8_lossy(&bytes);
        lines.extend(
            text.lines()
                .rev()
                .take(150)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(String::from),
        );
    }
    Ok(lines)
}
#[cfg(test)]
#[test]
fn workshop_argv_is_numeric_and_deduplicated() {
    assert!(command("").is_err());
    assert!(command("123 +quit").is_err());
    assert!(command("0").is_err());
    let cmd = command("25,12 25").unwrap();
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            "+login",
            "anonymous",
            "+workshop_download_item",
            "294100",
            "12",
            "+workshop_download_item",
            "294100",
            "25",
            "+quit"
        ]
    );
}
