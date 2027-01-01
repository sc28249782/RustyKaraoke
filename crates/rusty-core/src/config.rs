//! App configuration — RE-IMPLEMENTED (not oracle-gated) per the spec's scope
//! decisions: settings are our own design, persisted as JSON next to the
//! working directory. Defaults mirror the original's spirit (Data/Database.db3,
//! Songs/NCN, Songs/KAR relative to the app dir; final layout is M4's call).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub database_path: PathBuf,
    pub ncn_path: PathBuf,
    pub kar_path: PathBuf,
    /// SF2 soundfont for playback (M4; empty = set via UI later).
    pub soundfont_path: PathBuf,
}

impl Config {
    pub fn defaults() -> Config {
        Config {
            database_path: PathBuf::from("Data/Database.db3"),
            ncn_path: PathBuf::from("Songs/NCN"),
            kar_path: PathBuf::from("Songs/KAR"),
            soundfont_path: PathBuf::new(),
        }
    }

    /// Load from `path`; missing/invalid file → defaults (never fails hard).
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(_) => return Ok(Self::defaults()),
        };
        let v: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("invalid config JSON in {}: {e}", path.display()))?;
        let get = |k: &str| -> PathBuf {
            v.get(k)
                .and_then(|x| x.as_str())
                .map(PathBuf::from)
                .unwrap_or_else(|| Self::defaults().field(k))
        };
        Ok(Config {
            database_path: get("database_path"),
            ncn_path: get("ncn_path"),
            kar_path: get("kar_path"),
            soundfont_path: get("soundfont_path"),
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let v = serde_json::json!({
            "database_path": self.database_path.to_string_lossy(),
            "ncn_path": self.ncn_path.to_string_lossy(),
            "kar_path": self.kar_path.to_string_lossy(),
            "soundfont_path": self.soundfont_path.to_string_lossy(),
        });
        std::fs::write(path, serde_json::to_string_pretty(&v).unwrap())
            .map_err(|e| format!("write {}: {e}", path.display()))
    }

    fn field(&self, k: &str) -> PathBuf {
        match k {
            "database_path" => self.database_path.clone(),
            "ncn_path" => self.ncn_path.clone(),
            "soundfont_path" => self.soundfont_path.clone(),
            _ => self.kar_path.clone(),
        }
    }
}
