use iced::widget::operation;
use iced::widget::{text_editor, Id as WidgetId};
use iced::window;
use iced::{Point, Size, Task};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::{App, Message};
use crate::constants::*;
use crate::layout::*;
use crate::models::*;
use crate::storage::*;
use crate::updater::{
    check_latest_release_async, download_and_verify_update, spawn_apply_update_and_prepare_exit,
    UpdateCheckResult, UpdateState,
};
use crate::widgets::{get_drag_viewport, get_recorded_height};
use crate::win32::glass as win32_glass;

impl App {
    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id, position, size) => {
                let is_main = Some(id) == self.main_window_id;
                let is_undo = Some(id) == self.undo_window_id;
                if is_main {
                    if let Some(pos) = position {
                        self.bounds.x = pos.x;
                        self.bounds.y = pos.y;
                    }
                    self.bounds.width = size.width.max(MIN_WIDTH);
                    self.bounds.height = size.height.max(MIN_HEIGHT);
                    self.ensure_tray();
                }
                let blur_opacity = if is_undo { 100 } else { self.settings.blur_opacity };
                let always_on_top = self.always_on_top;
                let initial_alpha = if is_main { 1.0 } else { 0.0 };
                if !is_main && !self.popup_anims.contains_key(&id) {
                    let pos = position.unwrap_or(Point::new(self.bounds.x, self.bounds.y));
                    self.start_popup_anim(id, pos.x, pos.y, 0.0, 0.0);
                }
                window::run(id, move |win| {
                    if let Ok(handle) = win.window_handle() {
                        if let window::raw_window_handle::RawWindowHandle::Win32(h) =
                            handle.as_raw()
                        {
                            let hwnd = h.hwnd.get();
                            win32_glass::prepare_window_styles(
                                hwnd,
                                is_main,
                                is_undo,
                                always_on_top,
                            );
                            win32_glass::apply_acrylic_with_alpha(hwnd, blur_opacity, initial_alpha);
                            win32_glass::show_window_initial(
                                hwnd,
                                is_main,
                                is_undo,
                                always_on_top,
                            );
                            return Some(hwnd);
                        }
                    }
                    None
                })
                .map(move |hwnd| Message::WindowHandleReady(id, hwnd))
            }
            Message::WindowHandleReady(id, hwnd) => {
                if Some(id) == self.main_window_id {
                    self.main_hwnd = hwnd;
                    win32_glass::set_allow_main_hide(!self.is_visible);
                } else if let Some(h) = hwnd {
                    self.popup_hwnds.insert(id, h);
                    if let Some(anim) = self.popup_anims.get(&id).copied() {
                        let eased = ease_out_cubic(anim.progress);
                        let cur_x = anim.target_x + anim.slide_dx * (1.0 - eased);
                        let cur_y = anim.target_y + anim.slide_dy * (1.0 - eased);
                        win32_glass::sync_popup_anim(h, cur_x, cur_y, eased);
                    }
                    if Some(id) == self.quick_add_window_id {
                        win32_glass::force_foreground_window(h);
                        return Task::batch([
                            window::gain_focus(id),
                            operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)),
                        ]);
                    }
                }
                Task::none()
            }
            Message::WindowResized(id, size) => {
                if Some(id) == self.main_window_id {
                    self.bounds.width = size.width.max(MIN_WIDTH);
                    self.bounds.height = size.height.max(MIN_HEIGHT);
                    save_bounds(&self.bounds);
                    return Task::batch([
                        self.close_menu(),
                        self.close_ctx_menu(),
                        self.close_project_picker(),
                        self.close_inline_picker(),
                        self.close_detail(true),
                        self.close_folder_window(true),
                        self.sync_undo_window_geometry(),
                    ]);
                }
                Task::none()
            }
            Message::WindowMoved(id, point) => {
                if Some(id) == self.main_window_id {
                    self.bounds.x = point.x;
                    self.bounds.y = point.y;
                    save_bounds(&self.bounds);
                    return Task::batch([
                        self.close_menu(),
                        self.close_ctx_menu(),
                        self.close_project_picker(),
                        self.close_inline_picker(),
                        self.close_detail(true),
                        self.close_folder_window(true),
                        self.sync_undo_window_geometry(),
                    ]);
                }
                Task::none()
            }
            Message::WindowUnfocused(id) => {
                if self.drag.as_ref().is_some_and(|d| d.window_id == id) {
                    self.drag = None;
                }
                if Some(id) == self.menu_window_id {
                    return self.close_menu();
                }
                if Some(id) == self.detail_window_id {
                    return self.close_detail(true);
                }
                if Some(id) == self.ctx_menu_window_id {
                    return self.close_ctx_menu();
                }
                if Some(id) == self.project_picker_window_id {
                    return self.close_project_picker();
                }
                if Some(id) == self.inline_picker_window_id {
                    return self.close_inline_picker();
                }
                if Some(id) == self.quick_add_window_id && self.inline_picker_window_id.is_none() {
                    return self.close_quick_add_window();
                }
                if Some(id) == self.folder_window_id
                    && self.ctx_menu_window_id.is_none()
                    && self.project_picker_window_id.is_none()
                {
                    return self.close_folder_window(true);
                }
                Task::none()
            }
            Message::WindowClosed(id) => {
                self.popup_anims.remove(&id);
                if let Some(h) = self.popup_hwnds.remove(&id) {
                    win32_glass::destroy_backdrop_for_hwnd(h);
                }
                if Some(id) == self.menu_window_id {
                    self.flush_dirty_settings();
                    if self.recording_hotkey.take().is_some() {
                        if let Some(hm) = &self.hotkey_manager {
                            hm.resume();
                        }
                    }
                    self.settings_subpage = SettingsSubpage::Main;
                    self.hotkey_info_hovered = None;
                    self.hotkey_info_anim = 0.0;
                    self.menu_window_id = None;
                    self.menu_closed_at = Some(Instant::now());
                } else if Some(id) == self.quick_add_window_id {
                    self.quick_add_window_id = None;
                    self.quick_add_closed_at = Some(Instant::now());
                    self.quick_add_content = text_editor::Content::new();
                    self.quick_add_scroll.reset();
                } else if Some(id) == self.detail_window_id {
                    self.detail_window_id = None;
                    if let Some(task_id) = self.detail_task_id.take() {
                        self.detail_closed_at = Some((Instant::now(), task_id));
                    }
                    self.detail_editing = false;
                    self.detail_content = text_editor::Content::new();
                    self.detail_scroll.reset();
                } else if Some(id) == self.ctx_menu_window_id {
                    self.ctx_menu_window_id = None;
                    self.ctx_menu_target = None;
                } else if Some(id) == self.project_picker_window_id {
                    self.project_picker_window_id = None;
                    self.project_picker_mode = None;
                    self.picker_creating_new = false;
                    self.picker_new_name.clear();
                    self.picker_scroll.reset();
                } else if Some(id) == self.inline_picker_window_id {
                    self.inline_picker_window_id = None;
                    self.inline_picker_closed_at = Some(Instant::now());
                    self.inline_picker_search.clear();
                    self.inline_picker_creating_new = false;
                    self.inline_picker_new_name.clear();
                    self.inline_picker_scroll.reset();
                } else if Some(id) == self.undo_window_id {
                    self.undo_window_id = None;
                    self.undo_toast = None;
                } else if Some(id) == self.folder_window_id {
                    self.folder_window_id = None;
                    if let Some(fid) = self.open_folder_id.take() {
                        self.folder_closed_at = Some((Instant::now(), fid));
                    }
                    self.folder_is_input_open = false;
                    self.folder_pending_input_close = false;
                    self.folder_input_content = text_editor::Content::new();
                    self.folder_input_anim = 0.0;
                    self.folder_detail_task_id = None;
                    self.folder_detail_editing = false;
                    self.folder_detail_content = text_editor::Content::new();
                    self.folder_list_scroll.reset();
                    self.folder_input_scroll.reset();
                    self.folder_detail_scroll.reset();
                }
                Task::none()
            }
            Message::CloseRequested(id) => {
                if Some(id) == self.menu_window_id {
                    return self.close_menu();
                }
                if Some(id) == self.detail_window_id {
                    return self.close_detail(true);
                }
                if Some(id) == self.ctx_menu_window_id {
                    return self.close_ctx_menu();
                }
                if Some(id) == self.project_picker_window_id {
                    return self.close_project_picker();
                }
                if Some(id) == self.inline_picker_window_id {
                    return self.close_inline_picker();
                }
                if Some(id) == self.quick_add_window_id {
                    return self.close_quick_add_window();
                }
                if Some(id) == self.folder_window_id {
                    return self.close_folder_window(true);
                }
                if Some(id) == self.undo_window_id {
                    self.undo_toast = None;
                    return self.close_undo_window();
                }
                self.set_visibility(false)
            }
            Message::StartDrag => {
                self.commit_editing();
                self.commit_folder_rename();
                let close_menu = self.close_menu();
                let close_ctx = self.close_ctx_menu();
                let close_picker = self.close_project_picker();
                let close_inline_picker = self.close_inline_picker();
                let close_detail = self.close_detail(true);
                if let Some(id) = self.main_window_id {
                    return Task::batch([
                        close_menu,
                        close_ctx,
                        close_picker,
                        close_inline_picker,
                        close_detail,
                        window::drag(id),
                    ]);
                }
                Task::batch([close_menu, close_ctx, close_picker, close_inline_picker, close_detail])
            }
            Message::DragResize(dir) => {
                self.commit_editing();
                self.commit_folder_rename();
                let close_menu = self.close_menu();
                let close_ctx = self.close_ctx_menu();
                let close_picker = self.close_project_picker();
                let close_inline_picker = self.close_inline_picker();
                let close_detail = self.close_detail(true);
                if let Some(id) = self.main_window_id {
                    return Task::batch([
                        close_menu,
                        close_ctx,
                        close_picker,
                        close_inline_picker,
                        close_detail,
                        window::drag_resize(id, dir),
                    ]);
                }
                Task::batch([close_menu, close_ctx, close_picker, close_inline_picker, close_detail])
            }
            Message::ToggleInput => {
                let open = !self.is_input_open;
                self.set_input_open(open)
            }
            Message::InputEditorAction(action) => {
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.input_content.perform(action);
                if !is_scroll {
                    let avail_w = (self.bounds.width - 28.0 - 38.0 - 26.0).max(80.0);
                    let fallback_vp = self.inline_input_current_box_height() - 4.0;
                    return Self::ensure_editor_cursor_visible(
                        &self.input_content,
                        &mut self.input_scroll,
                        INPUT_SCROLL_ID,
                        avail_w,
                        13.5,
                        18.0,
                        5.0,
                        fallback_vp,
                    );
                }
                Task::none()
            }
            Message::InputWheel(delta_px, max_y) => {
                Self::apply_wheel(
                    &mut self.input_scroll,
                    &mut self.anim_last_tick,
                    delta_px,
                    max_y,
                    INPUT_SCROLL_ID,
                )
            }
            Message::InputScrolled(viewport) => {
                self.input_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::InputSubmit => {
                let trimmed = self.input_content.text().trim().to_string();
                self.input_content = text_editor::Content::new();
                self.input_scroll.reset();
                if !trimmed.is_empty() {
                    let id = generate_id();
                    let folder_id = self.input_target_folder_id.take();
                    let matches_open_folder = self.folder_window_id.is_some()
                        && folder_id.is_some()
                        && folder_id == self.open_folder_id;
                    self.tasks.insert(
                        0,
                        TaskItem {
                            id: id.clone(),
                            text: trimmed,
                            completed: false,
                            folder_id,
                        },
                    );
                    self.task_anims.insert(
                        id,
                        TaskAnimState {
                            appear: 0.0,
                            removing: false,
                            hover: 0.0,
                        },
                    );
                    save_tasks(&self.tasks);
                    self.pending_input_close = true;
                    self.kick_animation();
                    if matches_open_folder {
                        return self.resize_folder_window();
                    }
                    return Task::none();
                }
                self.input_target_folder_id = None;
                self.set_input_open(false)
            }
            Message::AnimateTick => {
                let now = Instant::now();
                let dt = if let Some(last) = self.anim_last_tick.take() {
                    now.duration_since(last).as_secs_f32().clamp(0.001, 0.05)
                } else {
                    1.0 / 120.0
                };

                let mut still_animating = false;

                let input_speed = 1.0 / 0.18;
                let mut tasks = Vec::new();
                if self.is_input_open && self.input_anim < 1.0 {
                    self.input_anim = (self.input_anim + dt * input_speed).min(1.0);
                    if self.input_anim < 1.0 {
                        still_animating = true;
                    }
                } else if !self.is_input_open && self.input_anim > 0.0 {
                    self.input_anim = (self.input_anim - dt * input_speed).max(0.0);
                    if self.input_anim > 0.0 {
                        still_animating = true;
                    }
                }

                if self.folder_is_input_open && self.folder_input_anim < 1.0 {
                    self.folder_input_anim = (self.folder_input_anim + dt * input_speed).min(1.0);
                    if self.folder_input_anim < 1.0 {
                        still_animating = true;
                    }
                } else if !self.folder_is_input_open && self.folder_input_anim > 0.0 {
                    self.folder_input_anim = (self.folder_input_anim - dt * input_speed).max(0.0);
                    if self.folder_input_anim > 0.0 {
                        still_animating = true;
                    } else {
                        tasks.push(self.resize_folder_window());
                    }
                }

                let appear_speed = 1.0 / 0.18;
                let hover_speed = 1.0 / 0.15;
                let mut to_purge = Vec::new();
                let mut any_appearing = false;

                for t in &self.tasks {
                    let anim = self
                        .task_anims
                        .entry(t.id.clone())
                        .or_insert_with(TaskAnimState::steady);

                    if anim.removing {
                        if anim.appear > 0.0 {
                            anim.appear = (anim.appear - dt * appear_speed).max(0.0);
                        }
                        if anim.appear <= 0.0 {
                            to_purge.push(t.id.clone());
                            continue;
                        } else {
                            still_animating = true;
                        }
                    } else if anim.appear < 1.0 {
                        anim.appear = (anim.appear + dt * appear_speed).min(1.0);
                        if anim.appear < 1.0 {
                            any_appearing = true;
                            still_animating = true;
                        }
                    }

                    let is_hovered = self.hovered_task_id.as_deref() == Some(t.id.as_str());
                    let is_detail_open = self.detail_window_id.is_some()
                        && self.detail_task_id.as_deref() == Some(t.id.as_str());
                    let hover_target = if is_hovered || is_detail_open { 1.0 } else { 0.0 };
                    if (anim.hover - hover_target).abs() > 0.001 {
                        if anim.hover < hover_target {
                            anim.hover = (anim.hover + dt * hover_speed).min(hover_target);
                        } else {
                            anim.hover = (anim.hover - dt * hover_speed).max(hover_target);
                        }
                        if (anim.hover - hover_target).abs() > 0.001 {
                            still_animating = true;
                        } else {
                            anim.hover = hover_target;
                        }
                    }
                }

                if !to_purge.is_empty() {
                    self.tasks.retain(|t| !to_purge.contains(&t.id));
                    for id in &to_purge {
                        self.task_anims.remove(id);
                    }
                    save_tasks(&self.tasks);
                }

                if self.pending_input_close && !any_appearing {
                    self.pending_input_close = false;
                    tasks.push(self.set_input_open(false));
                } else if self.pending_input_close {
                    still_animating = true;
                }
                if self.folder_pending_input_close && !any_appearing {
                    self.folder_pending_input_close = false;
                    tasks.push(self.set_folder_input_open(false));
                    still_animating = true;
                } else if self.folder_pending_input_close {
                    still_animating = true;
                }

                if self.main_scroll.animating {
                    tasks.push(self.main_scroll.tick(dt, MAIN_LIST_SCROLL_ID));
                    if self.main_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.detail_scroll.animating {
                    let scroll_id = if self.detail_editing {
                        DETAIL_EDIT_SCROLL_ID
                    } else {
                        DETAIL_VIEW_SCROLL_ID
                    };
                    tasks.push(self.detail_scroll.tick(dt, scroll_id));
                    if self.detail_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.clear_btn_hovered {
                    let delay_done = self.clear_tooltip_anim > 0.001
                        || self.clear_btn_hover_since.is_some_and(|t| {
                            t.elapsed() >= Duration::from_millis(TOOLTIP_DELAY_MS)
                        });
                    if delay_done {
                        if self.clear_tooltip_anim < 1.0 {
                            self.clear_tooltip_anim =
                                (self.clear_tooltip_anim + dt * (1.0 / 0.15)).min(1.0);
                            if self.clear_tooltip_anim < 1.0 {
                                still_animating = true;
                            }
                        }
                    } else {
                        still_animating = true;
                    }
                } else if self.clear_tooltip_anim > 0.0 {
                    self.clear_tooltip_anim =
                        (self.clear_tooltip_anim - dt * (1.0 / 0.15)).max(0.0);
                    if self.clear_tooltip_anim > 0.0 {
                        still_animating = true;
                    }
                }
                if self.hotkey_info_hovered.is_some() {
                    let delay_done = self.hotkey_info_anim > 0.001
                        || self.hotkey_info_hover_since.is_some_and(|t| {
                            t.elapsed() >= Duration::from_millis(TOOLTIP_DELAY_MS)
                        });
                    if delay_done {
                        if self.hotkey_info_anim < 1.0 {
                            self.hotkey_info_anim =
                                (self.hotkey_info_anim + dt * (1.0 / 0.15)).min(1.0);
                            if self.hotkey_info_anim < 1.0 {
                                still_animating = true;
                            }
                        }
                    } else {
                        still_animating = true;
                    }
                } else if self.hotkey_info_anim > 0.0 {
                    self.hotkey_info_anim = (self.hotkey_info_anim - dt * (1.0 / 0.15)).max(0.0);
                    if self.hotkey_info_anim > 0.0 {
                        still_animating = true;
                    }
                }

                let progress_target = self.progress_target_ratio();
                if (self.progress_anim - progress_target).abs() > 0.0005 {
                    let factor = 1.0 - (-dt * 12.0).exp();
                    self.progress_anim += (progress_target - self.progress_anim) * factor;
                    if (self.progress_anim - progress_target).abs() <= 0.0005 {
                        self.progress_anim = progress_target;
                    } else {
                        still_animating = true;
                    }
                }

                if self.input_scroll.animating {
                    tasks.push(self.input_scroll.tick(dt, INPUT_SCROLL_ID));
                    if self.input_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.quick_add_scroll.animating {
                    tasks.push(self.quick_add_scroll.tick(dt, QUICK_ADD_INPUT_SCROLL_ID));
                    if self.quick_add_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.edit_scroll.animating {
                    tasks.push(self.edit_scroll.tick(dt, EDIT_INLINE_SCROLL_ID));
                    if self.edit_scroll.animating {
                        still_animating = true;
                    }
                }

                for f in &self.folders {
                    let h = self.folder_anims.entry(f.id.clone()).or_insert(0.0);
                    let target = if self.hovered_folder_id.as_deref() == Some(f.id.as_str())
                        || (self.folder_window_id.is_some()
                            && self.open_folder_id.as_deref() == Some(f.id.as_str()))
                    {
                        1.0
                    } else {
                        0.0
                    };
                    if (*h - target).abs() > 0.001 {
                        if *h < target {
                            *h = (*h + dt * hover_speed).min(target);
                        } else {
                            *h = (*h - dt * hover_speed).max(target);
                        }
                        if (*h - target).abs() > 0.001 {
                            still_animating = true;
                        } else {
                            *h = target;
                        }
                    }
                }

                if let Some(toast) = &self.undo_toast {
                    if toast.created_at.elapsed().as_secs_f32() >= UNDO_DURATION_SECS {
                        self.undo_toast = None;
                        tasks.push(self.close_undo_window());
                    } else {
                        still_animating = true;
                    }
                }

                if self.folder_list_scroll.animating {
                    tasks.push(self.folder_list_scroll.tick(dt, FOLDER_LIST_SCROLL_ID));
                    if self.folder_list_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.folder_input_scroll.animating {
                    tasks.push(self.folder_input_scroll.tick(dt, FOLDER_INPUT_SCROLL_ID));
                    if self.folder_input_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.folder_detail_scroll.animating {
                    let fid = if self.folder_detail_editing {
                        FOLDER_EDIT_SCROLL_ID
                    } else {
                        FOLDER_VIEW_SCROLL_ID
                    };
                    tasks.push(self.folder_detail_scroll.tick(dt, fid));
                    if self.folder_detail_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.picker_scroll.animating {
                    tasks.push(self.picker_scroll.tick(dt, PICKER_LIST_SCROLL_ID));
                    if self.picker_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.inline_picker_scroll.animating {
                    tasks.push(self.inline_picker_scroll.tick(dt, INLINE_PICKER_SCROLL_ID));
                    if self.inline_picker_scroll.animating {
                        still_animating = true;
                    }
                }
                if self.hotkeys_scroll.animating {
                    tasks.push(self.hotkeys_scroll.tick(dt, HOTKEYS_LIST_SCROLL_ID));
                    if self.hotkeys_scroll.animating {
                        still_animating = true;
                    }
                }

                let popup_fade_speed = 1.0 / 0.16;
                for (win_id, anim) in self.popup_anims.iter_mut() {
                    if anim.progress < 1.0 {
                        anim.progress = (anim.progress + dt * popup_fade_speed).min(1.0);
                        if anim.progress < 1.0 {
                            still_animating = true;
                        }
                        let eased = ease_out_cubic(anim.progress);
                        let cur_x = anim.target_x + anim.slide_dx * (1.0 - eased);
                        let cur_y = anim.target_y + anim.slide_dy * (1.0 - eased);
                        if let Some(&hwnd) = self.popup_hwnds.get(win_id) {
                            win32_glass::sync_popup_anim(hwnd, cur_x, cur_y, eased);
                        }
                    }
                }

                if self.drag.is_some() {
                    still_animating = true;
                    let slot_speed = 1.0 / 0.16;
                    let drop_speed = 1.0 / 0.12;
                    let mut need_recompute = false;

                    if let Some(drag) = &mut self.drag {
                        for (i, val) in drag.slot_anims.iter_mut().enumerate() {
                            let target = if drag.target_slot == Some(i) { 1.0 } else { 0.0 };
                            if (*val - target).abs() > 0.001 {
                                if *val < target {
                                    *val = (*val + dt * slot_speed).min(target);
                                } else {
                                    *val = (*val - dt * slot_speed).max(target);
                                }
                            } else {
                                *val = target;
                            }
                        }

                        for f in &self.folders {
                            let val = drag.folder_drop_anims.entry(f.id.clone()).or_insert(0.0);
                            let target = if drag.hover_folder_id.as_deref() == Some(f.id.as_str()) {
                                1.0
                            } else {
                                0.0
                            };
                            if (*val - target).abs() > 0.001 {
                                if *val < target {
                                    *val = (*val + dt * drop_speed).min(target);
                                } else {
                                    *val = (*val - dt * drop_speed).max(target);
                                }
                            } else {
                                *val = target;
                            }
                        }

                        let is_main = !matches!(drag.kind, DragKind::FolderTask(_));
                        if let Some(vp) = get_drag_viewport(is_main) {
                            let scroll = if is_main {
                                &mut self.main_scroll
                            } else {
                                &mut self.folder_list_scroll
                            };
                            let scroll_id = if is_main {
                                MAIN_LIST_SCROLL_ID
                            } else {
                                FOLDER_LIST_SCROLL_ID
                            };
                            if scroll.max_y > 0.5 {
                                let edge = 28.0;
                                let mut dy = 0.0;
                                if drag.cursor_pos.y < vp.y + edge {
                                    let ratio = ((vp.y + edge - drag.cursor_pos.y) / edge).clamp(0.0, 1.0);
                                    dy = -ratio * 320.0 * dt;
                                } else if drag.cursor_pos.y > vp.y + vp.height - edge {
                                    let ratio = ((drag.cursor_pos.y - (vp.y + vp.height - edge)) / edge)
                                        .clamp(0.0, 1.0);
                                    dy = ratio * 320.0 * dt;
                                }
                                if dy.abs() > 0.01 {
                                    let next_y = (scroll.current_y + dy).clamp(0.0, scroll.max_y);
                                    if (next_y - scroll.current_y).abs() > 0.01 {
                                        scroll.current_y = next_y;
                                        scroll.target_y = next_y;
                                        scroll.velocity_y = 0.0;
                                        scroll.animating = false;
                                        tasks.push(operation::scroll_to(
                                            WidgetId::new(scroll_id),
                                            iced::widget::scrollable::AbsoluteOffset {
                                                x: 0.0,
                                                y: next_y,
                                            },
                                        ));
                                        need_recompute = true;
                                    }
                                }
                            }
                        }
                    }

                    if need_recompute {
                        self.recompute_drag_target();
                    }
                }

                if self.blur_dirty_commit {
                    if self
                        .blur_last_commit
                        .is_none_or(|t| t.elapsed() >= Duration::from_millis(16))
                    {
                        self.blur_dirty_commit = false;
                        self.blur_last_commit = Some(now);
                        if let Some(target_id) = self.main_window_id.or(self.menu_window_id) {
                            let val = self.settings.blur_opacity;
                            tasks.push(
                                window::run(target_id, move |_| {
                                    win32_glass::update_all_blur_opacity(val);
                                })
                                .discard(),
                            );
                        }
                    } else {
                        still_animating = true;
                    }
                }

                if still_animating {
                    self.anim_last_tick = Some(now);
                }

                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            Message::TaskHover(id, entered) => {
                if entered {
                    self.hovered_task_id = Some(id);
                } else if self.hovered_task_id.as_deref() == Some(id.as_str()) {
                    self.hovered_task_id = None;
                }
                self.kick_animation();
                Task::none()
            }
            Message::MainListWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.main_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                MAIN_LIST_SCROLL_ID,
            ),
            Message::MainListScrolled(viewport) => {
                self.main_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::DetailViewWheel(delta_px, max_y) => {
                let scroll_id = if self.detail_editing {
                    DETAIL_EDIT_SCROLL_ID
                } else {
                    DETAIL_VIEW_SCROLL_ID
                };
                Self::apply_wheel(
                    &mut self.detail_scroll,
                    &mut self.anim_last_tick,
                    delta_px,
                    max_y,
                    scroll_id,
                )
            }
            Message::DetailViewScrolled(viewport) => {
                self.detail_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::ToggleComplete(id, completed) => {
                self.commit_editing();
                if let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) {
                    task.completed = completed;
                    save_tasks(&self.tasks);
                }
                Task::none()
            }
            Message::DeleteTask(id) => {
                if self.editing_id.as_deref() == Some(&id) {
                    self.editing_id = None;
                    self.editing_content = text_editor::Content::new();
                } else {
                    self.commit_editing();
                }
                let close_detail = if self.detail_task_id.as_deref() == Some(&id) {
                    self.close_detail(false)
                } else {
                    Task::none()
                };
                if self.folder_detail_task_id.as_deref() == Some(&id) {
                    self.folder_detail_task_id = None;
                    self.folder_detail_editing = false;
                    self.folder_detail_content = text_editor::Content::new();
                }
                let close_folder_if_pruned = self.remove_tasks_with_undo(&[id], Vec::new());
                let resize_folder = self.resize_folder_window();
                Task::batch([close_detail, close_folder_if_pruned, resize_folder])
            }
            Message::TaskSingleClick(id) => {
                self.commit_editing();
                self.commit_folder_rename();
                let in_folder = self
                    .folder_window_id
                    .is_some()
                    && self
                        .tasks
                        .iter()
                        .any(|t| t.id == id && t.folder_id == self.open_folder_id);
                if in_folder {
                    if let Some((closed_at, closed_id)) = &self.folder_detail_closed_at {
                        if closed_id == &id && closed_at.elapsed() < Duration::from_millis(250) {
                            return Task::none();
                        }
                    }
                    self.folder_detail_task_id = Some(id);
                    self.folder_detail_editing = false;
                    self.folder_detail_content = text_editor::Content::new();
                    self.folder_detail_scroll.reset();
                    return self.resize_folder_window();
                }
                if let Some((closed_at, closed_id)) = &self.detail_closed_at {
                    if closed_id == &id && closed_at.elapsed() < Duration::from_millis(250) {
                        return Task::none();
                    }
                }
                if self.detail_task_id.as_deref() == Some(&id) && self.detail_window_id.is_some() {
                    return self.close_detail(self.detail_editing);
                }
                self.pending_detail_open = Some((id, Instant::now()));
                Task::none()
            }
            Message::CheckPendingDetail => {
                if let Some((id, started)) = &self.pending_detail_open {
                    if started.elapsed() >= Duration::from_millis(DETAIL_OPEN_DELAY_MS) {
                        let task_id = id.clone();
                        self.pending_detail_open = None;
                        return self.open_detail_window(task_id, false);
                    }
                }
                Task::none()
            }
            Message::TaskDoubleClick(id, is_overflow) => {
                self.pending_detail_open = None;
                let in_folder = self
                    .folder_window_id
                    .is_some()
                    && self
                        .tasks
                        .iter()
                        .any(|t| t.id == id && t.folder_id == self.open_folder_id);
                if in_folder {
                    if let Some(task) = self.tasks.iter().find(|t| t.id == id) {
                        self.folder_detail_task_id = Some(id);
                        self.folder_detail_editing = true;
                        self.folder_detail_content = text_editor::Content::with_text(&task.text);
                        self.folder_detail_scroll.reset();
                        return Task::batch([
                            self.resize_folder_window(),
                            operation::focus(WidgetId::new(FOLDER_DETAIL_INPUT_ID)),
                            operation::move_cursor_to_end(WidgetId::new(
                                FOLDER_DETAIL_INPUT_ID,
                            )),
                        ]);
                    }
                    return Task::none();
                }
                if is_overflow {
                    self.open_detail_window(id, true)
                } else {
                    self.start_editing_task(id)
                }
            }
            Message::EditingEditorAction(action) => {
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.editing_content.perform(action);
                if !is_scroll {
                    let avail_w = (self.bounds.width - 28.0 - 48.0).max(80.0);
                    return Self::ensure_editor_cursor_visible(
                        &self.editing_content,
                        &mut self.edit_scroll,
                        EDIT_INLINE_SCROLL_ID,
                        avail_w,
                        14.0,
                        20.0,
                        4.0,
                        88.0,
                    );
                }
                Task::none()
            }
            Message::EditWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.edit_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                EDIT_INLINE_SCROLL_ID,
            ),
            Message::EditScrolled(viewport) => {
                self.edit_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::EditingSubmit | Message::ClickOutsideEdit => {
                self.commit_editing();
                self.commit_folder_rename();
                Task::none()
            }
            Message::DetailEditorAction(action) => {
                let is_edit = matches!(&action, text_editor::Action::Edit(_));
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.detail_content.perform(action);
                if !is_scroll {
                    let mut cmds = Vec::new();
                    let max_h = self.bounds.height.clamp(220.0, DETAIL_MAX_HEIGHT);
                    let new_h = compute_detail_window_height(&self.detail_content.text(), max_h);
                    if is_edit {
                        if let Some(detail_id) = self.detail_window_id {
                            cmds.push(window::resize(detail_id, Size::new(DETAIL_WIDTH, new_h)));
                        }
                    }
                    let fallback_vp = (new_h - 68.0).max(DETAIL_LINE_HEIGHT);
                    cmds.push(Self::ensure_editor_cursor_visible(
                        &self.detail_content,
                        &mut self.detail_scroll,
                        DETAIL_EDIT_SCROLL_ID,
                        DETAIL_WIDTH - 48.0,
                        14.0,
                        DETAIL_LINE_HEIGHT,
                        6.0,
                        fallback_vp,
                    ));
                    return Task::batch(cmds);
                }
                Task::none()
            }
            Message::DetailSubmit => self.close_detail(true),
            Message::EscapePressed => {
                if self.recording_hotkey.take().is_some() {
                    if let Some(hm) = &self.hotkey_manager {
                        hm.resume();
                    }
                    return Task::none();
                }
                if self.drag.is_some() {
                    self.drag = None;
                    return Task::none();
                }
                if self.inline_picker_window_id.is_some() {
                    let was_quick_add = self.inline_picker_anchor == InlinePickerAnchor::QuickAdd;
                    let close = self.close_inline_picker();
                    if was_quick_add {
                        if let Some(qid) = self.quick_add_window_id {
                            return Task::batch([
                                close,
                                window::gain_focus(qid),
                                operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)),
                            ]);
                        }
                    }
                    return close;
                }
                if self.quick_add_window_id.is_some() {
                    return self.close_quick_add_window();
                }
                if self.ctx_menu_window_id.is_some() {
                    return self.close_ctx_menu();
                } else if self.project_picker_window_id.is_some() {
                    return self.close_project_picker();
                } else if self.menu_window_id.is_some() {
                    return self.close_menu();
                } else if self.detail_window_id.is_some() {
                    return self.close_detail(false);
                } else if self.editing_folder_id.is_some() {
                    self.editing_folder_id = None;
                    self.editing_folder_name.clear();
                } else if self.folder_window_id.is_some() {
                    if self.folder_detail_task_id.is_some() {
                        self.folder_detail_task_id = None;
                        self.folder_detail_editing = false;
                        self.folder_detail_content = text_editor::Content::new();
                        self.folder_detail_scroll.reset();
                        return self.resize_folder_window();
                    } else if self.folder_is_input_open {
                        return self.set_folder_input_open(false);
                    } else {
                        return self.close_folder_window(false);
                    }
                } else if self.editing_id.is_some() {
                    self.editing_id = None;
                    self.editing_content = text_editor::Content::new();
                } else if self.is_input_open {
                    return self.set_input_open(false);
                }
                Task::none()
            }
            Message::ClearCompleted => {
                self.clear_btn_hovered = false;
                self.clear_btn_hover_since = None;
                self.kick_animation();
                self.commit_editing();
                self.commit_folder_rename();
                let close_detail = if let Some(tid) = &self.detail_task_id {
                    if self.tasks.iter().any(|t| t.id == *tid && t.completed) {
                        self.close_detail(false)
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                };
                if let Some(tid) = &self.folder_detail_task_id {
                    if self.tasks.iter().any(|t| t.id == *tid && t.completed) {
                        self.folder_detail_task_id = None;
                        self.folder_detail_editing = false;
                        self.folder_detail_content = text_editor::Content::new();
                    }
                }
                let completed_ids: Vec<String> = self
                    .tasks
                    .iter()
                    .filter(|t| t.completed)
                    .map(|t| t.id.clone())
                    .collect();
                let close_folder = if !completed_ids.is_empty() {
                    self.remove_tasks_with_undo(&completed_ids, Vec::new())
                } else {
                    Task::none()
                };
                Task::batch([close_detail, close_folder, self.resize_folder_window()])
            }
            Message::DarknessChanged(val) => {
                self.settings.darkness = val;
                self.settings_dirty = true;
                Task::none()
            }
            Message::BlurOpacityChanged(val) => {
                if self.settings.blur_opacity == val {
                    return Task::none();
                }
                self.settings.blur_opacity = val;
                self.settings_dirty = true;
                let flush_now = val == 0
                    || val == 100
                    || self
                        .blur_last_commit
                        .is_none_or(|t| t.elapsed() >= Duration::from_millis(16));
                if flush_now {
                    self.blur_dirty_commit = false;
                    self.blur_last_commit = Some(Instant::now());
                    if let Some(target_id) = self.main_window_id.or(self.menu_window_id) {
                        return window::run(target_id, move |_| {
                            win32_glass::update_all_blur_opacity(val);
                        })
                        .discard();
                    }
                    Task::none()
                } else {
                    self.blur_dirty_commit = true;
                    self.kick_animation();
                    Task::none()
                }
            }
            Message::OpenOptionsMenu => {
                self.commit_editing();
                if self.menu_window_id.is_some() {
                    return self.close_menu();
                }
                if self
                    .menu_closed_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
                {
                    return Task::none();
                }
                let (pos, on_right) = self.popup_pos_side_with_side(MENU_WIDTH, MENU_HEIGHT);
                let slide_dx = if on_right { -8.0 } else { 8.0 };
                let (menu_id, open_task) = window::open(window::Settings {
                    size: Size::new(MENU_WIDTH, MENU_HEIGHT),
                    position: window::Position::Specific(Point::new(pos.x + slide_dx, pos.y)),
                    visible: false,
                    decorations: false,
                    transparent: true,
                    resizable: false,
                    level: window::Level::AlwaysOnTop,
                    exit_on_close_request: false,
                    platform_specific: window::settings::PlatformSpecific {
                        skip_taskbar: true,
                        undecorated_shadow: false,
                        corner_preference: window::settings::platform::CornerPreference::Round,
                        ..Default::default()
                    },
                    ..Default::default()
                });
                self.menu_window_id = Some(menu_id);
                self.start_popup_anim(menu_id, pos.x, pos.y, slide_dx, 0.0);
                let close_inline_picker = self.close_inline_picker();
                let refresh_bg = if let Some(main_id) = self.main_window_id {
                    window::run(main_id, |_| {
                        win32_glass::refresh_desktop_backdrop(false);
                    })
                    .discard()
                } else {
                    Task::none()
                };
                Task::batch([close_inline_picker, refresh_bg, open_task.discard()])
            }
            Message::ToggleAlwaysOnTop => {
                let close_menu = self.close_menu();
                self.always_on_top = !self.always_on_top;
                let always_on_top = self.always_on_top;
                self.settings.always_on_top = always_on_top;
                save_settings(&self.settings);
                self.sync_menus();
                if let Some(id) = self.main_window_id {
                    let pin_task = window::run(id, move |win| {
                        if let Ok(handle) = win.window_handle() {
                            if let window::raw_window_handle::RawWindowHandle::Win32(h) =
                                handle.as_raw()
                            {
                                win32_glass::set_main_topmost_state(h.hwnd.get(), always_on_top);
                            }
                        }
                    })
                    .discard();
                    return Task::batch([close_menu, pin_task]);
                }
                win32_glass::set_main_always_on_top(always_on_top);
                close_menu
            }
            Message::ToggleAutostart => {
                let close_menu = self.close_menu();
                self.autostart_enabled = toggle_autostart_registry(!self.autostart_enabled);
                self.sync_menus();
                close_menu
            }
            Message::ResetBounds => {
                let close_menu = self.close_menu();
                let close_ctx = self.close_ctx_menu();
                let close_picker = self.close_project_picker();
                let close_inline_picker = self.close_inline_picker();
                let close_detail = self.close_detail(true);
                let close_folder = self.close_folder_window(true);
                self.bounds = WindowBounds::default();
                save_bounds(&self.bounds);
                if let Some(id) = self.main_window_id {
                    return Task::batch([
                        close_menu,
                        close_ctx,
                        close_picker,
                        close_inline_picker,
                        close_detail,
                        close_folder,
                        window::move_to(id, Point::new(DEFAULT_X, DEFAULT_Y)),
                        window::resize(id, Size::new(DEFAULT_WIDTH, DEFAULT_HEIGHT)),
                    ]);
                }
                Task::batch([close_menu, close_ctx, close_picker, close_inline_picker, close_detail, close_folder])
            }
            Message::ToggleVisibility => self.set_visibility(!self.is_visible),
            Message::CheckForUpdatesAuto => {
                if matches!(
                    self.update_state,
                    UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing
                ) {
                    return Task::none();
                }
                Task::perform(check_latest_release_async(), |res| {
                    Message::UpdateCheckFinished(false, res)
                })
            }
            Message::CheckForUpdatesManual => {
                if matches!(
                    self.update_state,
                    UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing
                ) {
                    return Task::none();
                }
                self.update_state = UpdateState::Checking;
                Task::perform(check_latest_release_async(), |res| {
                    Message::UpdateCheckFinished(true, res)
                })
            }
            Message::UpdateCheckFinished(is_manual, result) => {
                match result {
                    UpdateCheckResult::Available(info) => {
                        self.update_state = UpdateState::Available(info);
                    }
                    UpdateCheckResult::UpToDate => {
                        self.update_state = UpdateState::UpToDate;
                    }
                    UpdateCheckResult::NotConfiguredOrEmpty => {
                        self.update_state = if is_manual {
                            UpdateState::UpToDate
                        } else {
                            UpdateState::Idle
                        };
                    }
                    UpdateCheckResult::Failed(err) => {
                        if is_manual {
                            self.update_state = UpdateState::Error(err);
                        } else if matches!(self.update_state, UpdateState::Checking) {
                            self.update_state = UpdateState::Idle;
                        }
                    }
                }
                Task::none()
            }
            Message::StartUpdateInstall => {
                let info = match &self.update_state {
                    UpdateState::Available(info) => info.clone(),
                    _ => return Task::none(),
                };
                self.update_progress.store(0, Ordering::Relaxed);
                self.update_state = UpdateState::Downloading {
                    info: info.clone(),
                    percent: 0,
                };
                let progress = self.update_progress.clone();
                Task::perform(
                    async move {
                        let (tx, rx) = iced::futures::channel::oneshot::channel();
                        std::thread::spawn(move || {
                            let res = download_and_verify_update(&info, progress);
                            let _ = tx.send(res);
                        });
                        rx.await.unwrap_or_else(|_| Err(String::from("Ошибка потока")))
                    },
                    Message::UpdateDownloadFinished,
                )
            }
            Message::PollUpdateProgress => {
                if let UpdateState::Downloading { ref mut percent, .. } = self.update_state {
                    *percent = self.update_progress.load(Ordering::Relaxed);
                }
                Task::none()
            }
            Message::UpdateDownloadFinished(result) => {
                match result {
                    Ok(staged_path) => {
                        self.update_state = UpdateState::Installing;
                        self.commit_editing();
                        self.commit_detail_edit();
                        self.commit_folder_detail_edit();
                        self.commit_folder_rename();
                        save_settings(&self.settings);
                        save_bounds(&self.bounds);
                        save_tasks(&self.tasks);
                        save_folders(&self.folders);
                        match spawn_apply_update_and_prepare_exit(&staged_path) {
                            Ok(()) => {
                                if let Some(mut hm) = self.hotkey_manager.take() {
                                    hm.shutdown();
                                }
                                if let Some(mut tray) = self.tray_state.take() {
                                    tray.shutdown();
                                }
                                std::process::exit(0);
                            }
                            Err(e) => {
                                self.update_state = UpdateState::Error(e);
                            }
                        }
                    }
                    Err(e) => {
                        self.update_state = UpdateState::Error(e);
                    }
                }
                Task::none()
            }
            Message::QuitApp => {
                self.commit_editing();
                self.commit_detail_edit();
                self.commit_folder_detail_edit();
                self.commit_folder_rename();
                let removing_ids: Vec<String> = self
                    .task_anims
                    .iter()
                    .filter(|(_, a)| a.removing)
                    .map(|(id, _)| id.clone())
                    .collect();
                if !removing_ids.is_empty() {
                    self.tasks.retain(|t| !removing_ids.contains(&t.id));
                }
                self.settings_dirty = false;
                save_settings(&self.settings);
                save_bounds(&self.bounds);
                save_tasks(&self.tasks);
                save_folders(&self.folders);
                if let Some(mut hm) = self.hotkey_manager.take() {
                    hm.shutdown();
                }
                if let Some(mut tray) = self.tray_state.take() {
                    tray.shutdown();
                }
                iced::exit()
            }
            Message::TrayLeftClick => {
                let can_toggle = self
                    .last_tray_toggle
                    .map(|t| t.elapsed() >= Duration::from_millis(250))
                    .unwrap_or(true);
                if can_toggle {
                    self.set_visibility(!self.is_visible)
                } else {
                    Task::none()
                }
            }
            Message::TrayDoubleClick => {
                if !self.is_visible {
                    self.set_visibility(true)
                } else {
                    Task::none()
                }
            }
            Message::DesktopZCheck => {
                self.flush_dirty_settings();
                if self.tray_state.is_none() && self.last_tray_check.elapsed() >= Duration::from_secs(2) {
                    self.ensure_tray();
                }
                if self.is_visible {
                    if let Some(hwnd) = self.main_hwnd {
                        win32_glass::keep_above_desktop(hwnd, self.always_on_top);
                    }
                }
                Task::none()
            }
            Message::ClearBtnHover(hovered) => {
                self.clear_btn_hovered = hovered;
                self.clear_btn_hover_since = if hovered { Some(Instant::now()) } else { None };
                self.kick_animation();
                Task::none()
            }
            Message::FolderHover(id, entered) => {
                if entered {
                    self.hovered_folder_id = Some(id);
                } else if self.hovered_folder_id.as_deref() == Some(id.as_str()) {
                    self.hovered_folder_id = None;
                }
                self.kick_animation();
                Task::none()
            }
            Message::OpenFolder(fid) => {
                if self.folder_window_id.is_some()
                    && self.open_folder_id.as_deref() == Some(fid.as_str())
                {
                    return self.close_folder_window(true);
                }
                if let Some((closed_at, closed_id)) = &self.folder_closed_at {
                    if closed_id == &fid && closed_at.elapsed() < Duration::from_millis(250) {
                        return Task::none();
                    }
                }
                self.open_folder_window(fid)
            }
            Message::FolderListWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.folder_list_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                FOLDER_LIST_SCROLL_ID,
            ),
            Message::FolderListScrolled(viewport) => {
                self.folder_list_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::FolderToggleInput => {
                let open = !self.folder_is_input_open;
                self.set_folder_input_open(open)
            }
            Message::FolderInputEditorAction(action) => {
                let is_edit = matches!(&action, text_editor::Action::Edit(_));
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.folder_input_content.perform(action);
                if !is_scroll {
                    let mut cmds = Vec::new();
                    if is_edit {
                        cmds.push(self.resize_folder_window());
                    }
                    let avail_w = (DETAIL_WIDTH - 24.0 - 38.0 - 20.0).max(80.0);
                    let th = measure_wrapped_text_height_lh(
                        &self.folder_input_content.text(),
                        avail_w,
                        13.5,
                        iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0)),
                        NUNITO_SEMIBOLD,
                    );
                    let fallback_vp = inline_input_box_height(th) - 4.0;
                    cmds.push(Self::ensure_editor_cursor_visible(
                        &self.folder_input_content,
                        &mut self.folder_input_scroll,
                        FOLDER_INPUT_SCROLL_ID,
                        avail_w,
                        13.5,
                        18.0,
                        5.0,
                        fallback_vp,
                    ));
                    return Task::batch(cmds);
                }
                Task::none()
            }
            Message::FolderInputWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.folder_input_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                FOLDER_INPUT_SCROLL_ID,
            ),
            Message::FolderInputScrolled(viewport) => {
                self.folder_input_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::FolderInputSubmit => {
                let trimmed = self.folder_input_content.text().trim().to_string();
                self.folder_input_content = text_editor::Content::new();
                self.folder_input_scroll.reset();
                if !trimmed.is_empty() {
                    if let Some(fid) = self.open_folder_id.clone() {
                        let id = generate_id();
                        self.tasks.insert(
                            0,
                            TaskItem {
                                id: id.clone(),
                                text: trimmed,
                                completed: false,
                                folder_id: Some(fid),
                            },
                        );
                        self.task_anims.insert(
                            id,
                            TaskAnimState {
                                appear: 0.0,
                                removing: false,
                                hover: 0.0,
                            },
                        );
                        save_tasks(&self.tasks);
                        self.folder_pending_input_close = true;
                        self.kick_animation();
                        return self.resize_folder_window();
                    }
                }
                self.set_folder_input_open(false)
            }
            Message::FolderDetailBack => {
                self.commit_folder_detail_edit();
                if let Some(tid) = self.folder_detail_task_id.take() {
                    self.folder_detail_closed_at = Some((Instant::now(), tid));
                }
                self.folder_detail_editing = false;
                self.folder_detail_content = text_editor::Content::new();
                self.folder_detail_scroll.reset();
                self.resize_folder_window()
            }
            Message::FolderDetailEditorAction(action) => {
                let is_edit = matches!(&action, text_editor::Action::Edit(_));
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.folder_detail_content.perform(action);
                if !is_scroll {
                    let mut cmds = Vec::new();
                    if is_edit {
                        cmds.push(self.resize_folder_window());
                    }
                    let max_h = self.bounds.height.clamp(220.0, DETAIL_MAX_HEIGHT);
                    let new_h =
                        compute_folder_detail_height(&self.folder_detail_content.text(), true, max_h);
                    let fallback_vp = (new_h - 80.0).max(DETAIL_LINE_HEIGHT);
                    cmds.push(Self::ensure_editor_cursor_visible(
                        &self.folder_detail_content,
                        &mut self.folder_detail_scroll,
                        FOLDER_EDIT_SCROLL_ID,
                        DETAIL_WIDTH - 48.0,
                        14.0,
                        DETAIL_LINE_HEIGHT,
                        6.0,
                        fallback_vp,
                    ));
                    return Task::batch(cmds);
                }
                Task::none()
            }
            Message::FolderDetailWheel(delta_px, max_y) => {
                let fid = if self.folder_detail_editing {
                    FOLDER_EDIT_SCROLL_ID
                } else {
                    FOLDER_VIEW_SCROLL_ID
                };
                Self::apply_wheel(
                    &mut self.folder_detail_scroll,
                    &mut self.anim_last_tick,
                    delta_px,
                    max_y,
                    fid,
                )
            }
            Message::FolderDetailScrolled(viewport) => {
                self.folder_detail_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::FolderDetailSubmit => {
                self.commit_folder_detail_edit();
                if let Some(tid) = self.folder_detail_task_id.take() {
                    self.folder_detail_closed_at = Some((Instant::now(), tid));
                }
                self.folder_detail_editing = false;
                self.folder_detail_content = text_editor::Content::new();
                self.folder_detail_scroll.reset();
                self.resize_folder_window()
            }
            Message::OpenTaskContextMenu(tid) => {
                self.open_ctx_menu_at_cursor(ContextTarget::Task(tid))
            }
            Message::OpenFolderContextMenu(fid) => {
                self.open_ctx_menu_at_cursor(ContextTarget::Folder(fid))
            }
            Message::CtxEditTask => {
                let target = self.ctx_menu_target.clone();
                let close_ctx = self.close_ctx_menu();
                if let Some(ContextTarget::Task(tid)) = target {
                    let in_folder = self
                        .folder_window_id
                        .is_some()
                        && self
                            .tasks
                            .iter()
                            .any(|t| t.id == tid && t.folder_id == self.open_folder_id);
                    if in_folder {
                        if let Some(task) = self.tasks.iter().find(|t| t.id == tid) {
                            self.folder_detail_task_id = Some(tid);
                            self.folder_detail_editing = true;
                            self.folder_detail_content = text_editor::Content::with_text(&task.text);
                            self.folder_detail_scroll.reset();
                            return Task::batch([
                                close_ctx,
                                self.resize_folder_window(),
                                operation::focus(WidgetId::new(FOLDER_DETAIL_INPUT_ID)),
                                operation::move_cursor_to_end(WidgetId::new(
                                    FOLDER_DETAIL_INPUT_ID,
                                )),
                            ]);
                        }
                    } else {
                        return Task::batch([close_ctx, self.open_detail_window(tid, true)]);
                    }
                }
                close_ctx
            }
            Message::CtxMoveTaskToProject => {
                let target = self.ctx_menu_target.clone();
                let close_ctx = self.close_ctx_menu();
                if let Some(ContextTarget::Task(tid)) = target {
                    return Task::batch([
                        close_ctx,
                        self.open_project_picker(ProjectPickerMode::MoveTask(tid)),
                    ]);
                }
                close_ctx
            }
            Message::CtxDeleteTask => {
                let target = self.ctx_menu_target.clone();
                let close_ctx = self.close_ctx_menu();
                if let Some(ContextTarget::Task(tid)) = target {
                    return Task::batch([close_ctx, self.update(Message::DeleteTask(tid))]);
                }
                close_ctx
            }
            Message::CtxRenameFolder => {
                let target = self.ctx_menu_target.clone();
                let close_ctx = self.close_ctx_menu();
                if let Some(ContextTarget::Folder(fid)) = target {
                    if let Some(folder) = self.folders.iter().find(|f| f.id == fid) {
                        self.editing_folder_id = Some(fid);
                        self.editing_folder_name = folder.name.clone();
                        return Task::batch([
                            close_ctx,
                            operation::focus(WidgetId::new(FOLDER_RENAME_INPUT_ID)),
                        ]);
                    }
                }
                close_ctx
            }
            Message::CtxDeleteFolder => {
                let target = self.ctx_menu_target.clone();
                let close_ctx = self.close_ctx_menu();
                if let Some(ContextTarget::Folder(fid)) = target {
                    let mut extra_folders = Vec::new();
                    if let Some(pos) = self.folders.iter().position(|f| f.id == fid) {
                        let f = self.folders.remove(pos);
                        extra_folders.push((pos, f));
                    }
                    let task_ids: Vec<String> = self
                        .tasks
                        .iter()
                        .filter(|t| t.folder_id.as_deref() == Some(fid.as_str()))
                        .map(|t| t.id.clone())
                        .collect();
                    let close_folder = if self.open_folder_id.as_deref() == Some(fid.as_str()) {
                        self.close_folder_window(false)
                    } else {
                        Task::none()
                    };
                    let undo_task = self.remove_tasks_with_undo(&task_ids, extra_folders);
                    return Task::batch([close_ctx, close_folder, undo_task]);
                }
                close_ctx
            }
            Message::FolderRenameChanged(val) => {
                self.editing_folder_name = val;
                Task::none()
            }
            Message::FolderRenameSubmit => {
                self.commit_folder_rename();
                Task::none()
            }
            Message::SelectProject(fid_opt) => {
                let mode = self.project_picker_mode.clone();
                let close_picker = self.close_project_picker();
                let mut extra_task = Task::none();
                if let Some(ProjectPickerMode::MoveTask(tid)) = mode {
                    if let Some(task) = self.tasks.iter_mut().find(|t| t.id == tid) {
                        if task.folder_id != fid_opt {
                            task.folder_id = fid_opt;
                            save_tasks(&self.tasks);
                        }
                    }
                    if self.open_folder_id.is_some() {
                        extra_task = self.resize_folder_window();
                    }
                }
                Task::batch([close_picker, extra_task])
            }
            Message::StartNewProjectInPicker => {
                self.picker_creating_new = true;
                self.picker_new_name.clear();
                Task::batch([
                    self.resize_project_picker(),
                    operation::focus(WidgetId::new(PICKER_NEW_INPUT_ID)),
                ])
            }
            Message::NewProjectNameChanged(val) => {
                self.picker_new_name = val;
                Task::none()
            }
            Message::CreateNewProjectInPicker => {
                let trimmed = self.picker_new_name.trim().to_string();
                if trimmed.is_empty() {
                    self.picker_creating_new = false;
                    return Task::none();
                }
                let new_fid = generate_id();
                self.folders.push(FolderItem {
                    id: new_fid.clone(),
                    name: trimmed,
                });
                self.folder_anims.insert(new_fid.clone(), 0.0);
                save_folders(&self.folders);
                self.update(Message::SelectProject(Some(new_fid)))
            }
            Message::ProjectPickerWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.picker_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                PICKER_LIST_SCROLL_ID,
            ),
            Message::ProjectPickerScrolled(viewport) => {
                self.picker_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::ToggleInlineProjectPicker => {
                if self.inline_picker_window_id.is_some()
                    && self.inline_picker_anchor == InlinePickerAnchor::Main
                {
                    return self.close_inline_picker();
                }
                if self
                    .inline_picker_closed_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
                {
                    return Task::none();
                }
                self.inline_picker_anchor = InlinePickerAnchor::Main;
                self.inline_picker_search.clear();
                self.inline_picker_creating_new = false;
                self.inline_picker_new_name.clear();
                self.inline_picker_scroll.reset();
                let (pos, size) = self.inline_picker_rect();
                let slide_dy = -8.0;
                let (win_id, open_task) = window::open(window::Settings {
                    size,
                    position: window::Position::Specific(Point::new(pos.x, pos.y + slide_dy)),
                    visible: false,
                    decorations: false,
                    transparent: true,
                    resizable: false,
                    level: window::Level::AlwaysOnTop,
                    exit_on_close_request: false,
                    platform_specific: window::settings::PlatformSpecific {
                        skip_taskbar: true,
                        undecorated_shadow: false,
                        corner_preference: window::settings::platform::CornerPreference::Round,
                        ..Default::default()
                    },
                    ..Default::default()
                });
                self.inline_picker_window_id = Some(win_id);
                self.start_popup_anim(win_id, pos.x, pos.y, 0.0, slide_dy);
                Task::batch([
                    self.close_menu(),
                    self.close_ctx_menu(),
                    self.close_project_picker(),
                    open_task.discard(),
                    window::gain_focus(win_id),
                    operation::focus(WidgetId::new(INLINE_PICKER_SEARCH_ID)),
                ])
            }
            Message::InlinePickerSearchChanged(val) => {
                self.inline_picker_search = val;
                self.inline_picker_scroll.reset();
                self.resize_inline_picker()
            }
            Message::InlinePickerSelect(fid_opt) => {
                let is_quick_add = self.inline_picker_anchor == InlinePickerAnchor::QuickAdd;
                if is_quick_add {
                    self.quick_add_target_folder_id = fid_opt;
                } else {
                    self.input_target_folder_id = fid_opt;
                }
                let close_task = self.close_inline_picker();
                if is_quick_add {
                    if let Some(qid) = self.quick_add_window_id {
                        return Task::batch([
                            close_task,
                            window::gain_focus(qid),
                            operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)),
                        ]);
                    }
                } else if let Some(main_id) = self.main_window_id {
                    return Task::batch([
                        close_task,
                        window::gain_focus(main_id),
                        operation::focus(WidgetId::new(NEW_TASK_INPUT_ID)),
                    ]);
                }
                close_task
            }
            Message::InlinePickerStartNew => {
                self.inline_picker_creating_new = true;
                self.inline_picker_new_name.clear();
                Task::batch([
                    self.resize_inline_picker(),
                    operation::focus(WidgetId::new(INLINE_PICKER_NEW_INPUT_ID)),
                ])
            }
            Message::InlinePickerNewNameChanged(val) => {
                self.inline_picker_new_name = val;
                Task::none()
            }
            Message::InlinePickerCreateNew => {
                let trimmed = self.inline_picker_new_name.trim().to_string();
                if trimmed.is_empty() {
                    self.inline_picker_creating_new = false;
                    return self.resize_inline_picker();
                }
                let new_fid = generate_id();
                self.folders.push(FolderItem {
                    id: new_fid.clone(),
                    name: trimmed,
                });
                self.folder_anims.insert(new_fid.clone(), 0.0);
                save_folders(&self.folders);
                let is_quick_add = self.inline_picker_anchor == InlinePickerAnchor::QuickAdd;
                if is_quick_add {
                    self.quick_add_target_folder_id = Some(new_fid);
                } else {
                    self.input_target_folder_id = Some(new_fid);
                }
                let close_task = self.close_inline_picker();
                if is_quick_add {
                    if let Some(qid) = self.quick_add_window_id {
                        Task::batch([
                            close_task,
                            window::gain_focus(qid),
                            operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)),
                        ])
                    } else {
                        close_task
                    }
                } else if let Some(main_id) = self.main_window_id {
                    Task::batch([
                        close_task,
                        window::gain_focus(main_id),
                        operation::focus(WidgetId::new(NEW_TASK_INPUT_ID)),
                    ])
                } else {
                    close_task
                }
            }
            Message::InlinePickerWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.inline_picker_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                INLINE_PICKER_SCROLL_ID,
            ),
            Message::InlinePickerScrolled(viewport) => {
                self.inline_picker_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::UndoDelete => {
                self.restore_undo_snapshot();
                Task::batch([self.close_undo_window(), self.resize_folder_window()])
            }
            Message::DragStart(kind, item_id, cursor_pos, grab_offset_y, card_height) => {
                self.commit_editing();
                self.commit_folder_rename();
                self.pending_detail_open = None;
                let close_ctx = self.close_ctx_menu();
                let window_id = match &kind {
                    DragKind::FolderTask(_) => match self.folder_window_id {
                        Some(id) => id,
                        None => return close_ctx,
                    },
                    DragKind::RootTask | DragKind::Folder => match self.main_window_id {
                        Some(id) => id,
                        None => return close_ctx,
                    },
                };

                let (start_idx, n_rem) = match &kind {
                    DragKind::RootTask => {
                        let list: Vec<&str> = self
                            .tasks
                            .iter()
                            .filter(|t| t.folder_id.is_none())
                            .map(|t| t.id.as_str())
                            .collect();
                        let idx = list.iter().position(|&id| id == item_id).unwrap_or(0);
                        (idx, list.len().saturating_sub(1))
                    }
                    DragKind::FolderTask(fid) => {
                        let list: Vec<&str> = self
                            .tasks
                            .iter()
                            .filter(|t| t.folder_id.as_deref() == Some(fid.as_str()))
                            .map(|t| t.id.as_str())
                            .collect();
                        let idx = list.iter().position(|&id| id == item_id).unwrap_or(0);
                        (idx, list.len().saturating_sub(1))
                    }
                    DragKind::Folder => {
                        let idx = self
                            .folders
                            .iter()
                            .position(|f| f.id == item_id)
                            .unwrap_or(0);
                        (idx, self.folders.len().saturating_sub(1))
                    }
                };

                let mut slot_anims = vec![0.0; n_rem + 1];
                if start_idx < slot_anims.len() {
                    slot_anims[start_idx] = 1.0;
                }
                let mut folder_drop_anims = std::collections::HashMap::with_capacity(self.folders.len());
                for f in &self.folders {
                    folder_drop_anims.insert(f.id.clone(), 0.0);
                }

                self.hovered_task_id = None;
                self.hovered_folder_id = None;
                self.drag = Some(DragState {
                    kind,
                    item_id,
                    window_id,
                    cursor_pos,
                    grab_offset_y,
                    card_height,
                    orig_slot: start_idx,
                    moved_from_origin: false,
                    target_slot: Some(start_idx),
                    hover_folder_id: None,
                    slot_anims,
                    folder_drop_anims,
                });
                self.kick_animation();
                close_ctx
            }
            Message::DragMoved(win_id, pos) => {
                if let Some(drag) = &mut self.drag {
                    if drag.window_id == win_id {
                        drag.cursor_pos = pos;
                        self.recompute_drag_target();
                        self.kick_animation();
                    }
                }
                Task::none()
            }
            Message::DragEnd => {
                let Some(drag) = self.drag.take() else {
                    return Task::none();
                };
                match drag.kind {
                    DragKind::RootTask => {
                        if let Some(fid) = drag.hover_folder_id {
                            if move_task_to_folder(&mut self.tasks, &drag.item_id, &fid) {
                                save_tasks(&self.tasks);
                                if self.folder_window_id.is_some()
                                    && self.open_folder_id.as_deref() == Some(fid.as_str())
                                {
                                    self.task_anims.insert(
                                        drag.item_id,
                                        TaskAnimState {
                                            appear: 0.0,
                                            removing: false,
                                            hover: 0.0,
                                        },
                                    );
                                    self.kick_animation();
                                    return self.resize_folder_window();
                                }
                            }
                        } else if let Some(slot) = drag.target_slot {
                            if reorder_tasks_in_scope(&mut self.tasks, None, &drag.item_id, slot) {
                                save_tasks(&self.tasks);
                            }
                        }
                    }
                    DragKind::FolderTask(fid) => {
                        if let Some(slot) = drag.target_slot {
                            if reorder_tasks_in_scope(
                                &mut self.tasks,
                                Some(fid.as_str()),
                                &drag.item_id,
                                slot,
                            ) {
                                save_tasks(&self.tasks);
                            }
                        }
                    }
                    DragKind::Folder => {
                        if let Some(slot) = drag.target_slot {
                            if reorder_folders(&mut self.folders, &drag.item_id, slot) {
                                save_folders(&self.folders);
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::DragCancel => {
                self.drag = None;
                Task::none()
            }
            Message::GlobalHotkeyTriggered(action) => match action {
                HotkeyAction::QuickAdd => {
                    if self.recording_hotkey.is_some() {
                        Task::none()
                    } else {
                        self.open_quick_add_window()
                    }
                }
            },
            Message::HotkeyRegisterStatus(action, ok) => {
                if action == HotkeyAction::QuickAdd {
                    self.hotkey_error = if ok {
                        None
                    } else {
                        Some(String::from("Комбинация занята"))
                    };
                    if self.settings_subpage == SettingsSubpage::Hotkeys {
                        return self.resize_menu_window();
                    }
                }
                Task::none()
            }
            Message::OpenHotkeysSettings => {
                self.settings_subpage = SettingsSubpage::Hotkeys;
                self.hotkey_info_hovered = None;
                self.hotkey_info_hover_since = None;
                self.hotkey_info_anim = 0.0;
                self.hotkeys_scroll.reset();
                self.resize_menu_window()
            }
            Message::CloseHotkeysSettings => {
                if self.recording_hotkey.take().is_some() {
                    if let Some(hm) = &self.hotkey_manager {
                        hm.resume();
                    }
                }
                self.settings_subpage = SettingsSubpage::Main;
                self.hotkey_info_hovered = None;
                self.hotkey_info_hover_since = None;
                self.hotkey_info_anim = 0.0;
                self.hotkeys_scroll.reset();
                self.resize_menu_window()
            }
            Message::StartRecordingHotkey(action) => {
                self.recording_hotkey = Some(action);
                self.hotkey_error = None;
                if let Some(hm) = &self.hotkey_manager {
                    hm.pause();
                }
                self.resize_menu_window()
            }
            Message::HotkeyKeyCaptured(key, physical_key, modifiers) => {
                let Some(action) = self.recording_hotkey else {
                    return Task::none();
                };
                if action != HotkeyAction::QuickAdd {
                    return Task::none();
                }
                let is_clear = modifiers.is_empty()
                    && matches!(
                        key.as_ref(),
                        iced::keyboard::Key::Named(
                            iced::keyboard::key::Named::Backspace
                                | iced::keyboard::key::Named::Delete
                        )
                    );
                if is_clear {
                    self.settings.quick_add_hotkey = None;
                    save_settings(&self.settings);
                    self.recording_hotkey = None;
                    self.hotkey_error = None;
                    if let Some(hm) = &self.hotkey_manager {
                        hm.set_quick_add(None);
                        hm.resume();
                    }
                    return self.resize_menu_window();
                }
                if let Some(binding) = HotkeyBinding::from_iced_key(&key, &physical_key, modifiers)
                {
                    self.settings.quick_add_hotkey = Some(binding);
                    save_settings(&self.settings);
                    self.recording_hotkey = None;
                    self.hotkey_error = None;
                    if let Some(hm) = &self.hotkey_manager {
                        hm.set_quick_add(Some(binding));
                        hm.resume();
                    }
                    return self.resize_menu_window();
                }
                Task::none()
            }
            Message::HotkeyInfoHover(action_opt) => {
                self.hotkey_info_hovered = action_opt;
                self.hotkey_info_hover_since = action_opt.map(|_| Instant::now());
                self.kick_animation();
                Task::none()
            }
            Message::HotkeysWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.hotkeys_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                HOTKEYS_LIST_SCROLL_ID,
            ),
            Message::HotkeysScrolled(viewport) => {
                self.hotkeys_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::QuickAddEditorAction(action) => {
                let is_edit = matches!(&action, text_editor::Action::Edit(_));
                let is_scroll = matches!(&action, text_editor::Action::Scroll { .. });
                self.quick_add_content.perform(action);
                if !is_scroll {
                    let mut cmds = Vec::new();
                    if is_edit {
                        cmds.push(self.resize_quick_add_window());
                    }
                    let avail_w = (QUICK_ADD_WIDTH - 24.0 - 38.0 - 26.0).max(80.0);
                    let fallback_vp = self.quick_add_input_box_height() - 4.0;
                    cmds.push(Self::ensure_editor_cursor_visible(
                        &self.quick_add_content,
                        &mut self.quick_add_scroll,
                        QUICK_ADD_INPUT_SCROLL_ID,
                        avail_w,
                        13.5,
                        18.0,
                        5.0,
                        fallback_vp,
                    ));
                    return Task::batch(cmds);
                }
                Task::none()
            }
            Message::QuickAddWheel(delta_px, max_y) => Self::apply_wheel(
                &mut self.quick_add_scroll,
                &mut self.anim_last_tick,
                delta_px,
                max_y,
                QUICK_ADD_INPUT_SCROLL_ID,
            ),
            Message::QuickAddScrolled(viewport) => {
                self.quick_add_scroll.on_scrolled(viewport);
                Task::none()
            }
            Message::QuickAddSubmit => {
                let trimmed = self.quick_add_content.text().trim().to_string();
                self.quick_add_content = text_editor::Content::new();
                self.quick_add_scroll.reset();
                let mut cmds = vec![self.resize_quick_add_window()];
                if !trimmed.is_empty() {
                    let id = generate_id();
                    let folder_id = self.quick_add_target_folder_id.clone();
                    let matches_open_folder = self.folder_window_id.is_some()
                        && folder_id.is_some()
                        && folder_id == self.open_folder_id;
                    self.tasks.insert(
                        0,
                        TaskItem {
                            id: id.clone(),
                            text: trimmed,
                            completed: false,
                            folder_id,
                        },
                    );
                    self.task_anims.insert(
                        id,
                        TaskAnimState {
                            appear: 0.0,
                            removing: false,
                            hover: 0.0,
                        },
                    );
                    save_tasks(&self.tasks);
                    self.kick_animation();
                    if matches_open_folder {
                        cmds.push(self.resize_folder_window());
                    }
                }
                cmds.push(operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)));
                Task::batch(cmds)
            }
            Message::ToggleQuickAddProjectPicker => {
                if self.inline_picker_window_id.is_some()
                    && self.inline_picker_anchor == InlinePickerAnchor::QuickAdd
                {
                    return self.close_inline_picker();
                }
                if self
                    .inline_picker_closed_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(220))
                {
                    return Task::none();
                }
                self.inline_picker_anchor = InlinePickerAnchor::QuickAdd;
                self.inline_picker_search.clear();
                self.inline_picker_creating_new = false;
                self.inline_picker_new_name.clear();
                self.inline_picker_scroll.reset();
                let (pos, size) = self.inline_picker_rect();
                let slide_dy = -8.0;
                let (win_id, open_task) = window::open(window::Settings {
                    size,
                    position: window::Position::Specific(Point::new(pos.x, pos.y + slide_dy)),
                    visible: false,
                    decorations: false,
                    transparent: true,
                    resizable: false,
                    level: window::Level::AlwaysOnTop,
                    exit_on_close_request: false,
                    platform_specific: window::settings::PlatformSpecific {
                        skip_taskbar: true,
                        undecorated_shadow: false,
                        corner_preference: window::settings::platform::CornerPreference::Round,
                        ..Default::default()
                    },
                    ..Default::default()
                });
                self.inline_picker_window_id = Some(win_id);
                self.start_popup_anim(win_id, pos.x, pos.y, 0.0, slide_dy);
                Task::batch([
                    self.close_menu(),
                    self.close_ctx_menu(),
                    self.close_project_picker(),
                    open_task.discard(),
                    window::gain_focus(win_id),
                    operation::focus(WidgetId::new(INLINE_PICKER_SEARCH_ID)),
                ])
            }
        }
    }

    pub(crate) fn recompute_drag_target(&mut self) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let is_main = !matches!(drag.kind, DragKind::FolderTask(_));
        let Some(vp) = get_drag_viewport(is_main) else {
            return;
        };
        let scroll_y = if is_main {
            self.main_scroll.current_y
        } else {
            self.folder_list_scroll.current_y
        };
        let cursor_content_y = (drag.cursor_pos.y - vp.y) + scroll_y;
        let drag_center_y = cursor_content_y - drag.grab_offset_y + drag.card_height * 0.5;
        let gap = 6.0;
        let cur_slot = drag.target_slot.unwrap_or(drag.orig_slot);
        let slot_span = drag.card_height + gap;

        match &drag.kind {
            DragKind::RootTask => {
                let hdr_projects = get_recorded_height("hdr:projects", 24.0);
                let hdr_tasks = get_recorded_height("hdr:tasks", 32.0);
                let folders_h: f32 = if self.folders.is_empty() {
                    get_recorded_height("empty:projects", 26.0)
                } else {
                    let sum: f32 = self
                        .folders
                        .iter()
                        .map(|f| get_recorded_height(&format!("f:{}", f.id), 36.0))
                        .sum();
                    sum + (self.folders.len().saturating_sub(1) as f32) * gap
                };

                let in_x = drag.cursor_pos.x >= vp.x - 16.0
                    && drag.cursor_pos.x <= vp.x + vp.width + 16.0;
                let hover_folder = if in_x && !self.folders.is_empty() {
                    let f_ids: Vec<String> = self.folders.iter().map(|f| f.id.clone()).collect();
                    let f_hs: Vec<f32> = self
                        .folders
                        .iter()
                        .map(|f| get_recorded_height(&format!("f:{}", f.id), 36.0))
                        .collect();
                    hit_test_folder_drop(hdr_projects, &f_ids, &f_hs, gap, drag_center_y)
                } else {
                    None
                };

                if let Some(fid) = hover_folder {
                    drag.hover_folder_id = Some(fid);
                    drag.target_slot = None;
                } else {
                    drag.hover_folder_id = None;
                    let tasks_start_y = hdr_projects + folders_h + hdr_tasks;
                    let rem_heights: Vec<f32> = self
                        .tasks
                        .iter()
                        .filter(|t| t.folder_id.is_none() && t.id != drag.item_id)
                        .map(|t| get_recorded_height(&format!("t:{}", t.id), 44.0))
                        .collect();
                    drag.target_slot = Some(compute_drop_slot(
                        tasks_start_y,
                        &rem_heights,
                        gap,
                        cur_slot,
                        slot_span,
                        drag_center_y,
                    ));
                }
            }
            DragKind::Folder => {
                drag.hover_folder_id = None;
                let hdr_projects = get_recorded_height("hdr:projects", 24.0);
                let rem_heights: Vec<f32> = self
                    .folders
                    .iter()
                    .filter(|f| f.id != drag.item_id)
                    .map(|f| get_recorded_height(&format!("f:{}", f.id), 36.0))
                    .collect();
                drag.target_slot = Some(compute_drop_slot(
                    hdr_projects,
                    &rem_heights,
                    gap,
                    cur_slot,
                    slot_span,
                    drag_center_y,
                ));
            }
            DragKind::FolderTask(fid) => {
                drag.hover_folder_id = None;
                let rem_heights: Vec<f32> = self
                    .tasks
                    .iter()
                    .filter(|t| {
                        t.folder_id.as_deref() == Some(fid.as_str()) && t.id != drag.item_id
                    })
                    .map(|t| get_recorded_height(&format!("t:{}", t.id), 44.0))
                    .collect();
                drag.target_slot = Some(compute_drop_slot(
                    0.0,
                    &rem_heights,
                    gap,
                    cur_slot,
                    slot_span,
                    drag_center_y,
                ));
            }
        }
        if drag.target_slot != Some(drag.orig_slot) || drag.hover_folder_id.is_some() {
            drag.moved_from_origin = true;
        }
    }
}
