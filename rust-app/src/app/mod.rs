pub(crate) mod update;
pub(crate) mod view;

use iced::widget::operation;
use iced::widget::{scrollable, text_editor, Id as WidgetId};
use iced::{keyboard, mouse, window};
use iced::{Color, Element, Point, Size, Subscription, Task, Theme};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU8;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::constants::*;
use crate::icons::*;
use crate::layout::*;
use crate::models::*;
use crate::storage::*;
use crate::styles;
use crate::updater::{UpdateCheckResult, UpdateState};
use crate::widgets::*;
use crate::win32::glass as win32_glass;
use crate::win32::hotkey::{hotkey_event_stream, HotkeyManager};
use crate::win32::tray::{tray_event_stream, TrayState};

pub(crate) struct App {
    pub(crate) main_window_id: Option<window::Id>,
    pub(crate) main_hwnd: Option<isize>,
    pub(crate) menu_window_id: Option<window::Id>,
    pub(crate) menu_closed_at: Option<Instant>,
    pub(crate) detail_window_id: Option<window::Id>,
    pub(crate) detail_task_id: Option<String>,
    pub(crate) detail_editing: bool,
    pub(crate) detail_content: text_editor::Content,
    pub(crate) detail_closed_at: Option<(Instant, String)>,
    pub(crate) pending_detail_open: Option<(String, Instant)>,
    pub(crate) tasks: Vec<TaskItem>,
    pub(crate) task_anims: HashMap<String, TaskAnimState>,
    pub(crate) hovered_task_id: Option<String>,
    pub(crate) is_input_open: bool,
    pub(crate) pending_input_close: bool,
    pub(crate) input_content: text_editor::Content,
    pub(crate) input_anim: f32,
    pub(crate) anim_last_tick: Option<Instant>,
    pub(crate) main_scroll: SmoothScrollState,
    pub(crate) detail_scroll: SmoothScrollState,
    pub(crate) input_scroll: SmoothScrollState,
    pub(crate) edit_scroll: SmoothScrollState,
    pub(crate) editing_id: Option<String>,
    pub(crate) editing_content: text_editor::Content,
    pub(crate) bounds: WindowBounds,
    pub(crate) settings: AppSettings,
    pub(crate) is_visible: bool,
    pub(crate) always_on_top: bool,
    pub(crate) autostart_enabled: bool,
    pub(crate) tray_state: Option<TrayState>,
    pub(crate) last_tray_check: Instant,
    pub(crate) last_tray_toggle: Option<Instant>,
    pub(crate) folders: Vec<FolderItem>,
    pub(crate) hovered_folder_id: Option<String>,
    pub(crate) folder_anims: HashMap<String, f32>,
    pub(crate) editing_folder_id: Option<String>,
    pub(crate) editing_folder_name: String,
    pub(crate) clear_btn_hovered: bool,
    pub(crate) clear_btn_hover_since: Option<Instant>,
    pub(crate) clear_tooltip_anim: f32,
    pub(crate) input_target_folder_id: Option<String>,
    pub(crate) folder_window_id: Option<window::Id>,
    pub(crate) open_folder_id: Option<String>,
    pub(crate) folder_is_input_open: bool,
    pub(crate) folder_pending_input_close: bool,
    pub(crate) folder_input_content: text_editor::Content,
    pub(crate) folder_input_anim: f32,
    pub(crate) folder_input_scroll: SmoothScrollState,
    pub(crate) folder_list_scroll: SmoothScrollState,
    pub(crate) folder_detail_task_id: Option<String>,
    pub(crate) folder_detail_editing: bool,
    pub(crate) folder_detail_content: text_editor::Content,
    pub(crate) folder_detail_scroll: SmoothScrollState,
    pub(crate) folder_detail_closed_at: Option<(Instant, String)>,
    pub(crate) ctx_menu_window_id: Option<window::Id>,
    pub(crate) ctx_menu_target: Option<ContextTarget>,
    pub(crate) project_picker_window_id: Option<window::Id>,
    pub(crate) project_picker_mode: Option<ProjectPickerMode>,
    pub(crate) picker_creating_new: bool,
    pub(crate) picker_new_name: String,
    pub(crate) picker_scroll: SmoothScrollState,
    pub(crate) undo_toast: Option<UndoSnapshot>,
    pub(crate) undo_window_id: Option<window::Id>,
    pub(crate) folder_closed_at: Option<(Instant, String)>,
    pub(crate) drag: Option<DragState>,
    pub(crate) inline_picker_window_id: Option<window::Id>,
    pub(crate) inline_picker_closed_at: Option<Instant>,
    pub(crate) inline_picker_search: String,
    pub(crate) inline_picker_creating_new: bool,
    pub(crate) inline_picker_new_name: String,
    pub(crate) inline_picker_scroll: SmoothScrollState,
    pub(crate) popup_anims: HashMap<window::Id, PopupAnimState>,
    pub(crate) popup_hwnds: HashMap<window::Id, isize>,
    pub(crate) blur_dirty_commit: bool,
    pub(crate) blur_last_commit: Option<Instant>,
    pub(crate) settings_dirty: bool,
    pub(crate) update_state: UpdateState,
    pub(crate) update_progress: Arc<AtomicU8>,
    pub(crate) progress_anim: f32,
    pub(crate) settings_subpage: SettingsSubpage,
    pub(crate) recording_hotkey: Option<HotkeyAction>,
    pub(crate) hotkey_info_hovered: Option<HotkeyAction>,
    pub(crate) hotkey_info_hover_since: Option<Instant>,
    pub(crate) hotkey_info_anim: f32,
    pub(crate) hotkeys_scroll: SmoothScrollState,
    pub(crate) hotkey_error: Option<String>,
    pub(crate) hotkey_manager: Option<HotkeyManager>,
    pub(crate) quick_add_window_id: Option<window::Id>,
    pub(crate) quick_add_closed_at: Option<Instant>,
    pub(crate) quick_add_content: text_editor::Content,
    pub(crate) quick_add_scroll: SmoothScrollState,
    pub(crate) quick_add_target_folder_id: Option<String>,
    pub(crate) quick_add_origin: Point,
    pub(crate) inline_picker_anchor: InlinePickerAnchor,
}

#[derive(Debug, Clone)]

