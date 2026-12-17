//! Data folder rules.
//!
//! The app is 100% portable. All data lives in a `data` folder inside the
//! app directory (the folder that holds the executable). There is no OS
//! app-data folder and no registry use.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DATA_FOLDER_NAME: &str = "data";

/// The one and only data folder: `<app_dir>/data`.
pub fn data_dir(exe_dir: &Path) -> PathBuf {
    exe_dir.join(DATA_FOLDER_NAME)
}

/// All file paths the app uses under one data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub app_dir: PathBuf,
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub log_file: PathBuf,
    pub exports_dir: PathBuf,
    pub db_file: PathBuf,
    pub secrets_file: PathBuf,
    pub templates_file: PathBuf,
}

impl AppPaths {
    /// Build paths for an app folder. Data always goes in `<app_dir>/data`.
    pub fn new(app_dir: PathBuf) -> Self {
        let data_dir = data_dir(&app_dir);
        let config_file = data_dir.join("config.json");
        let log_file = data_dir.join("logs").join("app.log");
        let exports_dir = data_dir.join("exports");
        let db_file = data_dir.join("greenroom.db");
        let secrets_file = data_dir.join("secrets.enc");
        let templates_file = data_dir.join("templates.json");
        Self {
            app_dir,
            data_dir,
            config_file,
            log_file,
            exports_dir,
            db_file,
            secrets_file,
            templates_file,
        }
    }

    /// Create the data folders.
    pub fn ensure(&self) -> io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        if let Some(parent) = self.log_file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir_all(&self.exports_dir)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("interview-shield-paths-{tag}-{nanos}"))
    }

    #[test]
    fn data_always_goes_in_app_folder() {
        let app = unique_dir("app");
        assert_eq!(data_dir(&app), app.join("data"));
    }

    #[test]
    fn app_paths_all_inside_app_folder() {
        let app = unique_dir("paths");
        let paths = AppPaths::new(app.clone());
        assert_eq!(paths.app_dir, app);
        assert_eq!(paths.data_dir, app.join("data"));
        assert_eq!(paths.config_file, app.join("data").join("config.json"));
        assert_eq!(
            paths.log_file,
            app.join("data").join("logs").join("app.log")
        );
        assert_eq!(paths.exports_dir, app.join("data").join("exports"));
        assert_eq!(paths.db_file, app.join("data").join("greenroom.db"));
        assert_eq!(paths.secrets_file, app.join("data").join("secrets.enc"));
        assert_eq!(
            paths.templates_file,
            app.join("data").join("templates.json")
        );
        for p in [
            &paths.data_dir,
            &paths.config_file,
            &paths.log_file,
            &paths.exports_dir,
            &paths.db_file,
            &paths.secrets_file,
            &paths.templates_file,
        ] {
            assert!(
                p.starts_with(&app),
                "{} must stay in the app folder",
                p.display()
            );
        }
    }

    #[test]
    fn ensure_creates_folders() {
        let app = unique_dir("ensure");
        let paths = AppPaths::new(app);
        paths.ensure().unwrap();
        assert!(paths.data_dir.is_dir());
        assert!(paths.log_file.parent().unwrap().is_dir());
        assert!(paths.exports_dir.is_dir());
    }
}
