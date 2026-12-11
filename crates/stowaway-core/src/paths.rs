//! Locations for the database, art cache, logs and backups. Portable mode
//! keeps everything beside the executable.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub db: PathBuf,
    pub art: PathBuf,
    pub user_art: PathBuf,
    pub logs: PathBuf,
    pub backups: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    pub fn at(root: &Path, portable: bool) -> AppPaths {
        AppPaths {
            root: root.to_path_buf(),
            db: root.join("library.db"),
            art: root.join("art"),
            user_art: root.join("user_art"),
            logs: root.join("logs"),
            backups: root.join("backups"),
            portable,
        }
    }

    /// Resolves the data root. Order: `LAUNCHED_DATA` or legacy `STOWAWAY_DATA` override (used by tests and
    /// benchmarks), portable mode (a `portable.flag` file or `data` dir beside the exe),
    /// then the existing Stowaway data folder. Keep this stable across the rename
    /// so existing libraries, artwork and settings are available without moving files.
    pub fn resolve() -> AppPaths {
        if let Some(p) =
            std::env::var_os("LAUNCHED_DATA").or_else(|| std::env::var_os("STOWAWAY_DATA"))
        {
            return AppPaths::at(Path::new(&p), false);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("portable.flag").exists() || dir.join("data").is_dir() {
                    return AppPaths::at(&dir.join("data"), true);
                }
            }
        }
        let root = directories::ProjectDirs::from("", "", "Stowaway")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| std::env::temp_dir().join("Stowaway"));
        AppPaths::at(&root, false)
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for d in [
            &self.root,
            &self.art,
            &self.user_art,
            &self.logs,
            &self.backups,
        ] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}
