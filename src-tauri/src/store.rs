use crate::model::{self, AppError, Config, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub struct Store {
    pub path: PathBuf,
    pub config: Config,
    pub warnings: Vec<AppError>,
    pub read_only: bool,
}

fn decode(path: &Path) -> Result<Config> {
    let meta = fs::metadata(path).map_err(|e| AppError::new("read_failed", e))?;
    if meta.len() > 32 * 1024 * 1024 {
        return Err(AppError::new("limit", "Configuration exceeds 32 MB"));
    }
    let data = fs::read(path).map_err(|e| AppError::new("read_failed", e))?;
    decode_bytes(&data)
}

fn decode_bytes(data: &[u8]) -> Result<Config> {
    let mut value: serde_json::Value =
        serde_json::from_slice(data).map_err(|e| AppError::new("config_corrupt", e))?;
    let version = value
        .get("schemaVersion")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if version > model::SCHEMA as u64 {
        return Err(AppError::new(
            "schema_version",
            "A newer application wrote this file. Upgrade before editing.",
        ));
    }
    // v2 removes the global search binding and changes the old default main
    // binding to Alt+W. Preserve custom and explicitly disabled main bindings.
    if version < 2 {
        if !value.is_object() {
            return Err(AppError::new("config_corrupt", "Expected a JSON object"));
        }
        if let Some(settings) = value.get_mut("settings").and_then(|s| s.as_object_mut()) {
            settings.remove("searchShortcut");
            if settings
                .get("mainShortcut")
                .and_then(|s| s.as_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("CommandOrControl+Shift+H"))
            {
                settings.insert("mainShortcut".into(), serde_json::json!("Alt+W"));
            }
        }
    }
    // v3 adds workspace status. Missing statuses deserialize as development.
    if version < model::SCHEMA as u64 {
        if !value.is_object() {
            return Err(AppError::new("config_corrupt", "Expected a JSON object"));
        }
        value["schemaVersion"] = serde_json::json!(model::SCHEMA);
    }
    let config: Config =
        serde_json::from_value(value).map_err(|e| AppError::new("config_corrupt", e))?;
    model::validate(&config)?;
    Ok(config)
}

pub fn atomic_write(path: &Path, config: &Config, backup: bool) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::new("write_failed", "No parent directory"))?;
    fs::create_dir_all(parent).map_err(|e| AppError::new("write_failed", e))?;
    let bytes = serde_json::to_vec_pretty(config).map_err(|e| AppError::new("write_failed", e))?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).map_err(|e| AppError::new("write_failed", e))?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|e| AppError::new("write_failed", e))?;
    if backup && path.exists() && decode(path).is_ok() {
        let backup_path = path.with_extension("json.bak");
        let mut copy = tempfile::NamedTempFile::new_in(parent)
            .map_err(|e| AppError::new("write_failed", e))?;
        let mut source = fs::File::open(path).map_err(|e| AppError::new("write_failed", e))?;
        std::io::copy(&mut source, &mut copy)
            .and_then(|_| copy.as_file().sync_all())
            .map_err(|e| AppError::new("write_failed", e))?;
        copy.persist(&backup_path)
            .map_err(|e| AppError::new("write_failed", e))?;
    }
    // tempfile::persist uses atomic replacement on Windows as well as Unix.
    file.persist(path)
        .map_err(|e| AppError::new("write_failed", e))?;
    #[cfg(unix)]
    fs::File::open(parent)
        .and_then(|f| f.sync_all())
        .map_err(|e| AppError::new("write_failed", e))?;
    Ok(())
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let mut store = Self {
            path,
            config: Config::default(),
            warnings: vec![],
            read_only: false,
        };
        if !store.path.exists() {
            // An untouched new device must not replace an existing remote library.
            store.config.updated_at = Some("1970-01-01T00:00:00Z".into());
            if let Err(e) = atomic_write(&store.path, &store.config, false) {
                store.warnings.push(e);
            }
            return store;
        }
        match decode(&store.path) {
            Ok(c) => store.config = c,
            Err(e) if e.code == "schema_version" || e.code == "read_failed" => {
                store.warnings.push(e);
                store.read_only = true;
            }
            Err(e) => {
                store.warnings.push(e);
                let quarantine = store
                    .path
                    .with_extension(format!("corrupt-{}.json", uuid::Uuid::new_v4()));
                if let Err(e) = fs::rename(&store.path, quarantine) {
                    store.warnings.push(AppError::new("write_failed", e));
                    store.read_only = true;
                    return store;
                }
                if let Ok(c) = decode(&store.path.with_extension("json.bak")) {
                    store.config = c;
                    store.warnings.push(AppError::new(
                        "backup_restored",
                        "Restored last valid backup",
                    ));
                }
                if let Err(e) = atomic_write(&store.path, &store.config, false) {
                    store.warnings.push(e);
                }
            }
        }
        store
    }
    pub fn save(&mut self, mut config: Config) -> Result<Config> {
        if self.read_only {
            return Err(AppError::new(
                "read_only",
                "Resolve configuration access/version warning before saving",
            ));
        }
        if config.revision != self.config.revision {
            return Err(AppError::new(
                "revision_conflict",
                "Configuration changed; reload and try again",
            ));
        }
        model::validate(&config)?;
        // Existing, temporarily offline workspaces remain editable. New/changed paths must exist.
        for w in &config.workspaces {
            if !self
                .config
                .workspaces
                .iter()
                .any(|old| old.id == w.id && old.target == w.target)
            {
                model::validate_target(&w.target, true)?;
            }
        }
        config.revision += 1;
        config.updated_at = Some(chrono::Utc::now().to_rfc3339());
        atomic_write(&self.path, &config, true)?;
        self.config = config.clone();
        Ok(config)
    }
    pub fn import(&mut self, path: &Path) -> Result<Config> {
        let mut config = decode(path)?;
        config.revision = self.config.revision;
        // Import may include offline paths, but structural and URI validation still applies.
        if self.read_only {
            return Err(AppError::new(
                "read_only",
                "Cannot overwrite protected configuration",
            ));
        }
        config.revision += 1;
        config.updated_at = Some(chrono::Utc::now().to_rfc3339());
        atomic_write(&self.path, &config, true)?;
        self.config = config.clone();
        Ok(config)
    }

    pub fn sync_snapshot(&self) -> Result<(Vec<u8>, String)> {
        if self.read_only {
            return Err(AppError::new("read_only", "Configuration is protected"));
        }
        // Revision and sync time belong to this device's transaction, not the payload.
        let mut config = self.config.clone();
        config.revision = 0;
        config.updated_at = None;
        let content = serde_json::to_vec(&config)
            .map_err(|_| AppError::new("write_failed", "Could not encode configuration"))?;
        if content.len() > crate::config_sync::MAX_CONTENT {
            return Err(AppError::new(
                "limit",
                "Synchronized configuration exceeds 1 MiB",
            ));
        }
        let updated_at = match &self.config.updated_at {
            Some(timestamp) => timestamp.clone(),
            None => chrono::DateTime::<chrono::Utc>::from(
                fs::metadata(&self.path)
                    .and_then(|meta| meta.modified())
                    .map_err(|_| {
                        AppError::new("read_failed", "Could not read configuration time")
                    })?,
            )
            .to_rfc3339(),
        };
        Ok((content, updated_at))
    }

    // The caller holds the same Store mutex used by the UI, CLI and assistant.
    pub fn apply_sync(
        &mut self,
        content: &[u8],
        updated_at: &str,
        expected: &str,
    ) -> Result<Config> {
        if content.len() > crate::config_sync::MAX_CONTENT {
            return Err(AppError::new(
                "limit",
                "Synchronized configuration exceeds 1 MiB",
            ));
        }
        chrono::DateTime::parse_from_rfc3339(updated_at)
            .map_err(|_| AppError::new("invalid_config", "Invalid synchronization timestamp"))?;
        let mut config = decode_bytes(content)?;
        let (current, _) = self.sync_snapshot()?;
        if crate::config_sync::sha256(&current) != expected {
            return Err(AppError::new(
                "revision_conflict",
                "Configuration changed during synchronization",
            ));
        }
        // Like backup import, accept structurally valid paths that are offline here.
        config.revision = self.config.revision + 1;
        config.updated_at = Some(updated_at.to_owned());
        atomic_write(&self.path, &config, true)?;
        self.config = config.clone();
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_backup_recovery_and_revision() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut s = Store::load(path.clone());
        let c = s.config.clone();
        s.save(c.clone()).unwrap();
        assert_eq!(s.save(c).unwrap_err().code, "revision_conflict");
        fs::write(&path, "{broken").unwrap();
        let s = Store::load(path.clone());
        assert!(s.warnings.iter().any(|e| e.code == "backup_restored"));
        assert!(decode(&path).is_ok());
        assert!(fs::read_dir(dir.path()).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("corrupt-")));
    }
    #[test]
    fn future_schema_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"schemaVersion":999}"#).unwrap();
        let mut s = Store::load(path.clone());
        assert!(s.read_only);
        assert!(s.save(Config::default()).is_err());
        assert!(fs::read_to_string(path).unwrap().contains("999"));
    }
    #[test]
    fn migrates_v0() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"workspaces":[],"groups":[],"tags":[]}"#).unwrap();
        assert_eq!(Store::load(path).config.schema_version, model::SCHEMA);
    }
    #[test]
    fn migrates_global_shortcuts_without_losing_custom_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        for (old, expected) in [
            ("CommandOrControl+Shift+H", "Alt+W"),
            ("Control+Alt+P", "Control+Alt+P"),
            ("", ""),
        ] {
            let config = serde_json::json!({"schemaVersion":1,"settings":{"language":"zh","mainShortcut":old,"searchShortcut":"Control+Shift+J"}});
            fs::write(&path, config.to_string()).unwrap();
            let mut store = Store::load(path.clone());
            assert_eq!(store.config.schema_version, model::SCHEMA);
            assert_eq!(store.config.settings.main_shortcut, expected);
            assert_eq!(store.config.settings.language, "zh");
            assert!(store.warnings.is_empty());
            store.save(store.config.clone()).unwrap();
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(saved["settings"]["mainShortcut"], expected);
            assert!(saved["settings"].get("searchShortcut").is_none());
        }
    }
    #[test]
    fn migrates_legacy_workspaces_and_persists_status_through_import() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let id = uuid::Uuid::new_v4().to_string();
        for version in 0..=2 {
            let legacy = serde_json::json!({
                "schemaVersion": version,
                "workspaces": [{
                    "id": id, "name": "Existing project",
                    "target": "vscode-remote://ssh-remote+host/project",
                    "notes": "Keep notes", "favorite": true
                }],
                "settings": {"mainShortcut": "Control+Alt+P"}
            });
            fs::write(&path, legacy.to_string()).unwrap();
            let mut store = Store::load(path.clone());
            assert!(store.warnings.is_empty());
            assert_eq!(store.config.schema_version, model::SCHEMA);
            assert_eq!(
                store.config.workspaces[0].status,
                model::WorkspaceStatus::Development
            );
            assert_eq!(store.config.workspaces[0].notes, "Keep notes");
            assert!(store.config.workspaces[0].favorite);
            assert_eq!(store.config.settings.main_shortcut, "Control+Alt+P");

            for status in [
                model::WorkspaceStatus::Maintenance,
                model::WorkspaceStatus::Archived,
            ] {
                let mut config = store.config.clone();
                config.workspaces[0].status = status;
                store.save(config).unwrap();
                store = Store::load(path.clone());
                assert_eq!(store.config.workspaces[0].status, status);
                assert_eq!(store.config.workspaces[0].id, id);
            }
            let backup = dir.path().join("export.json");
            atomic_write(&backup, &store.config, false).unwrap();
            let mut imported = Store::load(dir.path().join(format!("import-{version}.json")));
            imported.import(&backup).unwrap();
            assert_eq!(
                imported.config.workspaces[0].status,
                model::WorkspaceStatus::Archived
            );
        }
    }
    #[test]
    fn v2_status_migration_does_not_change_shortcut_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(
            &path,
            r#"{"schemaVersion":2,"settings":{"mainShortcut":"CommandOrControl+Shift+H"}}"#,
        )
        .unwrap();
        assert_eq!(
            Store::load(path).config.settings.main_shortcut,
            "CommandOrControl+Shift+H"
        );
    }
    #[test]
    fn rejects_unknown_status_without_replacing_import_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut store = Store::load(path.clone());
        let before = fs::read(&path).unwrap();
        let import_path = dir.path().join("invalid.json");
        let invalid = serde_json::json!({
            "schemaVersion": model::SCHEMA,
            "workspaces": [{"id": uuid::Uuid::new_v4().to_string(), "name": "Invalid", "target": "vscode-remote://ssh-remote+host/project", "status": "unknown"}]
        });
        fs::write(&import_path, invalid.to_string()).unwrap();
        assert_eq!(
            store.import(&import_path).unwrap_err().code,
            "config_corrupt"
        );
        assert_eq!(fs::read(path).unwrap(), before);
    }
}
