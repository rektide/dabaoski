//! Atomic, flock-serialized `$XDG_STATE_HOME/dabaoski/state.toml` UI state persistence
//! backed by `figment2`, `toml_edit`, and `tempfile`.
//!
//! Never stores CTAP2 PINs, private keys, or credential secrets. Automatically
//! runs in-memory when `persist == false` (e.g. Rune headless `--snap`/`--tree`).

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use figment2::Figment;
use figment2::providers::{Env, Format, Serialized, Toml};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

/// Canonical `dabaoski-omni` capability block string IDs.
pub const OMNI_BLOCK_IDS: [&str; 6] = [
    "presence",
    "captouch",
    "info",
    "creds",
    "flows",
    "wire",
];

/// Default 3×2 column arrangement for `dabaoski-omni`.
pub fn default_omni_columns() -> Vec<Vec<String>> {
    vec![
        vec!["presence".to_string(), "captouch".to_string()],
        vec!["info".to_string(), "creds".to_string()],
        vec!["flows".to_string(), "wire".to_string()],
    ]
}

fn default_column_for_block(id: &str) -> usize {
    match id {
        "presence" | "captouch" => 0,
        "info" | "creds" => 1,
        _ => 2,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct UiPrefs {
    /// Preferred connection target (`"auto"`, `"usb"`, or `"sim"`).
    pub target_mode: String,
    /// Preferred serial wire codec (`"postcard"`, `"auto"`, `"jsonl"`, `"kv"`).
    pub wire_mode: String,
    /// Preferred portrait cut (`"league"` or `"raster"`).
    pub cut_style: String,
    /// Active tab index in `dabaoski-workbench`.
    pub workbench_tab: usize,
    /// Saved logical window size for `dabaoski-omni`.
    pub omni_size: (f32, f32),
    /// Saved logical window size for `dabaoski-workbench`.
    pub workbench_size: (f32, f32),
    /// Whether simulated Dabao auto-confirms User Presence touches (`true`) or waits for UI click (`false`).
    pub sim_auto_touch: bool,
    /// Persisted 3-column block order for `dabaoski-omni`.
    #[serde(default = "default_omni_columns")]
    pub omni_columns: Vec<Vec<String>>,
    /// Persisted list of rolled-up (collapsed) block IDs in `dabaoski-omni`.
    #[serde(default)]
    pub omni_collapsed: Vec<String>,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            target_mode: "auto".to_string(),
            wire_mode: "postcard".to_string(),
            cut_style: "league".to_string(),
            workbench_tab: 0,
            omni_size: (1260.0, 820.0),
            workbench_size: (1180.0, 780.0),
            sim_auto_touch: true,
            omni_columns: default_omni_columns(),
            omni_collapsed: Vec::new(),
        }
    }
}

impl UiPrefs {
    /// Normalizes `omni_columns` and `omni_collapsed` so all 6 canonical Omni blocks appear
    /// exactly once across 3 columns even if `state.toml` was hand-edited or upgraded.
    pub fn sanitize(&mut self) {
        let mut cols: Vec<Vec<String>> = vec![Vec::new(), Vec::new(), Vec::new()];
        let mut seen: HashSet<&'static str> = HashSet::with_capacity(OMNI_BLOCK_IDS.len());

        for (col_idx, raw_col) in self.omni_columns.iter().enumerate() {
            let target_col = col_idx.min(2);
            for raw_id in raw_col {
                if let Some(&canonical) = OMNI_BLOCK_IDS.iter().find(|&&id| id == raw_id)
                    && seen.insert(canonical)
                {
                    cols[target_col].push(canonical.to_string());
                }
            }
        }

        for &canonical in &OMNI_BLOCK_IDS {
            if seen.insert(canonical) {
                cols[default_column_for_block(canonical)].push(canonical.to_string());
            }
        }
        self.omni_columns = cols;

        let mut seen_collapsed: HashSet<&'static str> = HashSet::with_capacity(OMNI_BLOCK_IDS.len());
        let mut cleaned_collapsed = Vec::new();
        for raw_id in &self.omni_collapsed {
            if let Some(&canonical) = OMNI_BLOCK_IDS.iter().find(|&&id| id == raw_id)
                && seen_collapsed.insert(canonical)
            {
                cleaned_collapsed.push(canonical.to_string());
            }
        }
        self.omni_collapsed = cleaned_collapsed;
    }
}

