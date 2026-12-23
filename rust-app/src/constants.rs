use iced::Font;

pub(crate) const DEFAULT_X: f32 = 1599.0;
pub(crate) const DEFAULT_Y: f32 = 1.0;
pub(crate) const DEFAULT_WIDTH: f32 = 320.0;
pub(crate) const DEFAULT_HEIGHT: f32 = 406.0;
pub(crate) const MIN_WIDTH: f32 = 280.0;
pub(crate) const MIN_HEIGHT: f32 = 260.0;
pub(crate) const MENU_WIDTH: f32 = 260.0;
pub(crate) const MENU_HEIGHT: f32 = 264.0;
pub(crate) const HOTKEYS_MIN_HEIGHT: f32 = 84.0;
pub(crate) const HOTKEYS_MAX_HEIGHT: f32 = 264.0;
pub(crate) const TOOLTIP_DELAY_MS: u64 = 400;
pub(crate) const QUICK_ADD_WIDTH: f32 = 360.0;
pub(crate) const SEPARATOR_HEIGHT: f32 = 2.0;
pub(crate) const DETAIL_WIDTH: f32 = 300.0;
pub(crate) const DETAIL_MIN_HEIGHT: f32 = 96.0;
pub(crate) const DETAIL_MAX_HEIGHT: f32 = 360.0;
pub(crate) const DETAIL_LINE_HEIGHT: f32 = 20.0;
pub(crate) const DETAIL_OPEN_DELAY_MS: u64 = 230;
pub(crate) const PICKER_WIDTH: f32 = 220.0;
pub(crate) const PICKER_MIN_HEIGHT: f32 = 104.0;
pub(crate) const PICKER_MAX_HEIGHT: f32 = 280.0;
pub(crate) const FOLDER_MIN_HEIGHT: f32 = 96.0;
pub(crate) const UNDO_HEIGHT: f32 = 44.0;

pub(crate) const NEW_TASK_INPUT_ID: &str = "new-task-input";
pub(crate) const EDIT_TASK_INPUT_ID: &str = "edit-task-input";
pub(crate) const DETAIL_TASK_INPUT_ID: &str = "detail-task-input";
pub(crate) const MAIN_LIST_SCROLL_ID: &str = "main-list-scroll";
pub(crate) const DETAIL_VIEW_SCROLL_ID: &str = "detail-view-scroll";
pub(crate) const DETAIL_EDIT_SCROLL_ID: &str = "detail-edit-scroll";
pub(crate) const INPUT_SCROLL_ID: &str = "input-scroll";
pub(crate) const EDIT_INLINE_SCROLL_ID: &str = "edit-inline-scroll";
pub(crate) const FOLDER_LIST_SCROLL_ID: &str = "folder-list-scroll";
pub(crate) const FOLDER_INPUT_SCROLL_ID: &str = "folder-input-scroll";
pub(crate) const FOLDER_VIEW_SCROLL_ID: &str = "folder-view-scroll";
pub(crate) const FOLDER_EDIT_SCROLL_ID: &str = "folder-edit-scroll";
pub(crate) const FOLDER_TASK_INPUT_ID: &str = "folder-task-input";
pub(crate) const FOLDER_DETAIL_INPUT_ID: &str = "folder-detail-input";
pub(crate) const FOLDER_RENAME_INPUT_ID: &str = "folder-rename-input";
pub(crate) const PICKER_NEW_INPUT_ID: &str = "picker-new-input";
pub(crate) const PICKER_LIST_SCROLL_ID: &str = "picker-list-scroll";
pub(crate) const INLINE_PICKER_SEARCH_ID: &str = "inline-picker-search";
pub(crate) const INLINE_PICKER_NEW_INPUT_ID: &str = "inline-picker-new-input";
pub(crate) const INLINE_PICKER_SCROLL_ID: &str = "inline-picker-scroll";
pub(crate) const QUICK_ADD_INPUT_ID: &str = "quick-add-input";
pub(crate) const QUICK_ADD_INPUT_SCROLL_ID: &str = "quick-add-input-scroll";
pub(crate) const HOTKEYS_LIST_SCROLL_ID: &str = "hotkeys-list-scroll";

pub(crate) const APP_NAME: &str = "LiquidTodoWidget";
pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const GITHUB_REPO: &str = "moonblxde/liquid-glass-todo-widget";
pub(crate) const UPDATE_ASSET_NAME: &str = "liquid-todo-widget.exe";
pub(crate) const UPDATE_CHECK_INTERVAL_SECS: u64 = 6 * 3600;
pub(crate) const STORAGE_DIR_NAME: &str = "liquid-todo-widget";

pub(crate) const NUNITO_FONT: Font = Font::with_name("Nunito");
pub(crate) const NUNITO_EXTRABOLD: Font = Font {
    weight: iced::font::Weight::ExtraBold,
    ..NUNITO_FONT
};
pub(crate) const NUNITO_BOLD: Font = Font {
    weight: iced::font::Weight::Bold,
    ..NUNITO_FONT
};
pub(crate) const NUNITO_SEMIBOLD: Font = Font {
    weight: iced::font::Weight::Semibold,
    ..NUNITO_FONT
};

pub(crate) const UNDO_DURATION_SECS: f32 = 5.0;

