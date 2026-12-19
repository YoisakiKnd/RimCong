//! External texture encoder contract. No encoder or mod files are bundled.
use std::{
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Debug, Copy, Clone)]
pub enum Preset {
    Quality,
    Compact,
}
/// Implement this interface for future backends such as imutate.
pub trait TextureEncoderBackend: Send + Sync {
    fn command(&self, manifest: &Path, preset: Preset) -> std::io::Result<Command>;
}
pub struct Todds {
    pub executable: PathBuf,
}
impl TextureEncoderBackend for Todds {
    fn command(&self, manifest: &Path, preset: Preset) -> std::io::Result<Command> {
        if !manifest.is_absolute()
            || manifest.extension().is_none_or(|v| v != "txt")
            || !self.executable.is_absolute()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "expected absolute executable and .txt manifest paths",
            ));
        }
        let mut cmd = Command::new(&self.executable);
        let format = match preset {
            Preset::Quality => "BC7",
            Preset::Compact => "BC1",
        };
        cmd.args(["--format", format, "--alpha-format", "BC7", "--progress"])
            .arg(manifest);
        Ok(cmd)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_is_one_argument() {
        let dir = std::env::temp_dir();
        let m = dir.join("selected textures.txt");
        let cmd = Todds {
            executable: dir.join("todds"),
        }
        .command(&m, Preset::Compact)
        .unwrap();
        assert_eq!(cmd.get_args().last().unwrap(), m);
        assert!(!cmd.get_args().any(|a| a == "--overwrite"));
    }
}
