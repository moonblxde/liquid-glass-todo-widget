use std::fs;
use std::path::{Path, PathBuf};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_OPTION_NON_VOLATILE,
    REG_SZ, REG_VALUE_TYPE,
};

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


const RUN_REG_PATH: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const STARTUP_APPROVED_REG_PATH: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const STARTUP_APPROVED_ENABLED: [u8; 12] = [
    0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

fn encode_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn format_autostart_command(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    format!("\"{cleaned}\"")
}

pub(crate) fn is_startup_approved_enabled(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    if (bytes[0] & 1) == 0 {
        return true;
    }
    bytes.len() >= 12 && bytes[bytes.len() - 8..].iter().all(|&b| b == 0)
}

fn read_reg_string(subkey: PCWSTR, value_name: &str) -> Option<String> {
    let wide_name = encode_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey,
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let mut data_type = REG_VALUE_TYPE::default();
        let mut size_bytes: u32 = 0;
        let query_res = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut data_type),
            None,
            Some(&mut size_bytes),
        );
        if query_res != ERROR_SUCCESS || size_bytes == 0 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size_bytes as usize];
        let query_res2 = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            Some(&mut data_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size_bytes),
        );
        let _ = RegCloseKey(hkey);
        if query_res2 != ERROR_SUCCESS || data_type != REG_SZ {
            return None;
        }
        let u16_len = (size_bytes as usize) / 2;
        let mut wide = Vec::with_capacity(u16_len);
        for chunk in buf[..u16_len * 2].chunks_exact(2) {
            let v = u16::from_le_bytes([chunk[0], chunk[1]]);
            if v == 0 {
                break;
            }
            wide.push(v);
        }
        Some(String::from_utf16_lossy(&wide))
    }
}

fn read_reg_bytes(subkey: PCWSTR, value_name: &str) -> Option<Vec<u8>> {
    let wide_name = encode_wide_null(value_name);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey,
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let mut size_bytes: u32 = 0;
        let res = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            None,
            None,
            Some(&mut size_bytes),
        );
        if res != ERROR_SUCCESS || size_bytes == 0 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size_bytes as usize];
        let res2 = RegQueryValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size_bytes),
        );
        let _ = RegCloseKey(hkey);
        if res2 != ERROR_SUCCESS {
            return None;
        }
        buf.truncate(size_bytes as usize);
        Some(buf)
    }
}

fn write_autostart_command(cmd: &str) -> bool {
    let wide_name = encode_wide_null(APP_NAME);
    let wide_cmd = encode_wide_null(cmd);
    let byte_slice = unsafe {
        std::slice::from_raw_parts(wide_cmd.as_ptr() as *const u8, wide_cmd.len() * 2)
    };
    unsafe {
        let mut hkey = HKEY::default();
        let res = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN_REG_PATH,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        );
        if res != ERROR_SUCCESS {
            return false;
        }
        let set_res = RegSetValueExW(
            hkey,
            PCWSTR(wide_name.as_ptr()),
            Some(0),
            REG_SZ,
            Some(byte_slice),
        );
        let _ = RegCloseKey(hkey);
        if set_res != ERROR_SUCCESS {
            return false;
        }

        let mut approved_key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            STARTUP_APPROVED_REG_PATH,
            Some(0),
            KEY_SET_VALUE,
            &mut approved_key,
        ) == ERROR_SUCCESS
        {
            let _ = RegSetValueExW(
                approved_key,
                PCWSTR(wide_name.as_ptr()),
                Some(0),
                REG_BINARY,
                Some(&STARTUP_APPROVED_ENABLED),
            );
            let _ = RegCloseKey(approved_key);
        }
        true
    }
}

pub(crate) fn is_autostart_enabled() -> bool {
    let Some(val) = read_reg_string(RUN_REG_PATH, APP_NAME) else {
        return false;
    };
    if val.trim().is_empty() {
        return false;
    }
    match read_reg_bytes(STARTUP_APPROVED_REG_PATH, APP_NAME) {
        Some(bytes) => is_startup_approved_enabled(&bytes),
        None => true,
    }
}

pub(crate) fn sync_autostart_path_if_enabled() {
    if !is_autostart_enabled() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let expected = format_autostart_command(&exe);
    let current = read_reg_string(RUN_REG_PATH, APP_NAME);
    if current.as_deref() != Some(expected.as_str()) {
        let _ = write_autostart_command(&expected);
    }
}

pub(crate) fn toggle_autostart_registry(enable: bool) -> bool {
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            let cmd = format_autostart_command(&exe);
            if write_autostart_command(&cmd) {
                return true;
            }
        }
    } else {
        let wide_name = encode_wide_null(APP_NAME);
        unsafe {
            let mut hkey = HKEY::default();
            let open_res = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                RUN_REG_PATH,
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            );
            if open_res == ERROR_SUCCESS {
                let del_res = RegDeleteValueW(hkey, PCWSTR(wide_name.as_ptr()));
                let _ = RegCloseKey(hkey);
                if del_res == ERROR_SUCCESS || del_res == ERROR_FILE_NOT_FOUND {
                    return false;
                }
            } else if open_res == ERROR_FILE_NOT_FOUND {
                return false;
            }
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

    #[test]
    fn autostart_command_quotes_paths_with_spaces_and_strips_verbatim_prefix() {
        let p = Path::new(r"\\?\C:\Users\John Doe\Apps\liquid-todo-widget.exe");
        assert_eq!(
            format_autostart_command(p),
            r#""C:\Users\John Doe\Apps\liquid-todo-widget.exe""#
        );
        let p2 = Path::new(r"D:\тест\liquid-todo-widget.exe");
        assert_eq!(
            format_autostart_command(p2),
            r#""D:\тест\liquid-todo-widget.exe""#
        );
    }

    #[test]
    fn startup_approved_bytes_detection() {
        assert!(is_startup_approved_enabled(&[]));
        assert!(is_startup_approved_enabled(&[
            0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(is_startup_approved_enabled(&[
            0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]));
        assert!(!is_startup_approved_enabled(&[
            0x03, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1
        ]));
        assert!(!is_startup_approved_enabled(&[
            0x07, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1
        ]));
    }
}

