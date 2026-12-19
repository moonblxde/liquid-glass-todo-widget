use auto_launch::{AutoLaunch, WindowsEnableMode};
use std::fs;
use std::path::{Path, PathBuf};

use crate::constants::*;
use crate::models::*;

pub(crate) fn storage_dir() -> PathBuf {
    let app_data = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    let dir = PathBuf::from(app_data).join(STORAGE_DIR_NAME);
    let _ = fs::create_dir_all(&dir);
    dir
}

pub(crate) fn bounds_file_path() -> PathBuf {
    storage_dir().join("bounds-compact.json")
}

pub(crate) fn settings_file_path() -> PathBuf {
    storage_dir().join("settings.json")
}

pub(crate) fn folders_file_path() -> PathBuf {
    storage_dir().join("folders.json")
}

pub(crate) fn load_folders() -> Vec<FolderItem> {
    if let Some(content) = read_json_clean(&folders_file_path()) {
        if let Ok(folders) = serde_json::from_str::<Vec<FolderItem>>(&content) {
            return folders;
        }
    }
    Vec::new()
}

pub(crate) fn save_folders(folders: &[FolderItem]) {
    if let Ok(json) = serde_json::to_string_pretty(folders) {
        let dir = storage_dir();
        let main_path = folders_file_path();
        let tmp_path = dir.join("folders.json.tmp");
        if fs::write(&tmp_path, &json).is_ok() {
            let _ = fs::rename(&tmp_path, &main_path);
        } else {
            let _ = fs::write(&main_path, json);
        }
    }
}

pub(crate) fn read_json_clean(path: &PathBuf) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    Some(raw.trim_start_matches('\u{feff}').to_string())
}

pub(crate) fn load_tasks() -> Vec<TaskItem> {
    load_tasks_in_dir(&storage_dir())
}

pub(crate) fn load_tasks_in_dir(dir: &Path) -> Vec<TaskItem> {
    let path = dir.join("tasks.json");
    if let Some(content) = read_json_clean(&path) {
        if let Ok(items) = serde_json::from_str::<Vec<TaskItem>>(&content) {
            return items;
        }
    }
    // Fallback to backup if main file was corrupted or missing
    let bak = dir.join("tasks.json.bak");
    if let Some(content) = read_json_clean(&bak) {
        if let Ok(items) = serde_json::from_str::<Vec<TaskItem>>(&content) {
            if !items.is_empty() {
                let _ = fs::copy(&bak, &path);
                return items;
            }
        }
    }
    Vec::new()
}

pub(crate) fn save_tasks(tasks: &[TaskItem]) {
    save_tasks_in_dir(&storage_dir(), tasks);
}

pub(crate) fn save_tasks_in_dir(dir: &Path, tasks: &[TaskItem]) {
    if let Ok(json) = serde_json::to_string_pretty(tasks) {
        let main_path = dir.join("tasks.json");
        let tmp_path = dir.join("tasks.json.tmp");
        let bak_path = dir.join("tasks.json.bak");

        if fs::write(&tmp_path, &json).is_ok() {
            if main_path.exists() {
                let _ = fs::copy(&main_path, &bak_path);
            }
            let _ = fs::rename(&tmp_path, &main_path);
        }
    }
}

pub(crate) fn load_settings() -> AppSettings {
    if let Some(content) = read_json_clean(&settings_file_path()) {
        if let Ok(settings) = serde_json::from_str::<AppSettings>(&content) {
            return settings;
        }
    }
    AppSettings::default()
}

pub(crate) fn save_settings(settings: &AppSettings) {
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let dir = storage_dir();
        let main_path = settings_file_path();
        let tmp_path = dir.join("settings.json.tmp");
        if fs::write(&tmp_path, &json).is_ok() {
            let _ = fs::rename(&tmp_path, &main_path);
        } else {
            let _ = fs::write(&main_path, json);
        }
    }
}


pub(crate) fn load_bounds() -> Option<WindowBounds> {
    let content = read_json_clean(&bounds_file_path())?;
    let mut bounds = serde_json::from_str::<WindowBounds>(&content).ok()?;
    bounds.width = bounds.width.max(MIN_WIDTH);
    bounds.height = bounds.height.max(MIN_HEIGHT);
    Some(bounds)
}

pub(crate) fn save_bounds(bounds: &WindowBounds) {
    if let Ok(json) = serde_json::to_string_pretty(bounds) {
        let _ = fs::write(bounds_file_path(), json);
    }
}


pub(crate) fn autostart_client() -> Option<AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    let exe_str = exe.to_str()?;
    Some(AutoLaunch::new(
        APP_NAME,
        exe_str,
        WindowsEnableMode::CurrentUser,
        &[] as &[&str],
    ))
}

pub(crate) fn is_autostart_enabled() -> bool {
    autostart_client()
        .and_then(|a| a.is_enabled().ok())
        .unwrap_or(false)
}

pub(crate) fn toggle_autostart_registry(enable: bool) -> bool {
    if let Some(client) = autostart_client() {
        let res = if enable {
            client.enable()
        } else {
            client.disable()
        };
        if res.is_ok() {
            return enable;
        }
    }
    is_autostart_enabled()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "liquid_todo_storage_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn empty_tasks_list_does_not_resurrect_from_backup() {
        let dir = test_temp_dir("empty_no_resurrect");
        let sample = vec![TaskItem {
            id: "t1".to_string(),
            text: "Test task".to_string(),
            completed: false,
            folder_id: None,
        }];

        save_tasks_in_dir(&dir, &sample);
        assert_eq!(load_tasks_in_dir(&dir).len(), 1);

        save_tasks_in_dir(&dir, &[]);
        let loaded = load_tasks_in_dir(&dir);
        assert!(loaded.is_empty(), "valid empty [] must not fall back to .bak");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_tasks_json_falls_back_to_backup() {
        let dir = test_temp_dir("corrupt_fallback");
        let sample = vec![TaskItem {
            id: "t1".to_string(),
            text: "Surviving task".to_string(),
            completed: false,
            folder_id: None,
        }];

        save_tasks_in_dir(&dir, &sample);
        save_tasks_in_dir(&dir, &sample);
        fs::write(dir.join("tasks.json"), "{not valid json").expect("write corrupt json");

        let loaded = load_tasks_in_dir(&dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "t1");

        let _ = fs::remove_dir_all(&dir);
    }
}

