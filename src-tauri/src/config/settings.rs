use crate::errors::{AppError, AppErrorCode};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

const SETTINGS_FILENAME: &str = "settings.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub welcome_acknowledged: bool,
    pub setup_completed: bool,
}

enum ConfigBackend {
    File { lock: Mutex<()>, path: PathBuf },
    Unavailable,
    Ephemeral { lock: Mutex<AppSettings> },
}

pub struct AppConfigService {
    backend: ConfigBackend,
}

impl AppConfigService {
    pub fn from_app(app: &AppHandle) -> Self {
        match app.path().app_config_dir() {
            Ok(dir) => Self::with_config_dir(dir),
            Err(_) => Self {
                backend: ConfigBackend::Unavailable,
            },
        }
    }

    pub fn with_config_dir(dir: PathBuf) -> Self {
        Self {
            backend: ConfigBackend::File {
                lock: Mutex::new(()),
                path: dir.join(SETTINGS_FILENAME),
            },
        }
    }

    pub fn ephemeral() -> Self {
        Self {
            backend: ConfigBackend::Ephemeral {
                lock: Mutex::new(AppSettings::default()),
            },
        }
    }

    pub fn get(&self) -> Result<AppSettings, AppError> {
        match &self.backend {
            ConfigBackend::File { lock, path } => {
                let _guard = lock.lock().map_err(|_| read_error())?;
                read_from_path(path)
            }
            ConfigBackend::Unavailable => Err(read_error()),
            ConfigBackend::Ephemeral { lock } => {
                let current = lock.lock().map_err(|_| read_error())?;
                Ok(*current)
            }
        }
    }

    pub fn acknowledge_welcome(&self) -> Result<AppSettings, AppError> {
        match &self.backend {
            ConfigBackend::File { lock, path } => {
                let _guard = lock.lock().map_err(|_| write_error())?;

                let mut settings = read_from_path(path)?;
                settings.welcome_acknowledged = true;

                write_to_path(path, &settings)?;

                Ok(settings)
            }
            ConfigBackend::Unavailable => Err(write_error()),
            ConfigBackend::Ephemeral { lock } => {
                let mut current = lock.lock().map_err(|_| write_error())?;
                current.welcome_acknowledged = true;

                Ok(*current)
            }
        }
    }

    pub fn complete_setup(&self) -> Result<AppSettings, AppError> {
        match &self.backend {
            ConfigBackend::File { lock, path } => {
                let _guard = lock.lock().map_err(|_| write_error())?;

                let mut settings = read_from_path(path)?;
                settings.setup_completed = true;

                write_to_path(path, &settings)?;

                Ok(settings)
            }
            ConfigBackend::Unavailable => Err(write_error()),
            ConfigBackend::Ephemeral { lock } => {
                let mut current = lock.lock().map_err(|_| write_error())?;
                current.setup_completed = true;

                Ok(*current)
            }
        }
    }
}

fn read_from_path(path: &Path) -> Result<AppSettings, AppError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<AppSettings>(&bytes).map_err(|_| read_error()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(AppSettings::default()),
        Err(_) => Err(read_error()),
    }
}

fn write_to_path(path: &Path, settings: &AppSettings) -> Result<(), AppError> {
    let parent = path.parent().ok_or_else(write_error)?;

    if parent.exists() && !parent.is_dir() {
            return Err(write_error());
    }

    fs::create_dir_all(parent).map_err(|_| write_error())?;

    let serialized = serde_json::to_vec_pretty(settings).map_err(|_| write_error())?;
    let tmp_path = path.with_extension("json.tmp");

    let write_result = (|| -> io::Result<()> {
        let mut file: File = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&tmp_path)?;

        file.write_all(&serialized)?;
        file.write_all(b"\n")?;
        file.sync_all()?;

        drop(file);

        fs::rename(&tmp_path, path)?;

        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(write_error());
    }

    Ok(())
}

fn read_error() -> AppError {
    AppError::new(
        AppErrorCode::Internal,
        "Glance could not read its local settings.",
    )
}

