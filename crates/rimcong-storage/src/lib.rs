//! Catalog cache, FTS and recoverable writes.
use anyhow::{Context, Result, ensure};
use rimcong_domain::{ModRecord, PackageId, Profile};
use rusqlite::{Connection, params};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub struct Store(Connection);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS mods(path TEXT PRIMARY KEY, fingerprint TEXT NOT NULL, json TEXT NOT NULL);
 CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(id,name,author);
 CREATE TABLE IF NOT EXISTS desktop_settings(id INTEGER PRIMARY KEY CHECK(id=1),strict_save INTEGER NOT NULL,dense INTEGER NOT NULL);
 CREATE TABLE IF NOT EXISTS organization(id INTEGER PRIMARY KEY CHECK(id=1),json TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS favorites(id TEXT PRIMARY KEY);
 CREATE TABLE IF NOT EXISTS profiles(name TEXT PRIMARY KEY, json TEXT NOT NULL);")?;
        Ok(Self(conn))
    }
    pub fn cache(&self) -> Result<HashMap<PathBuf, (String, ModRecord)>> {
        let mut query = self.0.prepare("SELECT fingerprint,json FROM mods")?;
        let mut cache = HashMap::new();
        for row in query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (key, json) = row?;
            if let Ok(record) = serde_json::from_str::<ModRecord>(&json) {
                cache.insert(record.path.clone(), (key, record));
            }
        }
        Ok(cache)
    }
    pub fn index(&mut self, entries: &[(String, ModRecord)]) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute_batch("DELETE FROM mods; DELETE FROM search;")?;
        {
            let mut insert = tx.prepare("INSERT INTO mods VALUES(?,?,?)")?;
            let mut search = tx.prepare("INSERT INTO search VALUES(?,?,?)")?;
            for (hash, m) in entries {
                insert.execute(params![
                    m.path.to_str().context("non-UTF8 path")?,
                    hash,
                    serde_json::to_string(m)?
                ])?;
                search.execute(params![m.id.as_str(), m.name, m.author])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn search(&self, query: &str) -> Result<Vec<PackageId>> {
        let terms = query
            .split_whitespace()
            .map(|s| format!(r#""{}"*"#, s.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" ");
        let mut stmt=self.0.prepare("SELECT DISTINCT id FROM search WHERE search MATCH ?1 UNION SELECT id FROM search WHERE instr(lower(name),lower(?2))>0 OR instr(lower(id),lower(?2))>0 OR instr(lower(author),lower(?2))>0")?;
        if terms.is_empty() {
            return Ok(vec![]);
        }
        stmt.query_map(params![terms, query], |r| r.get::<_, String>(0))?
            .map(|v| PackageId::try_from(v?).map_err(anyhow::Error::msg))
            .collect()
    }
    pub fn organization(&self) -> Result<String> {
        use rusqlite::OptionalExtension;
        Ok(self
            .0
            .query_row("SELECT json FROM organization WHERE id=1", [], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| "{}".into()))
    }
    pub fn save_organization(&self, json: &str) -> Result<()> {
        self.0
            .execute("INSERT OR REPLACE INTO organization VALUES(1,?)", [json])?;
        Ok(())
    }
    pub fn desktop_settings(&self) -> Result<(bool, bool)> {
        use rusqlite::OptionalExtension;
        Ok(self
            .0
            .query_row(
                "SELECT strict_save,dense FROM desktop_settings WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .unwrap_or_default())
    }
    pub fn save_desktop_settings(&self, strict: bool, dense: bool) -> Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO desktop_settings VALUES(1,?,?)",
            params![strict, dense],
        )?;
        Ok(())
    }
    pub fn favorites(&self) -> Result<std::collections::HashSet<PackageId>> {
        let mut stmt = self.0.prepare("SELECT id FROM favorites")?;
        stmt.query_map([], |r| r.get::<_, String>(0))?
            .map(|v| PackageId::try_from(v?).map_err(anyhow::Error::msg))
            .collect()
    }
    pub fn toggle_favorite(&self, id: &PackageId) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        if tx.execute("DELETE FROM favorites WHERE id=?", [id.as_str()])? == 0 {
            tx.execute("INSERT INTO favorites VALUES(?)", [id.as_str()])?;
        }
        Ok(tx.commit()?)
    }
    pub fn save_profile(&self, name: &str, profile: &Profile) -> Result<()> {
        Ok(self.stage_profile(name, profile)?.commit()?)
    }
    pub fn stage_profile(
        &self,
        name: &str,
        profile: &Profile,
    ) -> Result<rusqlite::Transaction<'_>> {
        ensure!(!name.trim().is_empty(), "empty profile name");
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO profiles VALUES(?,?)",
            params![name, serde_json::to_string(profile)?],
        )?;
        Ok(tx)
    }
    pub fn profile(&self, name: &str) -> Result<Profile> {
        let json: String =
            self.0
                .query_row("SELECT json FROM profiles WHERE name=?", [name], |r| {
                    r.get(0)
                })?;
        Ok(serde_json::from_str(&json)?)
    }
    pub fn profiles(&self) -> Result<Vec<String>> {
        Ok(self
            .0
            .prepare("SELECT name FROM profiles ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn delete_profile(&self, name: &str) -> Result<()> {
        ensure!(
            self.0
                .execute("DELETE FROM profiles WHERE name=?", [name])?
                == 1,
            "unknown profile"
        );
        Ok(())
    }
}

fn durable_temp(dir: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}
fn sync_dir(_dir: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(_dir)?.sync_all()?;
    Ok(())
}
fn lock_directory(dir: &Path) -> Result<File> {
    let backups = dir.join(".rimcong/backups");
    fs::create_dir_all(&backups)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(backups.join("write.lock"))?;
    lock.try_lock().context("another save in progress")?;
    Ok(lock)
}
/// Compare against the original scan and serialize writers before replacing the file.
pub fn atomic_write(path: &Path, expected: &[u8], bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("no parent")?;
    let _lock = lock_directory(dir)?;
    replace_locked(path, expected, bytes)
}
fn replace_locked(path: &Path, expected: &[u8], bytes: &[u8]) -> Result<()> {
    write_locked(path, expected, bytes, &mut false)
}
fn write_locked(path: &Path, expected: &[u8], bytes: &[u8], committed: &mut bool) -> Result<()> {
    let dir = path.parent().context("no parent")?;
    let backups = dir.join(".rimcong/backups");
    ensure!(path.symlink_metadata()?.is_file(), "expected regular file");
    ensure!(
        fs::read(path)? == expected,
        "configuration changed on disk, rescan first"
    );
    if expected == bytes {
        return Ok(());
    }
    let mut temp = durable_temp(dir, bytes)?;
    temp.as_file_mut()
        .set_permissions(fs::metadata(path)?.permissions())?;
    let prefix = format!("{}.", path.file_name().unwrap().to_string_lossy());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    durable_temp(&backups, expected)?
        .persist_noclobber(backups.join(format!("{prefix}{stamp:032}.bak")))?;
    sync_dir(&backups)?;
    ensure!(
        fs::read(path)? == expected,
        "configuration changed during save"
    );
    temp.persist(path)?;
    *committed = true;
    let committed = || format!("{} 已写入，备份编号 {stamp:032}", path.display());
    sync_dir(dir).with_context(committed)?;
    for old in backup_files(path)
        .with_context(committed)?
        .into_iter()
        .skip(20)
    {
        fs::remove_file(old).with_context(committed)?;
    }
    Ok(())
}
pub fn backup_files(path: &Path) -> Result<Vec<PathBuf>> {
    let backups = path.parent().context("no parent")?.join(".rimcong/backups");
    if !backups.try_exists()? {
        return Ok(vec![]);
    }
    let prefix = format!(
        "{}.",
        path.file_name()
            .context("invalid config name")?
            .to_string_lossy()
    );
    let mut files: Vec<_> = fs::read_dir(&backups)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            e.file_name()
                .to_str()
                .and_then(|s| s.strip_prefix(&prefix))
                .and_then(|s| s.strip_suffix(".bak"))
                .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit()))
        })
        .map(|e| e.path())
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    Ok(files)
}

