//! Atomic, flock-serialized `$XDG_STATE_HOME/baosk/state.toml` UI state persistence
//! backed by `figment2`, `toml_edit`, and `tempfile`.
//!
//! Never stores CTAP2 PINs, private keys, or credential secrets. Automatically
//! runs in-memory when `persist == false` (e.g. Rune headless `--snap`/`--tree`).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::PathBuf;

use figment2::Figment;
use figment2::providers::{Env, Format, Serialized, Toml};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct UiPrefs {
    /// Preferred connection target (`"auto"`, `"usb"`, or `"sim"`).
    pub target_mode: String,
    /// Preferred serial wire codec (`"postcard"`, `"auto"`, `"jsonl"`, `"kv"`).
    pub wire_mode: String,
    /// Preferred portrait cut (`"league"` or `"raster"`).
    pub cut_style: String,
    /// Active tab index in `baosk-workbench`.
    pub workbench_tab: usize,
    /// Saved logical window size for `baosk-omni`.
    pub omni_size: (f32, f32),
    /// Saved logical window size for `baosk-workbench`.
    pub workbench_size: (f32, f32),
    /// Whether simulated Dabao auto-confirms User Presence touches (`true`) or waits for UI click (`false`).
    pub sim_auto_touch: bool,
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
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrefsStore {
    path: Option<PathBuf>,
    lock_path: Option<PathBuf>,
}

impl PrefsStore {
    pub fn open(persist: bool) -> (Self, UiPrefs) {
        if !persist {
            return (
                Self {
                    path: None,
                    lock_path: None,
                },
                UiPrefs::default(),
            );
        }

        let state_root = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = state_root.join("baosk");
        let file_name = if std::env::var_os("BAOSK_DEMO").is_some() {
            "demo-state.toml"
        } else {
            "state.toml"
        };
        let path = dir.join(file_name);
        let lock_path = dir.join("state.lock");

        let mut fig = Figment::from(Serialized::defaults(UiPrefs::default()));
        if path.exists() {
            fig = fig.merge(Toml::file(&path));
        }
        fig = fig.merge(Env::prefixed("BAOSK_UI_"));

        let prefs = fig.extract::<UiPrefs>().unwrap_or_default();
        (
            Self {
                path: Some(path),
                lock_path: Some(lock_path),
            },
            prefs,
        )
    }

    /// Atomically update a field slice in `state.toml` under `flock` without clobbering
    /// concurrent edits from sibling micro-apps, `baosk-omni`, or `baosk-workbench`.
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

        let mut current = if path.exists() {
            Figment::from(Serialized::defaults(UiPrefs::default()))
                .merge(Toml::file(path))
                .extract::<UiPrefs>()
                .map_err(|e| format!("refusing to overwrite malformed {}: {e}", path.display()))?
        } else {
            UiPrefs::default()
        };

        mutate(&mut current);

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