fn write_error() -> AppError {
    AppError::new(
        AppErrorCode::Internal,
        "Glance could not save its local settings.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    fn unique_dir(label: &str) -> PathBuf {
        let id = NEXT_DIR.fetch_add(1, Ordering::SeqCst);

        std::env::temp_dir().join(format!(
            "glance-settings-{label}-{}-{id}",
            std::process::id()
        ))
    }

    #[test]
    fn fresh_install_defaults_both_flags_to_false_without_creating_files() {
        let dir = unique_dir("fresh");
        let service = AppConfigService::with_config_dir(dir.clone());

        let settings = service.get().unwrap();

        assert!(!settings.welcome_acknowledged);
        assert!(!settings.setup_completed);
        assert!(!dir.join(SETTINGS_FILENAME).exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn acknowledging_welcome_persists_across_new_service_instances_and_keeps_setup_incomplete() {
        let dir = unique_dir("persist");
        let first_instance = AppConfigService::with_config_dir(dir.clone());

        let acknowledged = first_instance.acknowledge_welcome().unwrap();

        assert!(acknowledged.welcome_acknowledged);
        assert!(!acknowledged.setup_completed);

        let raw = fs::read_to_string(dir.join(SETTINGS_FILENAME)).unwrap();

        assert!(raw.contains("\"welcomeAcknowledged\": true"));
        assert!(raw.contains("\"setupCompleted\": false"));

        let restarted_instance = AppConfigService::with_config_dir(dir.clone());
        let loaded = restarted_instance.get().unwrap();

        assert_eq!(loaded, acknowledged);
        assert!(loaded.welcome_acknowledged);
        assert!(!loaded.setup_completed);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn acknowledging_welcome_preserves_existing_setup_completed_flag() {
        let dir = unique_dir("setup-flag");

        fs::create_dir_all(&dir).unwrap();

        fs::write(
            dir.join(SETTINGS_FILENAME),
            "{\"welcomeAcknowledged\":false,\"setupCompleted\":true}",
        )
        .unwrap();

        let service = AppConfigService::with_config_dir(dir.clone());
        let settings = service.acknowledge_welcome().unwrap();

        assert!(settings.welcome_acknowledged);
        assert!(settings.setup_completed);

        let reloaded = AppConfigService::with_config_dir(dir.clone())
            .get()
            .unwrap();

        assert!(reloaded.setup_completed);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn completing_setup_persists_and_preserves_welcome_acknowledgement() {
        let dir = unique_dir("complete-setup");

        let service = AppConfigService::with_config_dir(dir.clone());

        service.acknowledge_welcome().unwrap();

        let completed = service.complete_setup().unwrap();

        assert!(completed.welcome_acknowledged);
        assert!(completed.setup_completed);

        let restarted = AppConfigService::with_config_dir(dir.clone());
        let loaded = restarted.get().unwrap();

        assert!(loaded.welcome_acknowledged);
        assert!(loaded.setup_completed);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn completing_setup_preserves_existing_welcome_acknowledgement_state() {
        let dir = unique_dir("complete-preserve");

        fs::create_dir_all(&dir).unwrap();

        fs::write(
            dir.join(SETTINGS_FILENAME),
            "{\"welcomeAcknowledged\":false,\"setupCompleted\":false}",
        )
        .unwrap();

        let service = AppConfigService::with_config_dir(dir.clone());
        let completed = service.complete_setup().unwrap();

        assert!(!completed.welcome_acknowledged);
        assert!(completed.setup_completed);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_new_fields_default_to_false_for_forward_compatibility() {
        let dir = unique_dir("partial");

        fs::create_dir_all(&dir).unwrap();

        fs::write(
            dir.join(SETTINGS_FILENAME),
            "{\"theme\":\"light\",\"unknownFutureFlag\":true}",
        )
        .unwrap();

        let service = AppConfigService::with_config_dir(dir.clone());

        assert_eq!(service.get().unwrap(), AppSettings::default());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_settings_file_fails_safely_without_resetting_or_overwriting() {
        let dir = unique_dir("corrupt");

        fs::create_dir_all(&dir).unwrap();

        let path = dir.join(SETTINGS_FILENAME);

        fs::write(&path, "{ not valid json").unwrap();

        let service = AppConfigService::with_config_dir(dir.clone());

        let read_err = service.get().unwrap_err();

        assert_eq!(read_err.code, AppErrorCode::Internal);
        assert!(!read_err.message.contains('/'));
        assert!(!read_err.message.contains('\\'));

        let ack_err = service.acknowledge_welcome().unwrap_err();

        assert_eq!(ack_err.code, AppErrorCode::Internal);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not valid json");
        assert!(!dir.join("settings.json.tmp").exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unwritable_location_returns_safe_error_without_temp_leftovers() {
        let dir = unique_dir("readonly-file");

        fs::create_dir_all(&dir).unwrap();

        let blocker = dir.join("not-a-directory");

        fs::write(&blocker, b"file").unwrap();

        let service = AppConfigService::with_config_dir(blocker);

        let error = service.acknowledge_welcome().unwrap_err();

        assert_eq!(error.code, AppErrorCode::Internal);
        assert!(!error.message.contains('/'));
        assert_eq!(service.get().unwrap_err().code, AppErrorCode::Internal);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn concurrent_acknowledgements_are_race_free_and_idempotent() {
        let dir = unique_dir("concurrent");

        let service = Arc::new(AppConfigService::with_config_dir(dir.clone()));

        let handles: Vec<_> = (0..16)
            .map(|_| {
                let svc = Arc::clone(&service);

                thread::spawn(move || svc.acknowledge_welcome().unwrap())
            })
            .collect();

        for handle in handles {
            let settings = handle.join().unwrap();

            assert!(settings.welcome_acknowledged);
            assert!(!settings.setup_completed);
        }

        let reloaded = AppConfigService::with_config_dir(dir.clone())
            .get()
            .unwrap();

        assert!(reloaded.welcome_acknowledged);
        assert!(!reloaded.setup_completed);
        assert!(!dir.join("settings.json.tmp").exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn repeated_acknowledgement_is_idempotent() {
        let dir = unique_dir("idempotent");

        let service = AppConfigService::with_config_dir(dir.clone());

        let first = service.acknowledge_welcome().unwrap();
        let second = service.acknowledge_welcome().unwrap();

        assert_eq!(first, second);
        assert!(second.welcome_acknowledged);
        assert!(!second.setup_completed);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn ephemeral_service_never_writes_to_disk() {
        let service = AppConfigService::ephemeral();

        assert!(!service.get().unwrap().welcome_acknowledged);

        assert!(service.acknowledge_welcome().unwrap().welcome_acknowledged);

        assert!(service.get().unwrap().welcome_acknowledged);
        assert!(!service.get().unwrap().setup_completed);
    }

    #[test]
    fn ephemeral_service_can_complete_setup() {
        let service = AppConfigService::ephemeral();

        let completed = service.complete_setup().unwrap();

        assert!(completed.setup_completed);
        assert!(!completed.welcome_acknowledged);

        let loaded = service.get().unwrap();

        assert!(loaded.setup_completed);
        assert!(!loaded.welcome_acknowledged);
    }
}