pub(crate) enum Message {
    WindowOpened(window::Id, Option<Point>, Size),
    WindowHandleReady(window::Id, Option<isize>),
    WindowResized(window::Id, Size),
    WindowMoved(window::Id, Point),
    WindowUnfocused(window::Id),
    WindowClosed(window::Id),
    CloseRequested(window::Id),
    StartDrag,
    DragResize(window::Direction),
    ToggleInput,
    InputEditorAction(text_editor::Action),
    InputWheel(f32, f32),
    InputScrolled(scrollable::Viewport),
    InputSubmit,
    AnimateTick,
    TaskHover(String, bool),
    MainListWheel(f32, f32),
    MainListScrolled(scrollable::Viewport),
    DetailViewWheel(f32, f32),
    DetailViewScrolled(scrollable::Viewport),
    ToggleComplete(String, bool),
    DeleteTask(String),
    TaskSingleClick(String),
    CheckPendingDetail,
    TaskDoubleClick(String, bool),
    EditingEditorAction(text_editor::Action),
    EditWheel(f32, f32),
    EditScrolled(scrollable::Viewport),
    EditingSubmit,
    DetailEditorAction(text_editor::Action),
    DetailSubmit,
    ClickOutsideEdit,
    EscapePressed,
    ClearCompleted,
    OpenOptionsMenu,
    ToggleAlwaysOnTop,
    ToggleAutostart,
    ResetBounds,
    ToggleVisibility,
    DarknessChanged(u8),
    BlurOpacityChanged(u8),
    QuitApp,
    TrayLeftClick,
    TrayDoubleClick,
    DesktopZCheck,
    ClearBtnHover(bool),
    FolderHover(String, bool),
    OpenFolder(String),
    FolderListWheel(f32, f32),
    FolderListScrolled(scrollable::Viewport),
    FolderToggleInput,
    FolderInputEditorAction(text_editor::Action),
    FolderInputWheel(f32, f32),
    FolderInputScrolled(scrollable::Viewport),
    FolderInputSubmit,
    FolderDetailBack,
    FolderDetailEditorAction(text_editor::Action),
    FolderDetailWheel(f32, f32),
    FolderDetailScrolled(scrollable::Viewport),
    FolderDetailSubmit,
    OpenTaskContextMenu(String),
    OpenFolderContextMenu(String),
    CtxEditTask,
    CtxMoveTaskToProject,
    CtxDeleteTask,
    CtxRenameFolder,
    CtxDeleteFolder,
    FolderRenameChanged(String),
    FolderRenameSubmit,
    SelectProject(Option<String>),
    StartNewProjectInPicker,
    NewProjectNameChanged(String),
    CreateNewProjectInPicker,
    ProjectPickerWheel(f32, f32),
    ProjectPickerScrolled(scrollable::Viewport),
    ToggleInlineProjectPicker,
    InlinePickerSearchChanged(String),
    InlinePickerSelect(Option<String>),
    InlinePickerStartNew,
    InlinePickerNewNameChanged(String),
    InlinePickerCreateNew,
    InlinePickerWheel(f32, f32),
    InlinePickerScrolled(scrollable::Viewport),
    UndoDelete,
    DragStart(DragKind, String, Point, f32, f32),
    DragMoved(window::Id, Point),
    DragEnd,
    DragCancel,
    CheckForUpdatesAuto,
    CheckForUpdatesManual,
    UpdateCheckFinished(bool, UpdateCheckResult),
    StartUpdateInstall,
    PollUpdateProgress,
    UpdateDownloadFinished(Result<PathBuf, String>),
    GlobalHotkeyTriggered(HotkeyAction),
    HotkeyRegisterStatus(HotkeyAction, bool),
    OpenHotkeysSettings,
    CloseHotkeysSettings,
    StartRecordingHotkey(HotkeyAction),
    HotkeyKeyCaptured(keyboard::Key, keyboard::key::Physical, keyboard::Modifiers),
    HotkeyInfoHover(Option<HotkeyAction>),
    HotkeysWheel(f32, f32),
    HotkeysScrolled(scrollable::Viewport),
    QuickAddEditorAction(text_editor::Action),
    QuickAddWheel(f32, f32),
    QuickAddScrolled(scrollable::Viewport),
    QuickAddSubmit,
    ToggleQuickAddProjectPicker,
}


