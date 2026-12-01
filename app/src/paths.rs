//! Where Copperwick keeps things.
//!
//! - macOS: `~/Library/Application Support/Copperwick`
//! - Windows: `%APPDATA%\Copperwick`
//! - Linux: `$XDG_DATA_HOME/copperwick` (default `~/.local/share/copperwick`)
//!
//! `COPPERWICK_HOME` overrides the folder (tests, headless captures, portable installs: a
//! `portable.txt` beside the Windows executable puts the data in `Data\` next to it).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn resolve() -> Paths {
        if let Some(home) = std::env::var_os("COPPERWICK_HOME").filter(|v| !v.is_empty()) {
            return Paths { root: PathBuf::from(home) };
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
            && dir.join("portable.txt").exists()
        {
            return Paths { root: dir.join("Data") };
        }
        Paths { root: default_root() }
    }

    pub fn at(root: impl Into<PathBuf>) -> Paths {
        Paths { root: root.into() }
    }

    pub fn db(&self) -> PathBuf {
        self.root.join("copperwick.db")
    }
    pub fn keyinfo(&self) -> PathBuf {
        self.root.join("copperwick.keyinfo")
    }
    pub fn keyfile(&self) -> PathBuf {
        self.root.join("copperwick.key")
    }
    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    pub fn license(&self) -> PathBuf {
        self.root.join("license.json")
    }
    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }
    pub fn models(&self) -> PathBuf {
        self.root.join("models")
    }
    pub fn exists(&self) -> bool {
        self.db().exists()
    }
}

fn default_root() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join("Copperwick")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"))
            .join("Copperwick")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local").join("share"))
            .join("copperwick")
    }
}

/// The user's Downloads folder (where bank exports usually land), for file dialogs.
pub fn downloads() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)?;
    let d = home.join("Downloads");
    d.is_dir().then_some(d)
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}
