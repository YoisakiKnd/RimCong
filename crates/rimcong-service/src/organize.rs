use super::*;
use serde::{Deserialize, Serialize};
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub alias: String,
    pub group: String,
    pub tags: String,
    pub memo: String,
    pub color: u32,
}
impl Note {
    pub fn matches(&self, q: &str) -> bool {
        [&self.alias, &self.group, &self.tags, &self.memo]
            .iter()
            .any(|s| s.to_lowercase().contains(q))
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Organization {
    pub notes: HashMap<PackageId, Note>,
    pub links: Vec<Vec<PackageId>>,
    pub excluded: HashSet<PackageId>,
}
#[derive(Debug, Clone)]
pub enum Action {
    Annotate(Note),
    Group(String),
    Tags(String),
    Exclude(bool),
    Link,
    Unlink,
}
impl Session {
    pub(crate) fn organize(&mut self, ids: Vec<PackageId>, op: Action) -> Result<String> {
        let selected: HashSet<_> = ids.iter().cloned().collect();
        ensure!(
            !ids.is_empty() && selected.len() == ids.len(),
            "请先选择模组"
        );
        let mut data = (*self.organization).clone();
        match op {
            Action::Annotate(note) => {
                ensure!(ids.len() == 1, "请选择单个模组");
                if note == Note::default() {
                    data.notes.remove(&ids[0]);
                } else {
                    data.notes.insert(ids[0].clone(), note);
                }
            }
            Action::Group(name) => {
                for id in &ids {
                    data.notes.entry(id.clone()).or_default().group = name.trim().into()
                }
            }
            Action::Tags(tags) => {
                for id in &ids {
                    data.notes.entry(id.clone()).or_default().tags = tags.trim().into()
                }
            }
            Action::Exclude(true) => {
                ensure!(
                    !ids.iter().any(|id| id.as_str() == "ludeon.rimworld"),
                    "Core 不能禁用"
                );
                ensure!(
                    !self.active.iter().any(|id| selected.contains(id)),
                    "请先停用选中项"
                );
                data.excluded.extend(ids.iter().cloned());
            }
            Action::Exclude(false) => data.excluded.retain(|id| !selected.contains(id)),
            Action::Link => {
                ensure!(ids.len() > 1, "联锁至少需要两个模组");
                ensure!(
                    !data.links.iter().flatten().any(|id| selected.contains(id)),
                    "请先解除已有联锁"
                );
                data.links.push(ids.clone());
            }
            Action::Unlink => data
                .links
                .retain(|l| !l.iter().any(|id| selected.contains(id))),
        }
        self.store
            .save_organization(&serde_json::to_string(&data)?)?;
        self.organization = Arc::new(data);
        Ok(format!("已保存 {} 项整理设置", ids.len()))
    }
    pub(crate) fn check_allowed(&self, ids: &[PackageId]) -> Result<()> {
        if let Some(id) = ids
            .iter()
            .find(|id| self.organization.excluded.contains(*id))
        {
            anyhow::bail!("当前实例已禁用 {id}，请先解除禁用")
        }
        Ok(())
    }
}
