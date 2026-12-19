use super::*;
use rimcong_storage::{DocumentEdit, save_document, save_documents};
use serde_json::{Value, json};

impl Session {
    pub fn profiles(&self) -> Result<Vec<String>> {
        self.store.profiles()
    }
    pub fn delete_profile(&self, name: &str) -> Result<()> {
        self.store.delete_profile(name)
    }
    pub fn import_profile(&self, name: &str, path: &Path) -> Result<()> {
        let bytes = fs::read(path)?;
        let profile = serde_json::from_slice::<Profile>(&bytes)?;
        self.store.save_profile(name, &profile)
    }
    pub fn export_profile(&self, name: &str, path: &Path) -> Result<()> {
        save_document(
            path,
            None,
            &serde_json::to_vec_pretty(&self.profile(name)?)?,
        )
    }
    pub fn current(&self) -> Profile {
        Profile {
            version: self.version.clone(),
            active: self.active.clone(),
            ..Default::default()
        }
    }
    pub fn reorder(&mut self, id: &PackageId, target: usize) -> Result<()> {
        let old = self
            .active
            .iter()
            .position(|v| v == id)
            .context("mod not active")?;
        ensure!(target < self.active.len(), "invalid position");
        let item = self.active.remove(old);
        self.active.insert(target, item);
        Ok(())
    }
    pub fn dependency_tree(&self, id: &PackageId) -> Vec<String> {
        let catalog: HashMap<_, _> = self.mods.iter().map(|m| (&m.id, m)).collect();
        let mut lines = vec![];
        let mut stack = vec![(id, 0)];
        let mut seen = HashSet::new();
        while let Some((key, depth)) = stack.pop() {
            let label = format!(
                "{}{}{}",
                "  ".repeat(depth),
                if depth > 0 { "+- " } else { "" },
                key
            );
            if !seen.insert(key) {
                lines.push(format!("{label} (see above)"));
                continue;
            }
            if let Some(m) = catalog.get(key) {
                stack.extend(m.requires.iter().rev().map(|v| (v, depth + 1)));
                lines.push(label)
            } else {
                lines.push(format!("{label} [missing]"))
            }
        }
        lines
    }
}

#[derive(Debug, Clone, Copy)]
pub enum RuleChange {
    Before,
    After,
    Remove,
}
fn rule_path(i: &InstanceConfig, name: &str) -> Result<PathBuf> {
    Ok(i.config
        .parent()
        .context("no config directory")?
        .join(".rimcong")
        .join(name))
}
pub fn read_rules(i: &InstanceConfig) -> Result<Value> {
    let mut result = json!({});
    for name in ["userRules.json", "communityRules.json"] {
        if let Some(data) = optional_read(&rule_path(i, name)?)? {
            result[name] = serde_json::from_slice(&data)?
        }
    }
    Ok(result)
}
pub fn edit_rule(
    i: &InstanceConfig,
    a: &PackageId,
    b: &PackageId,
    change: RuleChange,
) -> Result<()> {
    ensure!(a != b, "self rule");
    let path = rule_path(i, "userRules.json")?;
    let old = optional_read(&path)?;
    let mut doc = match &old {
        Some(v) => serde_json::from_slice(v)?,
        None => json!({}),
    };
    let map = if doc.get("rules").is_some() {
        &mut doc["rules"]
    } else {
        &mut doc
    };
    let map = map.as_object_mut().context("invalid rules")?;
    for (source, target) in [(a, b), (b, a)] {
        for (key, item) in map
            .iter_mut()
            .filter(|(key, _)| key.eq_ignore_ascii_case(source.as_str()))
        {
            let _ = key;
            for kind in ["loadBefore", "loadAfter"] {
                if let Some(edges) = item.get_mut(kind).and_then(Value::as_object_mut) {
                    edges.retain(|id, _| !id.eq_ignore_ascii_case(target.as_str()))
                }
            }
        }
    }
    if !matches!(change, RuleChange::Remove) {
        let name = map
            .keys()
            .find(|k| k.eq_ignore_ascii_case(a.as_str()))
            .cloned()
            .unwrap_or_else(|| a.to_string());
        let key = if matches!(change, RuleChange::Before) {
            "loadBefore"
        } else {
            "loadAfter"
        };
        let item = map
            .entry(name)
            .or_insert(json!({}))
            .as_object_mut()
            .context("invalid mod rules")?;
        item.entry(key)
            .or_insert(json!({}))
            .as_object_mut()
            .context("invalid rule edges")?
            .insert(b.to_string(), json!({}));
    }
    let new = serde_json::to_string_pretty(&doc)?;
    Rules::parse(&new)?;
    save_document(&path, old.as_deref(), new.as_bytes())
}
pub fn import_rules(i: &InstanceConfig, dir: &Path) -> Result<Vec<String>> {
    let mut updates = vec![];
    let mut names = vec![];
    for name in ["communityRules.json", "userRules.json"] {
        if let Some(p) = find(dir, name) {
            let text = fs::read_to_string(p)?;
            Rules::parse(&text)?;
            let path = rule_path(i, name)?;
            updates.push(DocumentEdit {
                original: optional_read(&path)?,
                path,
                contents: text.into_bytes(),
            });
            names.push(name.to_owned());
        }
    }
    ensure!(!updates.is_empty(), "no rules found");
    save_documents(&rule_path(i, "")?, &updates)?;
    Ok(names)
}
