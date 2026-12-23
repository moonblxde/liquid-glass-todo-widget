use serde::{Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::constants::*;


#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TaskItem {
    pub(crate) id: String,
    pub(crate) text: String,
    pub(crate) completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) folder_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct FolderItem {
    pub(crate) id: String,
    pub(crate) name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WindowBounds {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: DEFAULT_X,
            y: DEFAULT_Y,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        }
    }
}

pub(crate) fn default_darkness() -> u8 { 80 }
pub(crate) fn default_blur() -> u8 { 100 }

pub(crate) const HOTKEY_MOD_ALT: u32 = 0x0001;
pub(crate) const HOTKEY_MOD_CONTROL: u32 = 0x0002;
pub(crate) const HOTKEY_MOD_SHIFT: u32 = 0x0004;
pub(crate) const HOTKEY_MOD_WIN: u32 = 0x0008;
pub(crate) const VK_OEM_3_CODE: u32 = 0xC0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum HotkeyAction {
    QuickAdd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HotkeyBinding {
    pub(crate) modifiers: u32,
    pub(crate) vk: u32,
}

impl HotkeyBinding {
    pub(crate) fn default_quick_add() -> Self {
        Self {
            modifiers: HOTKEY_MOD_ALT,
            vk: VK_OEM_3_CODE,
        }
    }

    pub(crate) fn display_label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.modifiers & HOTKEY_MOD_CONTROL != 0 {
            parts.push(String::from("Ctrl"));
        }
        if self.modifiers & HOTKEY_MOD_ALT != 0 {
            parts.push(String::from("Alt"));
        }
        if self.modifiers & HOTKEY_MOD_SHIFT != 0 {
            parts.push(String::from("Shift"));
        }
        if self.modifiers & HOTKEY_MOD_WIN != 0 {
            parts.push(String::from("Win"));
        }
        parts.push(vk_to_display_name(self.vk));
        parts.join(" + ")
    }

    pub(crate) fn from_iced_key(
        key: &iced::keyboard::Key,
        physical_key: &iced::keyboard::key::Physical,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<Self> {
        use iced::keyboard::key::Named;
        use iced::keyboard::Key;

        if matches!(
            key.as_ref(),
            Key::Named(
                Named::Alt
                    | Named::AltGraph
                    | Named::Control
                    | Named::Shift
                    | Named::Super
            )
        ) {
            return None;
        }

        let vk = physical_key_to_vk(physical_key).or_else(|| named_or_char_key_to_vk(key))?;
        let mut mods = 0u32;
        if modifiers.control() {
            mods |= HOTKEY_MOD_CONTROL;
        }
        if modifiers.alt() {
            mods |= HOTKEY_MOD_ALT;
        }
        if modifiers.shift() {
            mods |= HOTKEY_MOD_SHIFT;
        }
        if modifiers.logo() {
            mods |= HOTKEY_MOD_WIN;
        }
        Some(Self { modifiers: mods, vk })
    }
}

fn physical_key_to_vk(physical: &iced::keyboard::key::Physical) -> Option<u32> {
    use iced::keyboard::key::{Code, Physical};
    let Physical::Code(code) = physical else {
        return None;
    };
    let vk = match code {
        Code::KeyA => 0x41,
        Code::KeyB => 0x42,
        Code::KeyC => 0x43,
        Code::KeyD => 0x44,
        Code::KeyE => 0x45,
        Code::KeyF => 0x46,
        Code::KeyG => 0x47,
        Code::KeyH => 0x48,
        Code::KeyI => 0x49,
        Code::KeyJ => 0x4A,
        Code::KeyK => 0x4B,
        Code::KeyL => 0x4C,
        Code::KeyM => 0x4D,
        Code::KeyN => 0x4E,
        Code::KeyO => 0x4F,
        Code::KeyP => 0x50,
        Code::KeyQ => 0x51,
        Code::KeyR => 0x52,
        Code::KeyS => 0x53,
        Code::KeyT => 0x54,
        Code::KeyU => 0x55,
        Code::KeyV => 0x56,
        Code::KeyW => 0x57,
        Code::KeyX => 0x58,
        Code::KeyY => 0x59,
        Code::KeyZ => 0x5A,
        Code::Digit0 => 0x30,
        Code::Digit1 => 0x31,
        Code::Digit2 => 0x32,
        Code::Digit3 => 0x33,
        Code::Digit4 => 0x34,
        Code::Digit5 => 0x35,
        Code::Digit6 => 0x36,
        Code::Digit7 => 0x37,
        Code::Digit8 => 0x38,
        Code::Digit9 => 0x39,
        Code::F1 => 0x70,
        Code::F2 => 0x71,
        Code::F3 => 0x72,
        Code::F4 => 0x73,
        Code::F5 => 0x74,
        Code::F6 => 0x75,
        Code::F7 => 0x76,
        Code::F8 => 0x77,
        Code::F9 => 0x78,
        Code::F10 => 0x79,
        Code::F11 => 0x7A,
        Code::F12 => 0x7B,
        Code::F13 => 0x7C,
        Code::F14 => 0x7D,
        Code::F15 => 0x7E,
        Code::F16 => 0x7F,
        Code::F17 => 0x80,
        Code::F18 => 0x81,
        Code::F19 => 0x82,
        Code::F20 => 0x83,
        Code::F21 => 0x84,
        Code::F22 => 0x85,
        Code::F23 => 0x86,
        Code::F24 => 0x87,
        Code::Backquote => VK_OEM_3_CODE,
        Code::Minus => 0xBD,
        Code::Equal => 0xBB,
        Code::BracketLeft => 0xDB,
        Code::BracketRight => 0xDD,
        Code::Backslash => 0xDC,
        Code::Semicolon => 0xBA,
        Code::Quote => 0xDE,
        Code::Comma => 0xBC,
        Code::Period => 0xBE,
        Code::Slash => 0xBF,
        Code::Space => 0x20,
        Code::Tab => 0x09,
        Code::Enter => 0x0D,
        Code::Backspace => 0x08,
        Code::Delete => 0x2E,
        Code::Insert => 0x2D,
        Code::Home => 0x24,
        Code::End => 0x23,
        Code::PageUp => 0x21,
        Code::PageDown => 0x22,
        Code::ArrowLeft => 0x25,
        Code::ArrowUp => 0x26,
        Code::ArrowRight => 0x27,
        Code::ArrowDown => 0x28,
        Code::Pause => 0x13,
        Code::ScrollLock => 0x91,
        Code::Numpad0 => 0x60,
        Code::Numpad1 => 0x61,
        Code::Numpad2 => 0x62,
        Code::Numpad3 => 0x63,
        Code::Numpad4 => 0x64,
        Code::Numpad5 => 0x65,
        Code::Numpad6 => 0x66,
        Code::Numpad7 => 0x67,
        Code::Numpad8 => 0x68,
        Code::Numpad9 => 0x69,
        Code::NumpadMultiply => 0x6A,
        Code::NumpadAdd => 0x6B,
        Code::NumpadSubtract => 0x6D,
        Code::NumpadDecimal => 0x6E,
        Code::NumpadDivide => 0x6F,
        _ => return None,
    };
    Some(vk)
}

fn named_or_char_key_to_vk(key: &iced::keyboard::Key) -> Option<u32> {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;
    match key.as_ref() {
        Key::Named(Named::Space) => Some(0x20),
        Key::Named(Named::Tab) => Some(0x09),
        Key::Named(Named::Enter) => Some(0x0D),
        Key::Named(Named::Backspace) => Some(0x08),
        Key::Named(Named::Delete) => Some(0x2E),
        Key::Named(Named::Insert) => Some(0x2D),
        Key::Named(Named::Home) => Some(0x24),
        Key::Named(Named::End) => Some(0x23),
        Key::Named(Named::PageUp) => Some(0x21),
        Key::Named(Named::PageDown) => Some(0x22),
        Key::Named(Named::ArrowLeft) => Some(0x25),
        Key::Named(Named::ArrowUp) => Some(0x26),
        Key::Named(Named::ArrowRight) => Some(0x27),
        Key::Named(Named::ArrowDown) => Some(0x28),
        Key::Named(Named::F1) => Some(0x70),
        Key::Named(Named::F2) => Some(0x71),
        Key::Named(Named::F3) => Some(0x72),
        Key::Named(Named::F4) => Some(0x73),
        Key::Named(Named::F5) => Some(0x74),
        Key::Named(Named::F6) => Some(0x75),
        Key::Named(Named::F7) => Some(0x76),
        Key::Named(Named::F8) => Some(0x77),
        Key::Named(Named::F9) => Some(0x78),
        Key::Named(Named::F10) => Some(0x79),
        Key::Named(Named::F11) => Some(0x7A),
        Key::Named(Named::F12) => Some(0x7B),
        Key::Character(s) => match s {
            "`" | "~" | "ё" | "Ё" => Some(VK_OEM_3_CODE),
            c if c.len() == 1 => {
                let ch = c.chars().next()?.to_ascii_uppercase();
                if ch.is_ascii_alphanumeric() {
                    Some(ch as u32)
                } else {
                    None
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn vk_to_display_name(vk: u32) -> String {
    match vk {
        0x41..=0x5A | 0x30..=0x39 => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => String::from("Num*"),
        0x6B => String::from("Num+"),
        0x6D => String::from("Num-"),
        0x6E => String::from("Num."),
        0x6F => String::from("Num/"),
        VK_OEM_3_CODE => String::from("`"),
        0xBD => String::from("-"),
        0xBB => String::from("="),
        0xDB => String::from("["),
        0xDD => String::from("]"),
        0xDC => String::from("\\"),
        0xBA => String::from(";"),
        0xDE => String::from("'"),
        0xBC => String::from(","),
        0xBE => String::from("."),
        0xBF => String::from("/"),
        0x20 => String::from("Space"),
        0x09 => String::from("Tab"),
        0x0D => String::from("Enter"),
        0x08 => String::from("Backspace"),
        0x2E => String::from("Delete"),
        0x2D => String::from("Insert"),
        0x24 => String::from("Home"),
        0x23 => String::from("End"),
        0x21 => String::from("PgUp"),
        0x22 => String::from("PgDn"),
        0x25 => String::from("Left"),
        0x26 => String::from("Up"),
        0x27 => String::from("Right"),
        0x28 => String::from("Down"),
        0x13 => String::from("Pause"),
        0x91 => String::from("ScrollLock"),
        _ => format!("Key({vk:#X})"),
    }
}

pub(crate) fn default_quick_add_hotkey() -> Option<HotkeyBinding> {
    Some(HotkeyBinding::default_quick_add())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSubpage {
    Main,
    Hotkeys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InlinePickerAnchor {
    Main,
    QuickAdd,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct AppSettings {
    #[serde(default = "default_darkness")]
    pub(crate) darkness: u8,
    #[serde(default = "default_blur")]
    pub(crate) blur_opacity: u8,
    #[serde(default)]
    pub(crate) always_on_top: bool,
    #[serde(default = "default_quick_add_hotkey")]
    pub(crate) quick_add_hotkey: Option<HotkeyBinding>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            darkness: 80,
            blur_opacity: 100,
            always_on_top: false,
            quick_add_hotkey: default_quick_add_hotkey(),
        }
    }
}


pub(crate) static NEXT_ID_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub(crate) fn generate_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = NEXT_ID_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{}", ms, seq)
}


pub(crate) fn undo_progress(elapsed_secs: f32) -> f32 {
    (1.0 - (elapsed_secs / UNDO_DURATION_SECS)).clamp(0.0, 1.0)
}


#[derive(Clone, Copy)]
pub(crate) struct TaskAnimState {
    pub(crate) appear: f32,
    pub(crate) removing: bool,
    pub(crate) hover: f32,
}

impl TaskAnimState {
    pub(crate) fn steady() -> Self {
        Self {
            appear: 1.0,
            removing: false,
            hover: 0.0,
        }
    }
}


#[derive(Debug, Clone)]
pub(crate) enum ContextTarget {
    Task(String),
    Folder(String),
}

#[derive(Debug, Clone)]
pub(crate) enum ProjectPickerMode {
    MoveTask(String),
}

pub(crate) fn filter_folders_by_query<'a>(
    folders: &'a [FolderItem],
    query: &str,
) -> Vec<&'a FolderItem> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        folders.iter().collect()
    } else {
        folders
            .iter()
            .filter(|f| f.name.to_lowercase().contains(&q))
            .collect()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct UndoSnapshot {
    pub(crate) tasks: Vec<(usize, TaskItem)>,
    pub(crate) folders: Vec<(usize, FolderItem)>,
    pub(crate) created_at: Instant,
}

pub(crate) fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

#[derive(Clone, Copy)]
pub(crate) struct PopupAnimState {
    pub(crate) progress: f32,
    pub(crate) target_x: f32,
    pub(crate) target_y: f32,
    pub(crate) slide_dx: f32,
    pub(crate) slide_dy: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DragKind {
    RootTask,
    FolderTask(String),
    Folder,
}

pub(crate) struct DragState {
    pub(crate) kind: DragKind,
    pub(crate) item_id: String,
    pub(crate) window_id: iced::window::Id,
    pub(crate) cursor_pos: iced::Point,
    pub(crate) grab_offset_y: f32,
    pub(crate) card_height: f32,
    pub(crate) orig_slot: usize,
    pub(crate) moved_from_origin: bool,
    pub(crate) target_slot: Option<usize>,
    pub(crate) hover_folder_id: Option<String>,
    pub(crate) slot_anims: Vec<f32>,
    pub(crate) folder_drop_anims: std::collections::HashMap<String, f32>,
}

pub(crate) fn reorder_tasks_in_scope(
    tasks: &mut Vec<TaskItem>,
    folder_id: Option<&str>,
    task_id: &str,
    target_slot: usize,
) -> bool {
    let Some(old_pos) = tasks
        .iter()
        .position(|t| t.id == task_id && t.folder_id.as_deref() == folder_id)
    else {
        return false;
    };

    let scope_indices_before: Vec<usize> = tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.folder_id.as_deref() == folder_id)
        .map(|(i, _)| i)
        .collect();
    let old_slot = scope_indices_before
        .iter()
        .position(|&i| i == old_pos)
        .unwrap_or(0);
    let remaining_len = scope_indices_before.len().saturating_sub(1);
    let clamped_slot = target_slot.min(remaining_len);
    if clamped_slot == old_slot {
        return false;
    }

    let item = tasks.remove(old_pos);
    let remaining_indices: Vec<usize> = tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.folder_id.as_deref() == folder_id)
        .map(|(i, _)| i)
        .collect();

    let insert_idx = if remaining_indices.is_empty() {
        old_pos.min(tasks.len())
    } else if clamped_slot < remaining_indices.len() {
        remaining_indices[clamped_slot]
    } else {
        remaining_indices[remaining_indices.len() - 1] + 1
    };

    tasks.insert(insert_idx, item);
    true
}

pub(crate) fn reorder_folders(
    folders: &mut Vec<FolderItem>,
    folder_id: &str,
    target_slot: usize,
) -> bool {
    let Some(old_pos) = folders.iter().position(|f| f.id == folder_id) else {
        return false;
    };
    let clamped_slot = target_slot.min(folders.len().saturating_sub(1));
    if clamped_slot == old_pos {
        return false;
    }
    let item = folders.remove(old_pos);
    folders.insert(clamped_slot, item);
    true
}

pub(crate) fn move_task_to_folder(
    tasks: &mut Vec<TaskItem>,
    task_id: &str,
    folder_id: &str,
) -> bool {
    let Some(pos) = tasks.iter().position(|t| t.id == task_id) else {
        return false;
    };
    if tasks[pos].folder_id.as_deref() == Some(folder_id) {
        return false;
    }
    let mut item = tasks.remove(pos);
    item.folder_id = Some(folder_id.to_string());
    tasks.insert(0, item);
    true
}

pub(crate) fn compute_drop_slot(
    start_y: f32,
    item_heights: &[f32],
    gap: f32,
    current_slot: usize,
    drag_slot_span: f32,
    drag_center_y: f32,
) -> usize {
    let mut slot = current_slot.min(item_heights.len());
    let visual_y = |idx: usize, cur_slot: usize| -> f32 {
        let mut y = start_y;
        for &h in &item_heights[..idx] {
            y += h + gap;
        }
        if idx >= cur_slot {
            y += drag_slot_span;
        }
        y
    };
    while slot < item_heights.len() {
        let below_center = visual_y(slot, slot) + item_heights[slot] * 0.5;
        if drag_center_y >= below_center {
            slot += 1;
        } else {
            break;
        }
    }
    while slot > 0 {
        let above_center = visual_y(slot - 1, slot) + item_heights[slot - 1] * 0.5;
        if drag_center_y <= above_center {
            slot -= 1;
        } else {
            break;
        }
    }
    slot
}

pub(crate) fn hit_test_folder_drop(
    start_y: f32,
    folder_ids: &[String],
    folder_heights: &[f32],
    gap: f32,
    cursor_content_y: f32,
) -> Option<String> {
    let mut y = start_y;
    for (id, &h) in folder_ids.iter().zip(folder_heights.iter()) {
        if cursor_content_y >= y - 2.0 && cursor_content_y <= y + h + 2.0 {
            return Some(id.clone());
        }
        y += h + gap;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_binding_display_and_capture() {
        let def = HotkeyBinding::default_quick_add();
        assert_eq!(def.display_label(), "Alt + `");

        let captured = HotkeyBinding::from_iced_key(
            &iced::keyboard::Key::Character("ё".into()),
            &iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Backquote),
            iced::keyboard::Modifiers::ALT,
        )
        .expect("alt+backquote");
        assert_eq!(captured, def);

        let single_f2 = HotkeyBinding::from_iced_key(
            &iced::keyboard::Key::Named(iced::keyboard::key::Named::F2),
            &iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::F2),
            iced::keyboard::Modifiers::empty(),
        )
        .expect("single f2");
        assert_eq!(single_f2.modifiers, 0);
        assert_eq!(single_f2.vk, 0x71);
        assert_eq!(single_f2.display_label(), "F2");

        let bare_alt = HotkeyBinding::from_iced_key(
            &iced::keyboard::Key::Named(iced::keyboard::key::Named::Alt),
            &iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::AltLeft),
            iced::keyboard::Modifiers::ALT,
        );
        assert!(bare_alt.is_none());
    }

    #[test]
    fn settings_deserialize_without_hotkey_uses_default() {
        let old_json = r#"{"darkness":70,"blur_opacity":80,"always_on_top":true}"#;
        let settings: AppSettings = serde_json::from_str(old_json).expect("deserialize");
        assert_eq!(settings.darkness, 70);
        assert_eq!(settings.blur_opacity, 80);
        assert!(settings.always_on_top);
        assert_eq!(
            settings.quick_add_hotkey,
            Some(HotkeyBinding::default_quick_add())
        );
    }
}