#[derive(Clone, Debug)]
pub struct PrefsStore {
    path: Option<PathBuf>,
    lock_path: Option<PathBuf>,
    legacy_path: Option<PathBuf>,
}

impl PrefsStore {
    pub fn open(persist: bool) -> (Self, UiPrefs) {
        if !persist {
            return (
                Self {
                    path: None,
                    lock_path: None,
                    legacy_path: None,
                },
                UiPrefs::default(),
            );
        }

        let state_root = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("."));
        let file_name = if std::env::var_os("DABAOSKI_DEMO").is_some() {
            "demo-state.toml"
        } else {
            "state.toml"
        };
        Self::open_with_legacy(
            state_root.join("dabaoski").join(file_name),
            Some(state_root.join("baosk").join(file_name)),
        )
    }

    /// Opens a persistent `PrefsStore` backed by an explicit TOML file path.
    pub fn open_at(path: PathBuf) -> (Self, UiPrefs) {
        Self::open_with_legacy(path, None)
    }

    fn open_with_legacy(path: PathBuf, legacy_path: Option<PathBuf>) -> (Self, UiPrefs) {
        let lock_path = path
            .parent()
            .map(|p| p.join("state.lock"))
            .unwrap_or_else(|| PathBuf::from("state.lock"));
        let load_path = Self::load_path(&path, legacy_path.as_deref());

        let mut fig = Figment::from(Serialized::defaults(UiPrefs::default()));
        if load_path.exists() {
            fig = fig.merge(Toml::file(load_path));
        }
        fig = fig.merge(Env::prefixed("DABAOSKI_UI_"));

        let mut prefs = fig.extract::<UiPrefs>().unwrap_or_default();
        prefs.sanitize();
        (
            Self {
                path: Some(path),
                lock_path: Some(lock_path),
                legacy_path,
            },
            prefs,
        )
    }

    fn load_path<'a>(path: &'a Path, legacy_path: Option<&'a Path>) -> &'a Path {
        match legacy_path {
            Some(legacy_path) if !path.exists() => legacy_path,
            _ => path,
        }
    }

    /// Atomically update a field slice in `state.toml` under `flock` without clobbering
    /// concurrent edits from sibling micro-apps, `dabaoski-omni`, or `dabaoski-workbench`.
    pub fn update(&self, mutate: impl FnOnce(&mut UiPrefs)) -> Result<(), String> {
        let (Some(path), Some(lock_path)) = (&self.path, &self.lock_path) else {
            return Ok(());
        };
        let Some(parent) = path.parent() else {
            return Ok(());
        };
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;

        let lock_file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(lock_path)
            .map_err(|e| format!("failed to open {}: {e}", lock_path.display()))?;

        let rc = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX) };
        if rc != 0 {
            return Err("flock(state.lock) failed".to_string());
        }

        // Read the legacy file only until a new file has been atomically written.
        let load_path = Self::load_path(path, self.legacy_path.as_deref());
        let mut current = if load_path.exists() {
            Figment::from(Serialized::defaults(UiPrefs::default()))
                .merge(Toml::file(load_path))
                .extract::<UiPrefs>()
                .map_err(|e| {
                    format!("cannot load preferences from {}: {e}", load_path.display())
                })?
        } else {
            UiPrefs::default()
        };

        current.sanitize();
        mutate(&mut current);
        current.sanitize();

        let serialized = toml_edit::ser::to_string_pretty(&current)
            .map_err(|e| format!("TOML serialize failed: {e}"))?;
        let mut tmp = NamedTempFile::new_in(parent)
            .map_err(|e| format!("NamedTempFile failed in {}: {e}", parent.display()))?;
        tmp.write_all(serialized.as_bytes())
            .and_then(|()| tmp.as_file().sync_all())
            .map_err(|e| format!("failed writing temp state.toml: {e}"))?;
        tmp.persist(path)
            .map_err(|e| format!("atomic persist to {} failed: {e}", path.display()))?;

        let _ = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_UN) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn first_write_carries_legacy_preferences_into_the_new_directory() {
        let dir = TempDir::new().expect("tempdir");
        let legacy_path = dir.path().join("baosk/state.toml");
        let path = dir.path().join("dabaoski/state.toml");
        let (legacy_store, _) = PrefsStore::open_at(legacy_path.clone());
        legacy_store
            .update(|prefs| prefs.workbench_tab = 4)
            .expect("save legacy preferences");

        let (store, initial) =
            PrefsStore::open_with_legacy(path.clone(), Some(legacy_path.clone()));
        assert_eq!(initial.workbench_tab, 4);
        assert!(!path.exists());
        store
            .update(|prefs| prefs.omni_collapsed.push("wire".into()))
            .expect("save migrated preferences");
        legacy_store
            .update(|prefs| prefs.workbench_tab = 1)
            .expect("edit the legacy file");

        let (_, reloaded) = PrefsStore::open_with_legacy(path, Some(legacy_path));
        assert_eq!(reloaded.workbench_tab, 4);
        assert_eq!(reloaded.omni_collapsed, ["wire"]);
    }

    #[test]
    fn omni_layout_and_collapsed_roundtrip_via_toml() {
        let dir = TempDir::new().expect("tempdir");
        let path = dir.path().join("state.toml");

        let (store, initial) = PrefsStore::open_at(path.clone());
        assert_eq!(initial.omni_columns, default_omni_columns());
        assert!(initial.omni_collapsed.is_empty());

        let custom_cols = vec![
            vec!["wire".to_string(), "presence".to_string(), "captouch".to_string()],
            vec![],
            vec!["flows".to_string(), "info".to_string(), "creds".to_string()],
        ];
        let custom_collapsed = vec!["wire".to_string(), "info".to_string()];

        store
            .update(|p| {
                p.omni_columns = custom_cols.clone();
                p.omni_collapsed = custom_collapsed.clone();
            })
            .expect("atomic save");

        let (_, reloaded) = PrefsStore::open_at(path);
        assert_eq!(reloaded.omni_columns, custom_cols);
        assert_eq!(reloaded.omni_collapsed, custom_collapsed);
    }

    #[test]
    fn sanitize_repairs_duplicates_unknowns_missing_blocks_and_extra_columns() {
        let dir = TempDir::new().expect("tempdir");
        let path = dir.path().join("state.toml");

        // Simulate a hand-edited state.toml with duplicates, unknown block IDs,
        // missing blocks ("creds", "flows"), and a 4th column.
        let raw_toml = r#"
target_mode = "auto"
wire_mode = "postcard"
cut_style = "league"
workbench_tab = 0
omni_size = [1260.0, 820.0]
workbench_size = [1180.0, 780.0]
sim_auto_touch = true
omni_columns = [
    ["wire", "bogus", "wire"],
    ["presence"],
    [],
    ["captouch", "info"]
]
omni_collapsed = ["wire", "unknown", "wire", "info"]
"#;
        fs::write(&path, raw_toml).expect("write malformed prefs");

        let (_, loaded) = PrefsStore::open_at(path);
        assert_eq!(loaded.omni_columns.len(), 3);
        // Col 0 keeps unique "wire", Col 1 keeps "presence" + missing default col-1 "creds",
        // Col 2 absorbs overflowed col-3 ("captouch", "info") + missing default col-2 "flows".
        assert_eq!(loaded.omni_columns[0], vec!["wire"]);
        assert_eq!(loaded.omni_columns[1], vec!["presence", "creds"]);
        assert_eq!(loaded.omni_columns[2], vec!["captouch", "info", "flows"]);

        // Every canonical block appears exactly once.
        let flat: Vec<&str> = loaded
            .omni_columns
            .iter()
            .flat_map(|c| c.iter().map(String::as_str))
            .collect();
        assert_eq!(flat.len(), OMNI_BLOCK_IDS.len());
        for id in OMNI_BLOCK_IDS {
            assert_eq!(
                flat.iter().filter(|&&x| x == id).count(),
                1,
                "block {id} should appear exactly once"
            );
        }

        assert_eq!(loaded.omni_collapsed, vec!["wire", "info"]);
    }

    #[test]
    fn upgrading_legacy_state_toml_without_omni_fields_uses_defaults() {
        let dir = TempDir::new().expect("tempdir");
        let path = dir.path().join("state.toml");

        let legacy_toml = r#"
target_mode = "sim"
wire_mode = "postcard"
cut_style = "raster"
workbench_tab = 2
omni_size = [1260.0, 820.0]
workbench_size = [1180.0, 780.0]
sim_auto_touch = false
"#;
        fs::write(&path, legacy_toml).expect("write legacy prefs");

        let (_, loaded) = PrefsStore::open_at(path);
        assert_eq!(loaded.target_mode, "sim");
        assert_eq!(loaded.cut_style, "raster");
        assert_eq!(loaded.omni_columns, default_omni_columns());
        assert!(loaded.omni_collapsed.is_empty());
    }
}
