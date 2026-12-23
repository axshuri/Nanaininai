use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::models::LanProfile;

/// Loads/saves editable LAN profiles.
///
/// The bundled SCHOOL-18-PC example is a default only - nothing in the engine
/// hard-codes these values. The file format is JSON, compatible with the
/// original C# `profiles.json` (PascalCase field names).
pub struct ProfileStore {
    file_path: PathBuf,
    profiles: Mutex<Vec<LanProfile>>,
    read_only: bool,
}

impl ProfileStore {
    /// Default profile file: `%ProgramData%\Nanaininai\profiles.json` on Windows.
    pub fn default_file_path() -> PathBuf {
        if cfg!(windows) {
            let base = std::env::var_os("ProgramData")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
            base.join("Nanaininai").join("profiles.json")
        } else {
            let base = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            base.join("nanaininai").join("profiles.json")
        }
    }

    /// Opens the store at the default location.
    pub fn open() -> Self {
        Self::open_at(Self::default_file_path())
    }

    /// Opens the store at an explicit path. Missing/empty stores are seeded
    /// with the bundled SCHOOL-18-PC profile and saved.
    pub fn open_at(file_path: impl AsRef<Path>) -> Self {
        let file_path = file_path.as_ref().to_path_buf();
        let mut store = Self {
            file_path: file_path.clone(),
            profiles: Mutex::new(Vec::new()),
            read_only: false,
        };
        let loaded = Self::load_from(&file_path);
        if loaded.is_empty() {
            *store.profiles.lock().unwrap() = vec![Self::default_school_profile()];
            store.read_only = store.save().is_err();
        } else {
            *store.profiles.lock().unwrap() = loaded;
        }
        store
    }

    /// True when the profile file could not be written (in-memory only).
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    pub fn list(&self) -> Vec<LanProfile> {
        self.profiles.lock().unwrap().clone()
    }

    pub fn find(&self, name: &str) -> Option<LanProfile> {
        self.profiles
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .cloned()
    }

    /// Adds or replaces a profile by name and saves the store.
    pub fn upsert(&self, profile: LanProfile) -> std::io::Result<()> {
        {
            let mut guard = self.profiles.lock().unwrap();
            if let Some(existing) = guard
                .iter_mut()
                .find(|p| p.name.eq_ignore_ascii_case(&profile.name))
            {
                *existing = profile;
            } else {
                guard.push(profile);
            }
        }
        self.save()
    }

    /// Removes a profile by name and saves the store.
    pub fn remove(&self, name: &str) -> std::io::Result<bool> {
        let removed = {
            let mut guard = self.profiles.lock().unwrap();
            let before = guard.len();
            guard.retain(|p| !p.name.eq_ignore_ascii_case(name));
            guard.len() != before
        };
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// The bundled SCHOOL-18-PC example profile.
    pub fn default_school_profile() -> LanProfile {
        LanProfile {
            name: "SCHOOL-18-PC".to_string(),
            network_cidr: "192.168.10.0/24".to_string(),
            gateway: "192.168.10.1".to_string(),
            start_ip: "192.168.10.10".to_string(),
            pc_count: 18,
            name_prefix: "SCHOOL-PC".to_string(),
            name_padding: 2,
            reserved_ips: vec!["192.168.10.2".to_string(), "192.168.10.3".to_string()],
            preferred_dns: Some("192.168.10.1".to_string()),
            alternate_dns: Some("8.8.8.8".to_string()),
        }
    }

    fn load_from(path: &Path) -> Vec<LanProfile> {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str::<Vec<LanProfile>>(&text).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let profiles = self.profiles.lock().unwrap().clone();
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&profiles)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&self.file_path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundles_school_profile() {
        let p = ProfileStore::default_school_profile();
        assert_eq!(p.name, "SCHOOL-18-PC");
        assert_eq!(p.network_cidr, "192.168.10.0/24");
        assert_eq!(p.gateway, "192.168.10.1");
        assert_eq!(p.start_ip, "192.168.10.10");
        assert_eq!(p.pc_count, 18);
        assert_eq!(p.name_prefix, "SCHOOL-PC");
    }

    #[test]
    fn seeds_missing_file_and_reloads() {
        let dir =
            std::env::temp_dir().join(format!("nanaininai-profile-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("profiles.json");
        let store = ProfileStore::open_at(&path);
        assert_eq!(store.list().len(), 1);
        assert!(path.exists());
        let again = ProfileStore::open_at(&path);
        assert_eq!(again.list()[0].pc_count, 18);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
