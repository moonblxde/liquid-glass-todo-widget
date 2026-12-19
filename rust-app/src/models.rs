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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct AppSettings {
    #[serde(default = "default_darkness")]
    pub(crate) darkness: u8,
    #[serde(default = "default_blur")]
    pub(crate) blur_opacity: u8,
    #[serde(default)]
    pub(crate) always_on_top: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            darkness: 80,
            blur_opacity: 100,
            always_on_top: false,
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