impl App {
    pub(crate) fn boot() -> (Self, Task<Message>) {
        let tasks = load_tasks();
        let folders = load_folders();
        let mut task_anims = HashMap::with_capacity(tasks.len());
        for t in &tasks {
            task_anims.insert(t.id.clone(), TaskAnimState::steady());
        }
        let mut folder_anims = HashMap::with_capacity(folders.len());
        for f in &folders {
            folder_anims.insert(f.id.clone(), 0.0);
        }
        let saved_bounds = load_bounds();
        let bounds = saved_bounds.clone().unwrap_or_default();
        let settings = load_settings();
        sync_autostart_path_if_enabled();
        let autostart_enabled = is_autostart_enabled();
        let always_on_top = settings.always_on_top;
        let initial_progress = if tasks.is_empty() {
            0.0
        } else {
            let done = tasks.iter().filter(|t| t.completed).count();
            done as f32 / tasks.len() as f32
        };
        let hotkey_manager = Some(HotkeyManager::start(settings.quick_add_hotkey));

        let initial_position = saved_bounds
            .as_ref()
            .map(|b| window::Position::Specific(Point::new(b.x, b.y)))
            .unwrap_or(window::Position::Centered);

        let (main_id, open_main) = window::open(window::Settings {
            size: Size::new(bounds.width, bounds.height),
            min_size: Some(Size::new(MIN_WIDTH, MIN_HEIGHT)),
            position: initial_position,
            visible: false,
            decorations: false,
            transparent: true,
            resizable: true,
            level: if always_on_top {
                window::Level::AlwaysOnTop
            } else {
                window::Level::Normal
            },
            exit_on_close_request: false,
            icon: load_window_icon(),
            platform_specific: window::settings::PlatformSpecific {
                skip_taskbar: true,
                undecorated_shadow: false,
                corner_preference: window::settings::platform::CornerPreference::Round,
                ..Default::default()
            },
            ..Default::default()
        });

        let app = Self {
            main_window_id: Some(main_id),
            main_hwnd: None,
            menu_window_id: None,
            menu_closed_at: None,
            detail_window_id: None,
            detail_task_id: None,
            detail_editing: false,
            detail_content: text_editor::Content::new(),
            detail_closed_at: None,
            pending_detail_open: None,
            tasks,
            task_anims,
            hovered_task_id: None,
            is_input_open: false,
            pending_input_close: false,
            input_content: text_editor::Content::new(),
            input_anim: 0.0,
            anim_last_tick: None,
            main_scroll: SmoothScrollState::default(),
            detail_scroll: SmoothScrollState::default(),
            input_scroll: SmoothScrollState::default(),
            edit_scroll: SmoothScrollState::default(),
            editing_id: None,
            editing_content: text_editor::Content::new(),
            bounds,
            settings,
            is_visible: true,
            always_on_top,
            autostart_enabled,
            tray_state: TrayState::create(true, autostart_enabled, always_on_top),
            last_tray_check: Instant::now(),
            last_tray_toggle: None,
            folders,
            hovered_folder_id: None,
            folder_anims,
            editing_folder_id: None,
            editing_folder_name: String::new(),
            clear_btn_hovered: false,
            clear_btn_hover_since: None,
            clear_tooltip_anim: 0.0,
            input_target_folder_id: None,
            folder_window_id: None,
            open_folder_id: None,
            folder_is_input_open: false,
            folder_pending_input_close: false,
            folder_input_content: text_editor::Content::new(),
            folder_input_anim: 0.0,
            folder_input_scroll: SmoothScrollState::default(),
            folder_list_scroll: SmoothScrollState::default(),
            folder_detail_task_id: None,
            folder_detail_editing: false,
            folder_detail_content: text_editor::Content::new(),
            folder_detail_scroll: SmoothScrollState::default(),
            folder_detail_closed_at: None,
            ctx_menu_window_id: None,
            ctx_menu_target: None,
            project_picker_window_id: None,
            project_picker_mode: None,
            picker_creating_new: false,
            picker_new_name: String::new(),
            picker_scroll: SmoothScrollState::default(),
            undo_toast: None,
            undo_window_id: None,
            folder_closed_at: None,
            drag: None,
            inline_picker_window_id: None,
            inline_picker_closed_at: None,
            inline_picker_search: String::new(),
            inline_picker_creating_new: false,
            inline_picker_new_name: String::new(),
            inline_picker_scroll: SmoothScrollState::default(),
            popup_anims: HashMap::new(),
            popup_hwnds: HashMap::new(),
            blur_dirty_commit: false,
            blur_last_commit: None,
            settings_dirty: false,
            update_state: UpdateState::Idle,
            update_progress: Arc::new(AtomicU8::new(0)),
            progress_anim: initial_progress,
            settings_subpage: SettingsSubpage::Main,
            recording_hotkey: None,
            hotkey_info_hovered: None,
            hotkey_info_hover_since: None,
            hotkey_info_anim: 0.0,
            hotkeys_scroll: SmoothScrollState::default(),
            hotkey_error: None,
            hotkey_manager,
            quick_add_window_id: None,
            quick_add_closed_at: None,
            quick_add_content: text_editor::Content::new(),
            quick_add_scroll: SmoothScrollState::default(),
            quick_add_target_folder_id: None,
            quick_add_origin: Point::new(0.0, 0.0),
            inline_picker_anchor: InlinePickerAnchor::Main,
        };

        let delayed_check = Task::perform(
            async {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    let _ = tx.send(());
                });
                let _ = rx.await;
            },
            |_| Message::CheckForUpdatesAuto,
        );

        (app, Task::batch([open_main.discard(), delayed_check]))
    }

    pub(crate) fn kick_animation(&mut self) {
        if self.anim_last_tick.is_none() {
            self.anim_last_tick = Some(Instant::now());
        }
    }

    pub(crate) fn apply_wheel(
        scroll: &mut SmoothScrollState,
        anim_last_tick: &mut Option<Instant>,
        delta_px: f32,
        max_y: f32,
        id: &'static str,
    ) -> Task<Message> {
        let was_animating = scroll.animating;
        scroll.on_wheel(delta_px, max_y);
        if scroll.animating {
            if anim_last_tick.is_none() {
                *anim_last_tick = Some(Instant::now());
            }
            if !was_animating {
                return scroll.tick(1.0 / 120.0, id);
            }
        }
        Task::none()
    }

    pub(crate) fn popup_pos_side_with_side(&self, width: f32, height: f32) -> (Point, bool) {
        let (_min_x, _min_y, max_x, _max_y) = win32_glass::get_monitor_work_area(self.main_hwnd);
        let right_candidate = self.bounds.x + self.bounds.width + 6.0;
        let left_candidate = self.bounds.x - width - 6.0;
        let on_right = right_candidate + width <= max_x - 6.0;
        let raw_x = if on_right {
            right_candidate
        } else {
            left_candidate
        };
        let raw_y = self.bounds.y;
        let (px, py) = win32_glass::clamp_popup_pos(self.main_hwnd, raw_x, raw_y, width, height);
        (Point::new(px, py), on_right)
    }

    pub(crate) fn progress_target_ratio(&self) -> f32 {
        let mut total = 0usize;
        let mut completed = 0usize;
        for t in &self.tasks {
            if self.task_anims.get(&t.id).is_some_and(|a| a.removing) {
                continue;
            }
            total += 1;
            if t.completed {
                completed += 1;
            }
        }
        if total == 0 {
            0.0
        } else {
            (completed as f32 / total as f32).clamp(0.0, 1.0)
        }
    }

    pub(crate) fn ensure_editor_cursor_visible(
        content: &text_editor::Content,
        scroll: &mut SmoothScrollState,
        scroll_id: &'static str,
        avail_w: f32,
        font_size: f32,
        line_height_px: f32,
        top_padding: f32,
        fallback_viewport_h: f32,
    ) -> Task<Message> {
        let visible_h = if scroll.viewport_height > 4.0 {
            scroll.viewport_height
        } else {
            fallback_viewport_h
        };
        if visible_h <= 4.0 {
            return Task::none();
        }
        let (cur_top, cur_bot) = measure_cursor_y_range(
            content,
            avail_w,
            font_size,
            line_height_px,
            NUNITO_SEMIBOLD,
            top_padding,
        );
        let max_y = scroll.max_y.max(0.0);
        let mut target = if cur_top < scroll.current_y {
            cur_top.max(0.0)
        } else if cur_bot > scroll.current_y + visible_h {
            (cur_bot - visible_h).max(0.0)
        } else {
            return Task::none();
        };
        if max_y > 0.0 {
            target = target.min(max_y);
        }
        scroll.current_y = target;
        scroll.target_y = target;
        scroll.velocity_y = 0.0;
        scroll.animating = false;
        operation::scroll_to(
            WidgetId::new(scroll_id),
            scrollable::AbsoluteOffset { x: 0.0, y: target },
        )
    }

    pub(crate) fn quick_add_input_box_height(&self) -> f32 {
        let input_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
        let avail_w = (QUICK_ADD_WIDTH - 24.0 - 38.0 - 26.0).max(80.0);
        let text_h = measure_wrapped_text_height_lh(
            &self.quick_add_content.text(),
            avail_w,
            13.5,
            input_lh,
            NUNITO_SEMIBOLD,
        );
        inline_input_box_height(text_h)
    }

    pub(crate) fn menu_target_height(&self) -> f32 {
        match self.settings_subpage {
            SettingsSubpage::Main => MENU_HEIGHT,
            SettingsSubpage::Hotkeys => {
                compute_hotkeys_menu_height(1, self.hotkey_error.is_some())
            }
        }
    }

    pub(crate) fn resize_menu_window(&self) -> Task<Message> {
        if let Some(menu_id) = self.menu_window_id {
            window::resize(menu_id, Size::new(MENU_WIDTH, self.menu_target_height()))
        } else {
            Task::none()
        }
    }

    pub(crate) fn open_quick_add_window(&mut self) -> Task<Message> {
        if self.quick_add_window_id.is_some() {
            return self.close_quick_add_window();
        }
        if self
            .quick_add_closed_at
            .is_some_and(|t| t.elapsed() < Duration::from_millis(180))
        {
            return Task::none();
        }
        let close_inline_picker = if self.inline_picker_anchor == InlinePickerAnchor::QuickAdd {
            self.close_inline_picker()
        } else {
            Task::none()
        };
        let (min_x, min_y, max_x, max_y) = win32_glass::get_cursor_monitor_work_area(self.main_hwnd);
        let w = QUICK_ADD_WIDTH;
        let h = compute_quick_add_window_height(&self.quick_add_content.text());
        let x = (min_x + ((max_x - min_x) - w) * 0.5).round();
        let y = (min_y + (max_y - min_y) * 0.24).round();
        let slide_dy = -8.0;
        let (win_id, open_task) = window::open(window::Settings {
            size: Size::new(w, h),
            position: window::Position::Specific(Point::new(x, y + slide_dy)),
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
        self.quick_add_window_id = Some(win_id);
        self.quick_add_origin = Point::new(x, y);
        self.quick_add_scroll.reset();
        self.start_popup_anim(win_id, x, y, 0.0, slide_dy);
        Task::batch([
            close_inline_picker,
            open_task.discard(),
            window::gain_focus(win_id),
            operation::focus(WidgetId::new(QUICK_ADD_INPUT_ID)),
        ])
    }

    pub(crate) fn close_quick_add_window(&mut self) -> Task<Message> {
        let close_picker = if self.inline_picker_anchor == InlinePickerAnchor::QuickAdd {
            self.close_inline_picker()
        } else {
            Task::none()
        };
        self.quick_add_content = text_editor::Content::new();
        self.quick_add_scroll.reset();
        if let Some(id) = self.quick_add_window_id.take() {
            self.quick_add_closed_at = Some(Instant::now());
            return Task::batch([close_picker, window::close(id)]);
        }
        close_picker
    }

    pub(crate) fn resize_quick_add_window(&self) -> Task<Message> {
        if let Some(win_id) = self.quick_add_window_id {
            let h = compute_quick_add_window_height(&self.quick_add_content.text());
            window::resize(win_id, Size::new(QUICK_ADD_WIDTH, h))
        } else {
            Task::none()
        }
    }

    pub(crate) fn inline_input_current_box_height(&self) -> f32 {
        let input_lh = iced::widget::text::LineHeight::Absolute(iced::Pixels(18.0));
        let avail_w = (self.bounds.width - 28.0 - 38.0 - 26.0).max(80.0);
        let text_h = measure_wrapped_text_height_lh(
            &self.input_content.text(),
            avail_w,
            13.5,
            input_lh,
            NUNITO_SEMIBOLD,
        );
        inline_input_box_height(text_h)
    }

    pub(crate) fn inline_picker_rect(&self) -> (Point, Size) {
        let (raw_x, raw_y, w, avail_below) = if self.inline_picker_anchor == InlinePickerAnchor::QuickAdd {
            let box_h = self.quick_add_input_box_height();
            let x = self.quick_add_origin.x + 12.0;
            let y = self.quick_add_origin.y + 12.0 + box_h + 6.0 + 24.0 + 4.0;
            let width = (QUICK_ADD_WIDTH - 24.0).clamp(200.0, 280.0);
            (x, y, width, 240.0)
        } else {
            let box_h = self.inline_input_current_box_height();
            let x = self.bounds.x + 16.0;
            let y = self.bounds.y + 12.0 + 28.0 + 4.0 + 4.0 + box_h + 4.0 + 24.0 + 4.0;
            let width = (self.bounds.width - 28.0).clamp(200.0, 280.0);
            let avail = (self.bounds.height - (y - self.bounds.y) - 12.0).clamp(136.0, 268.0);
            (x, y, width, avail)
        };
        let filtered_count = filter_folders_by_query(&self.folders, &self.inline_picker_search).len();
        let h = compute_inline_picker_height(
            filtered_count,
            self.inline_picker_creating_new,
            avail_below,
        );
        let (px, py) = win32_glass::clamp_popup_pos(self.main_hwnd, raw_x, raw_y, w, h);
        (Point::new(px, py), Size::new(w, h))
    }

    pub(crate) fn resize_inline_picker(&self) -> Task<Message> {
        if let Some(win_id) = self.inline_picker_window_id {
            let (_, size) = self.inline_picker_rect();
            window::resize(win_id, size)
        } else {
            Task::none()
        }
    }

    pub(crate) fn start_popup_anim(
        &mut self,
        id: window::Id,
        target_x: f32,
        target_y: f32,
        slide_dx: f32,
        slide_dy: f32,
    ) {
        self.popup_anims.insert(
            id,
            PopupAnimState {
                progress: 0.0,
                target_x,
                target_y,
                slide_dx,
                slide_dy,
            },
        );
        self.kick_animation();
    }

    pub(crate) fn flush_dirty_settings(&mut self) {
        if self.settings_dirty {
            save_settings(&self.settings);
            self.settings_dirty = false;
        }
    }

    pub(crate) fn close_menu(&mut self) -> Task<Message> {
        self.flush_dirty_settings();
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
        if let Some(menu_id) = self.menu_window_id.take() {
            self.menu_closed_at = Some(Instant::now());
            return window::close(menu_id);
        }
        Task::none()
    }

    pub(crate) fn close_ctx_menu(&mut self) -> Task<Message> {
        self.ctx_menu_target = None;
        if let Some(id) = self.ctx_menu_window_id.take() {
            return window::close(id);
        }
        Task::none()
    }

    pub(crate) fn close_project_picker(&mut self) -> Task<Message> {
        self.project_picker_mode = None;
        self.picker_creating_new = false;
        self.picker_new_name.clear();
        self.picker_scroll.reset();
        if let Some(id) = self.project_picker_window_id.take() {
            return window::close(id);
        }
        Task::none()
    }

    pub(crate) fn close_inline_picker(&mut self) -> Task<Message> {
        self.inline_picker_search.clear();
        self.inline_picker_creating_new = false;
        self.inline_picker_new_name.clear();
        self.inline_picker_scroll.reset();
        if let Some(id) = self.inline_picker_window_id.take() {
            self.inline_picker_closed_at = Some(Instant::now());
            return window::close(id);
        }
        Task::none()
    }

    pub(crate) fn popup_alpha(&self, id: Option<window::Id>) -> f32 {
        match id {
            Some(win_id) => self
                .popup_anims
                .get(&win_id)
                .map(|a| ease_out_cubic(a.progress))
                .unwrap_or(1.0),
            None => 1.0,
        }
    }

    pub(crate) fn commit_folder_detail_edit(&mut self) {
        if !self.folder_detail_editing {
            return;
        }
        if let Some(task_id) = &self.folder_detail_task_id {
            let trimmed = self.folder_detail_content.text().trim().to_string();
            if !trimmed.is_empty() {
                if let Some(task) = self.tasks.iter_mut().find(|t| t.id == *task_id) {
                    if task.text != trimmed {
                        task.text = trimmed;
                        save_tasks(&self.tasks);
                    }
                }
            }
        }
    }

    pub(crate) fn commit_folder_rename(&mut self) {
        if let Some(fid) = self.editing_folder_id.take() {
            let trimmed = self.editing_folder_name.trim().to_string();
            self.editing_folder_name.clear();
            if !trimmed.is_empty() {
                if let Some(folder) = self.folders.iter_mut().find(|f| f.id == fid) {
                    if folder.name != trimmed {
                        folder.name = trimmed;
                        save_folders(&self.folders);
                    }
                }
            }
        }
    }

    pub(crate) fn close_folder_window(&mut self, save_edit: bool) -> Task<Message> {
        if save_edit {
            self.commit_folder_detail_edit();
        }
        let closed_fid = self.open_folder_id.take();
        self.folder_is_input_open = false;
        self.folder_pending_input_close = false;
        self.folder_input_content = text_editor::Content::new();
        self.folder_input_anim = 0.0;
        self.folder_input_scroll.reset();
        self.folder_list_scroll.reset();
        self.folder_detail_task_id = None;
        self.folder_detail_editing = false;
        self.folder_detail_content = text_editor::Content::new();
        self.folder_detail_scroll.reset();
        if let Some(id) = self.folder_window_id.take() {
            if let Some(fid) = closed_fid {
                self.folder_closed_at = Some((Instant::now(), fid));
            }
            return window::close(id);
        }
        Task::none()
    }

    pub(crate) fn folder_target_height(&self) -> f32 {
        let max_h = self.bounds.height.clamp(220.0, DETAIL_MAX_HEIGHT);
        if let Some(tid) = &self.folder_detail_task_id {
            if self.folder_detail_editing {
                compute_folder_detail_height(&self.folder_detail_content.text(), true, max_h)
            } else {
                let txt = self
                    .tasks
                    .iter()
                    .find(|t| &t.id == tid)
                    .map(|t| t.text.as_str())
                    .unwrap_or("");
                compute_folder_detail_height(txt, false, max_h)
            }
        } else {
            let texts: Vec<&str> = self
                .tasks
                .iter()
                .filter(|t| t.folder_id == self.open_folder_id)
                .map(|t| t.text.as_str())
                .collect();
            compute_folder_window_height(
                &texts,
                self.folder_is_input_open || self.folder_input_anim > 0.0,
                &self.folder_input_content.text(),
                max_h,
            )
        }
    }

    pub(crate) fn resize_folder_window(&self) -> Task<Message> {
        if let Some(win_id) = self.folder_window_id {
            window::resize(win_id, Size::new(DETAIL_WIDTH, self.folder_target_height()))
        } else {
            Task::none()
        }
    }

    pub(crate) fn resize_project_picker(&self) -> Task<Message> {
        if let Some(win_id) = self.project_picker_window_id {
            let h = compute_project_picker_height(self.folders.len(), self.picker_creating_new);
            window::resize(win_id, Size::new(PICKER_WIDTH, h))
        } else {
            Task::none()
        }
    }

    pub(crate) fn open_folder_window(&mut self, folder_id: String) -> Task<Message> {
        if !self.folders.iter().any(|f| f.id == folder_id) {
            return Task::none();
        }
        self.commit_editing();
        self.commit_folder_rename();
        let close_menu = self.close_menu();
        let close_detail = self.close_detail(true);
        let close_ctx = self.close_ctx_menu();
        let close_picker = self.close_project_picker();
        let close_inline_picker = self.close_inline_picker();
        let prev_folder = if self.folder_window_id.is_some() {
            self.close_folder_window(true)
        } else {
            Task::none()
        };

        let max_h = self.bounds.height.clamp(220.0, DETAIL_MAX_HEIGHT);
        let texts: Vec<&str> = self
            .tasks
            .iter()
            .filter(|t| t.folder_id.as_deref() == Some(folder_id.as_str()))
            .map(|t| t.text.as_str())
            .collect();
        let height = compute_folder_window_height(&texts, false, "", max_h);
        let (pos, on_right) = self.popup_pos_side_with_side(DETAIL_WIDTH, height);
        let slide_dx = if on_right { -8.0 } else { 8.0 };
        let (fid_win, open_task) = window::open(window::Settings {
            size: Size::new(DETAIL_WIDTH, height),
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
        self.folder_window_id = Some(fid_win);
        self.start_popup_anim(fid_win, pos.x, pos.y, slide_dx, 0.0);
        self.open_folder_id = Some(folder_id);
        self.folder_is_input_open = false;
        self.folder_pending_input_close = false;
        self.folder_input_content = text_editor::Content::new();
        self.folder_input_anim = 0.0;
        self.folder_list_scroll.reset();
        self.folder_detail_task_id = None;
        self.folder_detail_editing = false;
        self.folder_detail_content = text_editor::Content::new();
        self.folder_detail_scroll.reset();

        Task::batch([
            close_menu,
            close_detail,
            close_ctx,
            close_picker,
            close_inline_picker,
            prev_folder,
            open_task.discard(),
            window::gain_focus(fid_win),
        ])
    }

    pub(crate) fn open_ctx_menu_at_cursor(&mut self, target: ContextTarget) -> Task<Message> {
        self.commit_editing();
        self.commit_folder_rename();
        let close_prev = self.close_ctx_menu();
        let close_menu = self.close_menu();
        let close_picker = self.close_project_picker();
        let close_inline_picker = self.close_inline_picker();
        let (w, h) = match &target {
            ContextTarget::Task(_) => (208.0, 108.0),
            ContextTarget::Folder(_) => (208.0, 76.0),
        };
        let (cx, cy) = win32_glass::get_cursor_logical_pos(self.main_hwnd)
            .unwrap_or((self.bounds.x + 40.0, self.bounds.y + 80.0));
        let (px, py) = win32_glass::clamp_popup_pos(self.main_hwnd, cx, cy, w, h);
        let slide_dy = -8.0;
        let (win_id, open_task) = window::open(window::Settings {
            size: Size::new(w, h),
            position: window::Position::Specific(Point::new(px, py + slide_dy)),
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
        self.ctx_menu_window_id = Some(win_id);
        self.start_popup_anim(win_id, px, py, 0.0, slide_dy);
        self.ctx_menu_target = Some(target);
        Task::batch([
            close_prev,
            close_menu,
            close_picker,
            close_inline_picker,
            open_task.discard(),
            window::gain_focus(win_id),
        ])
    }

    pub(crate) fn open_project_picker(&mut self, mode: ProjectPickerMode) -> Task<Message> {
        let close_prev = self.close_project_picker();
        let close_ctx = self.close_ctx_menu();
        let close_menu = self.close_menu();
        let close_inline_picker = self.close_inline_picker();
        let w = PICKER_WIDTH;
        let h = compute_project_picker_height(self.folders.len(), false);
        let (pos, on_right) = self.popup_pos_side_with_side(w, h);
        let slide_dx = if on_right { -8.0 } else { 8.0 };
        let (win_id, open_task) = window::open(window::Settings {
            size: Size::new(w, h),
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
        self.project_picker_window_id = Some(win_id);
        self.start_popup_anim(win_id, pos.x, pos.y, slide_dx, 0.0);
        self.project_picker_mode = Some(mode);
        self.picker_creating_new = false;
        self.picker_new_name.clear();
        self.picker_scroll.reset();
        Task::batch([
            close_prev,
            close_ctx,
            close_menu,
            close_inline_picker,
            open_task.discard(),
            window::gain_focus(win_id),
        ])
    }

    pub(crate) fn remove_tasks_with_undo(
        &mut self,
        ids: &[String],
        extra_folders: Vec<(usize, FolderItem)>,
    ) -> Task<Message> {
        let mut removed_tasks = Vec::new();
        let mut idx = 0usize;
        let mut kept = Vec::with_capacity(self.tasks.len());
        for t in self.tasks.drain(..) {
            if ids.contains(&t.id) {
                self.task_anims.remove(&t.id);
                removed_tasks.push((idx, t));
            } else {
                kept.push(t);
            }
            idx += 1;
        }
        self.tasks = kept;
        if !removed_tasks.is_empty() {
            save_tasks(&self.tasks);
        }

        let removed_folders = extra_folders;
        if !removed_folders.is_empty() {
            for (_, f) in &removed_folders {
                self.folder_anims.remove(&f.id);
            }
            save_folders(&self.folders);
        }

        let mut undo_task = Task::none();
        if !removed_tasks.is_empty() || !removed_folders.is_empty() {
            self.undo_toast = Some(UndoSnapshot {
                tasks: removed_tasks,
                folders: removed_folders,
                created_at: Instant::now(),
            });
            self.kick_animation();
            undo_task = self.open_or_update_undo_window();
        }

        let close_folder = if let Some(open_fid) = &self.open_folder_id {
            if !self.folders.iter().any(|f| f.id == *open_fid) {
                self.close_folder_window(false)
            } else {
                Task::none()
            }
        } else {
            Task::none()
        };
        Task::batch([undo_task, close_folder])
    }

    pub(crate) fn open_or_update_undo_window(&mut self) -> Task<Message> {
        if self.undo_window_id.is_some() {
            win32_glass::sync_undo_zorder(self.always_on_top);
            return self.sync_undo_window_geometry();
        }
        let (ux, uy, uw, uh) = compute_undo_window_rect(&self.bounds);
        let level = if self.always_on_top {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        };
        let slide_dy = 8.0;
        let (win_id, open_task) = window::open(window::Settings {
            size: Size::new(uw, uh),
            position: window::Position::Specific(Point::new(ux, uy + slide_dy)),
            visible: false,
            decorations: false,
            transparent: true,
            resizable: false,
            level,
            exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific {
                skip_taskbar: true,
                undecorated_shadow: false,
                corner_preference: window::settings::platform::CornerPreference::Round,
                ..Default::default()
            },
            ..Default::default()
        });
        self.undo_window_id = Some(win_id);
        self.start_popup_anim(win_id, ux, uy, 0.0, slide_dy);
        open_task.discard()
    }

    pub(crate) fn sync_undo_window_geometry(&mut self) -> Task<Message> {
        if let Some(uid) = self.undo_window_id {
            let (ux, uy, uw, uh) = compute_undo_window_rect(&self.bounds);
            if let Some(anim) = self.popup_anims.get_mut(&uid) {
                anim.target_x = ux;
                anim.target_y = uy;
            }
            Task::batch([
                window::move_to(uid, Point::new(ux, uy)),
                window::resize(uid, Size::new(uw, uh)),
            ])
        } else {
            Task::none()
        }
    }

    pub(crate) fn close_undo_window(&mut self) -> Task<Message> {
        if let Some(id) = self.undo_window_id.take() {
            return window::close(id);
        }
        Task::none()
    }

    pub(crate) fn restore_undo_snapshot(&mut self) {
        let Some(mut snap) = self.undo_toast.take() else {
            return;
        };
        if !snap.folders.is_empty() {
            snap.folders.sort_by_key(|(idx, _)| *idx);
            for (idx, folder) in snap.folders {
                if !self.folders.iter().any(|f| f.id == folder.id) {
                    self.folder_anims.insert(folder.id.clone(), 0.0);
                    let pos = idx.min(self.folders.len());
                    self.folders.insert(pos, folder);
                }
            }
            save_folders(&self.folders);
        }
        if !snap.tasks.is_empty() {
            snap.tasks.sort_by_key(|(idx, _)| *idx);
            for (idx, task) in snap.tasks {
                if !self.tasks.iter().any(|t| t.id == task.id) {
                    self.task_anims.insert(
                        task.id.clone(),
                        TaskAnimState {
                            appear: 0.0,
                            removing: false,
                            hover: 0.0,
                        },
                    );
                    let pos = idx.min(self.tasks.len());
                    self.tasks.insert(pos, task);
                }
            }
            save_tasks(&self.tasks);
            self.kick_animation();
        }
    }

    pub(crate) fn close_detail(&mut self, save_edit: bool) -> Task<Message> {
        if save_edit {
            self.commit_detail_edit();
        }
        self.detail_scroll.reset();
        if let Some(detail_id) = self.detail_window_id.take() {
            if let Some(task_id) = self.detail_task_id.take() {
                self.detail_closed_at = Some((Instant::now(), task_id));
                self.kick_animation();
            }
            self.detail_editing = false;
            self.detail_content = text_editor::Content::new();
            return window::close(detail_id);
        }
        self.detail_task_id = None;
        self.detail_editing = false;
        self.detail_content = text_editor::Content::new();
        Task::none()
    }

    pub(crate) fn commit_detail_edit(&mut self) {
        if !self.detail_editing {
            return;
        }
        if let Some(task_id) = &self.detail_task_id {
            let trimmed = self.detail_content.text().trim().to_string();
            if !trimmed.is_empty() {
                if let Some(task) = self.tasks.iter_mut().find(|t| t.id == *task_id) {
                    if task.text != trimmed {
                        task.text = trimmed;
                        save_tasks(&self.tasks);
                    }
                }
            }
        }
    }

    pub(crate) fn open_detail_window(&mut self, task_id: String, editing: bool) -> Task<Message> {
        let Some(task) = self.tasks.iter().find(|t| t.id == task_id).cloned() else {
            return Task::none();
        };

        self.commit_editing();
        self.commit_folder_rename();
        self.pending_detail_open = None;
        let close_menu_task = self.close_menu();
        let close_ctx_task = self.close_ctx_menu();
        let close_picker_task = self.close_project_picker();
        let close_inline_picker_task = self.close_inline_picker();
        let close_folder_task = self.close_folder_window(true);
        let close_input_task = if editing {
            self.set_input_open(false)
        } else {
            Task::none()
        };
        let prev_close_task = if self.detail_window_id.is_some() {
            self.close_detail(self.detail_editing)
        } else {
            Task::none()
        };

        let max_h = self.bounds.height.clamp(220.0, DETAIL_MAX_HEIGHT);
        let detail_h = compute_detail_window_height(&task.text, max_h);

        let (pos, on_right) = self.popup_pos_side_with_side(DETAIL_WIDTH, detail_h);
        let slide_dx = if on_right { -8.0 } else { 8.0 };

        let (detail_id, open_task) = window::open(window::Settings {
            size: Size::new(DETAIL_WIDTH, detail_h),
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

        self.detail_window_id = Some(detail_id);
        self.start_popup_anim(detail_id, pos.x, pos.y, slide_dx, 0.0);
        self.detail_task_id = Some(task_id);
        self.detail_editing = editing;
        self.detail_scroll.reset();

        let mut tasks = vec![
            close_menu_task,
            close_ctx_task,
            close_picker_task,
            close_inline_picker_task,
            close_folder_task,
            close_input_task,
            prev_close_task,
            open_task.discard(),
        ];
        if editing {
            self.detail_content = text_editor::Content::with_text(&task.text);
            tasks.push(window::gain_focus(detail_id));
            tasks.push(operation::focus(WidgetId::new(DETAIL_TASK_INPUT_ID)));
            tasks.push(operation::move_cursor_to_end(WidgetId::new(DETAIL_TASK_INPUT_ID)));
        } else {
            self.detail_content = text_editor::Content::new();
            tasks.push(window::gain_focus(detail_id));
        }
        Task::batch(tasks)
    }

    pub(crate) fn ensure_tray(&mut self) {
        if self.tray_state.is_none() {
            self.tray_state = TrayState::create(
                self.is_visible,
                self.autostart_enabled,
                self.always_on_top,
            );
            self.last_tray_check = Instant::now();
        }
    }

    pub(crate) fn sync_menus(&self) {
        if let Some(tray) = &self.tray_state {
            tray.sync_all(self.is_visible, self.always_on_top, self.autostart_enabled);
        }
    }

    pub(crate) fn commit_editing(&mut self) {
        if let Some(edit_id) = self.editing_id.take() {
            let trimmed = self.editing_content.text().trim().to_string();
            if !trimmed.is_empty() {
                if let Some(task) = self.tasks.iter_mut().find(|t| t.id == edit_id) {
                    if task.text != trimmed {
                        task.text = trimmed;
                        save_tasks(&self.tasks);
                    }
                }
            }
            self.editing_content = text_editor::Content::new();
            self.edit_scroll.reset();
        }
    }

    pub(crate) fn set_input_open(&mut self, open: bool) -> Task<Message> {
        self.pending_input_close = false;
        if self.is_input_open == open {
            return Task::none();
        }
        self.is_input_open = open;
        self.kick_animation();
        self.input_scroll.reset();
        if open {
            self.commit_editing();
            operation::focus(WidgetId::new(NEW_TASK_INPUT_ID))
        } else {
            self.input_content = text_editor::Content::new();
            self.input_target_folder_id = None;
            self.close_inline_picker()
        }
    }

    pub(crate) fn set_folder_input_open(&mut self, open: bool) -> Task<Message> {
        self.folder_pending_input_close = false;
        if self.folder_is_input_open == open {
            return Task::none();
        }
        self.folder_is_input_open = open;
        self.kick_animation();
        self.folder_input_scroll.reset();
        if open {
            Task::batch([
                self.resize_folder_window(),
                operation::focus(WidgetId::new(FOLDER_TASK_INPUT_ID)),
            ])
        } else {
            self.folder_input_content = text_editor::Content::new();
            Task::none()
        }
    }

    pub(crate) fn start_editing_task(&mut self, id: String) -> Task<Message> {
        self.commit_editing();
        if let Some(task) = self.tasks.iter().find(|t| t.id == id) {
            self.editing_id = Some(id);
            self.editing_content = text_editor::Content::with_text(&task.text);
            self.edit_scroll.reset();
            let close_input_task = self.set_input_open(false);
            return Task::batch([
                close_input_task,
                operation::focus(WidgetId::new(EDIT_TASK_INPUT_ID)),
                operation::move_cursor_to_end(WidgetId::new(EDIT_TASK_INPUT_ID)),
            ]);
        }
        Task::none()
    }

    pub(crate) fn set_visibility(&mut self, visible: bool) -> Task<Message> {
        self.commit_editing();
        self.commit_folder_rename();
        self.last_tray_toggle = Some(Instant::now());
        let close_menu_task = self.close_menu();
        let close_ctx_task = self.close_ctx_menu();
        let close_picker_task = self.close_project_picker();
        let close_inline_picker_task = self.close_inline_picker();
        let (close_detail_task, close_folder_task, close_undo_task) = if !visible {
            self.hovered_task_id = None;
            self.hovered_folder_id = None;
            self.undo_toast = None;
            (
                self.close_detail(true),
                self.close_folder_window(true),
                self.close_undo_window(),
            )
        } else {
            (Task::none(), Task::none(), Task::none())
        };
        self.is_visible = visible;
        win32_glass::set_allow_main_hide(!visible);
        self.sync_menus();
        if let Some(id) = self.main_window_id {
            if visible {
                let blur_opacity = self.settings.blur_opacity;
                let reapply_acrylic = window::run(id, move |win| {
                    if let Ok(handle) = win.window_handle() {
                        if let window::raw_window_handle::RawWindowHandle::Win32(h) =
                            handle.as_raw()
                        {
                            let hwnd = h.hwnd.get();
                            win32_glass::refresh_desktop_backdrop(false);
                            win32_glass::apply_acrylic(hwnd, blur_opacity);
                        }
                    }
                })
                .discard();

                let level = if self.always_on_top {
                    window::Level::AlwaysOnTop
                } else {
                    window::Level::Normal
                };

                let tasks = vec![
                    close_menu_task,
                    close_ctx_task,
                    close_picker_task,
                    close_inline_picker_task,
                    close_detail_task,
                    close_folder_task,
                    close_undo_task,
                    window::set_mode(id, window::Mode::Windowed),
                    window::set_level(id, level),
                    window::gain_focus(id),
                    reapply_acrylic,
                ];
                return Task::batch(tasks);
            } else {
                return Task::batch([
                    close_menu_task,
                    close_ctx_task,
                    close_picker_task,
                    close_inline_picker_task,
                    close_detail_task,
                    close_folder_task,
                    close_undo_task,
                    window::set_mode(id, window::Mode::Hidden),
                ]);
            }
        }
        Task::batch([
            close_menu_task,
            close_ctx_task,
            close_picker_task,
            close_inline_picker_task,
            close_detail_task,
            close_folder_task,
            close_undo_task,
        ])
    }

}

impl App {
    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let app_events = iced::event::listen_with(|event, status, id| match event {
            iced::Event::Window(window::Event::Opened { position, size }) => {
                Some(Message::WindowOpened(id, position, size))
            }
            iced::Event::Window(window::Event::Resized(size)) => {
                Some(Message::WindowResized(id, size))
            }
            iced::Event::Window(window::Event::Moved(point)) => {
                Some(Message::WindowMoved(id, point))
            }
            iced::Event::Window(window::Event::Unfocused) => Some(Message::WindowUnfocused(id)),
            iced::Event::Window(window::Event::Closed) => Some(Message::WindowClosed(id)),
            iced::Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested(id)),
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) => Some(Message::EscapePressed),
            iced::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left | mouse::Button::Right,
            )) if status == iced::event::Status::Ignored => Some(Message::ClickOutsideEdit),
            _ => None,
        });

        let drag_events = if self.drag.is_some() {
            Some(iced::event::listen_with(|event, _status, id| match event {
                iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                    Some(Message::DragMoved(id, position))
                }
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::DragEnd)
                }
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                    Some(Message::DragCancel)
                }
                _ => None,
            }))
        } else {
            None
        };

        let tray_events = Subscription::run(tray_event_stream);
        let hotkey_events = Subscription::run(hotkey_event_stream);

        let hotkey_record_events = if self.recording_hotkey.is_some() {
            Some(iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) if !matches!(
                    key.as_ref(),
                    keyboard::Key::Named(keyboard::key::Named::Escape)
                ) =>
                {
                    Some(Message::HotkeyKeyCaptured(key, physical_key, modifiers))
                }
                _ => None,
            }))
        } else {
            None
        };

        let input_animating = (self.is_input_open && self.input_anim < 1.0)
            || (!self.is_input_open && self.input_anim > 0.0);
        let folder_input_animating = (self.folder_is_input_open && self.folder_input_anim < 1.0)
            || (!self.folder_is_input_open && self.folder_input_anim > 0.0);
        let tasks_animating = self.tasks.iter().any(|t| {
            let anim = self
                .task_anims
                .get(&t.id)
                .copied()
                .unwrap_or_else(TaskAnimState::steady);
            let appear_target = if anim.removing { 0.0 } else { 1.0 };
            let is_hovered = self.hovered_task_id.as_deref() == Some(t.id.as_str());
            let is_detail_open = self.detail_window_id.is_some()
                && self.detail_task_id.as_deref() == Some(t.id.as_str());
            let hover_target = if is_hovered || is_detail_open { 1.0 } else { 0.0 };
            (anim.appear - appear_target).abs() > 0.001
                || (anim.hover - hover_target).abs() > 0.001
        });
        let folders_animating = self.folders.iter().any(|f| {
            let h = self.folder_anims.get(&f.id).copied().unwrap_or(0.0);
            let target = if self.hovered_folder_id.as_deref() == Some(f.id.as_str())
                || (self.folder_window_id.is_some()
                    && self.open_folder_id.as_deref() == Some(f.id.as_str()))
            {
                1.0
            } else {
                0.0
            };
            (h - target).abs() > 0.001
        });
        let progress_animating = (self.progress_anim - self.progress_target_ratio()).abs() > 0.0005;
        let clear_tooltip_animating = (self.clear_btn_hovered && self.clear_tooltip_anim < 1.0)
            || (!self.clear_btn_hovered && self.clear_tooltip_anim > 0.001);
        let hotkey_info_animating = (self.hotkey_info_hovered.is_some()
            && self.hotkey_info_anim < 1.0)
            || (self.hotkey_info_hovered.is_none() && self.hotkey_info_anim > 0.001);
        let animating = input_animating
            || folder_input_animating
            || tasks_animating
            || folders_animating
            || progress_animating
            || clear_tooltip_animating
            || hotkey_info_animating
            || self.undo_toast.is_some()
            || self.main_scroll.animating
            || self.detail_scroll.animating
            || self.input_scroll.animating
            || self.edit_scroll.animating
            || self.quick_add_scroll.animating
            || self.folder_list_scroll.animating
            || self.folder_input_scroll.animating
            || self.folder_detail_scroll.animating
            || self.picker_scroll.animating
            || self.inline_picker_scroll.animating
            || self.hotkeys_scroll.animating
            || self.pending_input_close
            || self.folder_pending_input_close
            || self.drag.is_some()
            || self.blur_dirty_commit
            || self.popup_anims.values().any(|a| a.progress < 1.0);

        let mut subs = vec![app_events, tray_events, hotkey_events];
        if let Some(he) = hotkey_record_events {
            subs.push(he);
        }
        if let Some(de) = drag_events {
            subs.push(de);
        }
        if self.is_visible || self.tray_state.is_none() {
            subs.push(
                iced::time::every(Duration::from_millis(1000)).map(|_| Message::DesktopZCheck),
            );
        }
        if animating {
            subs.push(iced::time::every(Duration::from_millis(8)).map(|_| Message::AnimateTick));
        }
        if self.pending_detail_open.is_some() {
            subs.push(
                iced::time::every(Duration::from_millis(30)).map(|_| Message::CheckPendingDetail),
            );
        }
        subs.push(
            iced::time::every(Duration::from_secs(UPDATE_CHECK_INTERVAL_SECS))
                .map(|_| Message::CheckForUpdatesAuto),
        );
        if matches!(self.update_state, UpdateState::Downloading { .. }) {
            subs.push(
                iced::time::every(Duration::from_millis(100)).map(|_| Message::PollUpdateProgress),
            );
        }
        Subscription::batch(subs)
    }

    pub(crate) fn title(&self, id: window::Id) -> String {
        if Some(id) == self.detail_window_id {
            if self.detail_editing {
                String::from("Редактирование")
            } else {
                String::from("Просмотр")
            }
        } else if Some(id) == self.menu_window_id {
            String::from("Настройки")
        } else if Some(id) == self.folder_window_id {
            self.open_folder_id
                .as_ref()
                .and_then(|fid| self.folders.iter().find(|f| &f.id == fid))
                .map(|f| f.name.clone())
                .unwrap_or_else(|| String::from("Проект"))
        } else if Some(id) == self.ctx_menu_window_id {
            String::from("Действия")
        } else if Some(id) == self.project_picker_window_id {
            String::from("Проекты")
        } else if Some(id) == self.inline_picker_window_id {
            String::from("Выбор проекта")
        } else if Some(id) == self.undo_window_id {
            String::from("Отмена")
        } else if Some(id) == self.quick_add_window_id {
            String::from("Быстрая задача")
        } else {
            String::from("Задачи")
        }
    }

    pub(crate) fn theme(&self, _id: window::Id) -> Theme {
        Theme::Dark
    }

    pub(crate) fn style(&self, _theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: styles::TEXT_PRIMARY,
        }
    }

    pub(crate) fn view(&self, id: window::Id) -> Element<'_, Message> {
        if Some(id) == self.detail_window_id {
            return self.view_detail_window();
        }
        if Some(id) == self.menu_window_id {
            return self.view_context_menu();
        }
        if Some(id) == self.folder_window_id {
            return self.view_folder_window();
        }
        if Some(id) == self.ctx_menu_window_id {
            return self.view_item_context_menu();
        }
        if Some(id) == self.project_picker_window_id {
            return self.view_project_picker();
        }
        if Some(id) == self.inline_picker_window_id {
            return self.view_inline_project_picker_window();
        }
        if Some(id) == self.undo_window_id {
            return self.view_undo_window();
        }
        if Some(id) == self.quick_add_window_id {
            return self.view_quick_add_window();
        }
        self.view_main_window()
    }

}
