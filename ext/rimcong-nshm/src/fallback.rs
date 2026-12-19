use super::*;
use anyhow::bail;
impl RimSystemBridge for Native {
    fn discover_installations(&self) -> Result<Vec<InstanceConfig>> {
        Ok(vec![])
    }
    fn reveal_path(&self, _: &Path) -> Result<()> {
        bail!("reveal unsupported")
    }
    fn open_external_uri(&self, _: &str) -> Result<()> {
        bail!("URI unsupported")
    }
    fn save_secret(&self, _: &str, _: &str) -> Result<()> {
        bail!("credentials unsupported")
    }
    fn load_secret(&self, _: &str) -> Result<Option<String>> {
        bail!("credentials unsupported")
    }
    fn spawn_game(&self, _: &InstanceConfig) -> Result<Child> {
        bail!("launch unsupported")
    }
}