/// Snapshotted edit of a small, optionally new file. Never overwrite a concurrent creation.
pub fn save_document(path: &Path, expected: Option<&[u8]>, bytes: &[u8]) -> Result<()> {
    if let Some(old) = expected {
        return atomic_write(path, old, bytes);
    }
    let parent = path.parent().context("missing parent")?;
    let dir = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(dir)?;
    create_document(dir, path, bytes, &mut false)
}
fn create_document(dir: &Path, path: &Path, bytes: &[u8], committed: &mut bool) -> Result<()> {
    durable_temp(dir, bytes)?.persist_noclobber(path)?;
    *committed = true;
    sync_dir(dir).with_context(|| format!("{} 已写入，目录同步失败", path.display()))
}

/// Rule imports share one directory lock. Revert earlier writes on a later failure,
/// but never replace bytes that another program has subsequently edited.
pub struct DocumentEdit {
    pub path: PathBuf,
    pub original: Option<Vec<u8>>,
    pub contents: Vec<u8>,
}
impl DocumentEdit {
    fn revert(&self) -> Result<()> {
        if let Some(old) = &self.original {
            return replace_locked(&self.path, &self.contents, old);
        }
        ensure!(
            self.path.symlink_metadata()?.is_file() && fs::read(&self.path)? == self.contents,
            "document changed during import"
        );
        fs::remove_file(&self.path)?;
        sync_dir(self.path.parent().context("no parent")?)
    }
}
pub fn save_documents(dir: &Path, edits: &[DocumentEdit]) -> Result<()> {
    let _lock = lock_directory(dir)?;
    for edit in edits {
        ensure!(
            edit.path.parent() == Some(dir),
            "unexpected document directory"
        );
        if let Some(old) = &edit.original {
            ensure!(
                edit.path.symlink_metadata()?.is_file() && fs::read(&edit.path)? == *old,
                "invalid or modified target {}",
                edit.path.display()
            );
        } else {
            ensure!(
                edit.path
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
                "target exists {}",
                edit.path.display()
            );
        }
    }
    for (index, edit) in edits.iter().enumerate() {
        let mut committed = false;
        let result = match &edit.original {
            Some(old) => write_locked(&edit.path, old, &edit.contents, &mut committed),
            None => create_document(dir, &edit.path, &edit.contents, &mut committed),
        };
        if let Err(err) = result {
            for done in edits[..index + usize::from(committed)].iter().rev() {
                done.revert().with_context(|| {
                    format!(
                        "{} 导入失败 ({err:#})，{} 回滚失败，请核对规则与备份",
                        edit.path.display(),
                        done.path.display()
                    )
                })?;
            }
            return Err(err.context(format!("导入失败，请核对 {}", edit.path.display())));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn import_reverts_first_file_when_second_backup_fails() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let edits = ["communityRules.json".to_owned(), "x".repeat(240)].map(|name| {
            let path = dir.join(name);
            fs::write(&path, b"old").unwrap();
            DocumentEdit {
                path,
                original: Some(b"old".to_vec()),
                contents: b"new".to_vec(),
            }
        });
        // Appending the backup suffix exceeds Linux NAME_MAX for the second file.
        assert!(save_documents(dir, &edits).is_err());
        assert!(!backup_files(&edits[0].path).unwrap().is_empty());
        for edit in edits {
            assert_eq!(fs::read(edit.path).unwrap(), b"old");
        }
    }
    #[test]
    fn backups_and_external_edit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ModsConfig.xml");
        fs::write(&path, [0]).unwrap();
        for i in 0..23 {
            atomic_write(&path, &[i], &[i + 1]).unwrap();
        }
        assert_eq!(
            fs::read_dir(dir.path().join(".rimcong/backups"))
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
                .count(),
            20
        );
        assert!(atomic_write(&path, &[4], &[5]).is_err());
        assert_eq!(fs::read(path).unwrap(), [23]);
    }
}
