use std::collections::VecDeque;
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering}, mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::app::Message;

#[derive(Default)]
pub(crate) struct TrayUiBus {
    sender: Option<iced::futures::channel::mpsc::Sender<Message>>,
    pending: VecDeque<Message>,
}

pub(crate) static TRAY_UI_BUS: OnceLock<Mutex<TrayUiBus>> = OnceLock::new();

pub(crate) fn tray_ui_bus() -> &'static Mutex<TrayUiBus> {
    TRAY_UI_BUS.get_or_init(|| Mutex::new(TrayUiBus::default()))
}

pub(crate) fn install_tray_ui_sender(mut sender: iced::futures::channel::mpsc::Sender<Message>) {
    if let Ok(mut bus) = tray_ui_bus().lock() {
        while let Some(msg) = bus.pending.pop_front() {
            let _ = sender.try_send(msg);
        }
        bus.sender = Some(sender);
    }
}

pub(crate) fn emit_tray_ui_event(msg: Message) {
    if let Ok(mut bus) = tray_ui_bus().lock() {
        if let Some(sender) = bus.sender.as_mut() {
            if sender.try_send(msg.clone()).is_ok() {
                return;
            }
        }
        bus.pending.push_back(msg);
    }
}

pub(crate) fn tray_event_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(32, move |sender| async move {
        install_tray_ui_sender(sender);
        std::future::pending::<()>().await;
    })
}



use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuItem, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, KillTimer, LoadImageW, ModifyMenuW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, TrackPopupMenuEx, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT,
    GWLP_USERDATA, HICON, HMENU, IMAGE_ICON, LR_DEFAULTCOLOR, MF_BYCOMMAND, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SM_CXSMICON, SM_CYSMICON, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, WM_APP, WM_CLOSE, WM_CREATE, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

pub const TRAY_WINDOW_CLASS: PCWSTR = w!("LiquidTodoTrayWindow");
const WM_APP_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_APP_TRAY_SYNC: u32 = WM_APP + 2;
const TRAY_ICON_UID: u32 = 1;
const TRAY_RETRY_TIMER_ID: usize = 1;
const MAX_TRAY_RETRIES: u32 = 30;

const IDM_TOGGLE: u32 = 1001;
const IDM_PIN: u32 = 1002;
const IDM_AUTOSTART: u32 = 1003;
const IDM_RESET: u32 = 1004;
const IDM_QUIT: u32 = 1005;

#[derive(Clone, Copy)]
pub struct TrayMenuSyncState {
    pub visible: bool,
    pub always_on_top: bool,
    pub autostart: bool,
}

struct TrayWindowData {
    hwnd: HWND,
    hmenu: HMENU,
    hicon: HICON,
    taskbar_created_msg: u32,
    retry_count: u32,
    sync_state: Arc<Mutex<TrayMenuSyncState>>,
    registered: Arc<AtomicBool>,
    last_error: Arc<AtomicU32>,
}

fn encode_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn load_tray_hicon() -> Option<HICON> {
    if let Ok(hmod) = GetModuleHandleW(None) {
        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);
        if let Ok(handle) = LoadImageW(
            Some(hmod.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            cx,
            cy,
            LR_DEFAULTCOLOR,
        ) {
            if !handle.0.is_null() {
                return Some(HICON(handle.0));
            }
        }
    }

    let w = 32usize;
    let h = 32usize;
    let img = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .ok()?
        .resize_exact(w as u32, h as u32, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    let mut bgra = img.into_raw();
    let row_bytes = (w + 15) / 16 * 2;
    let mut and_mask = vec![0u8; row_bytes * h];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let a = bgra[idx + 3];
            bgra.swap(idx, idx + 2);
            if a < 16 {
                and_mask[y * row_bytes + (x / 8)] |= 0x80u8 >> (x % 8);
            }
        }
    }
    CreateIcon(
        None,
        w as i32,
        h as i32,
        1,
        32,
        and_mask.as_ptr(),
        bgra.as_ptr(),
    )
    .ok()
}

fn build_notify_icon_data(hwnd: HWND, hicon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY_CALLBACK,
        hIcon: hicon,
        ..Default::default()
    };
    let wide = encode_wide_null(tooltip);
    let len = wide.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&wide[..len]);
    if len > 0 {
        nid.szTip[nid.szTip.len() - 1] = 0;
    }
    nid
}

unsafe fn sync_menu_items(data: &TrayWindowData) {
    if data.hmenu.0.is_null() {
        return;
    }
    let state = *data.sync_state.lock().unwrap_or_else(|e| e.into_inner());
    let toggle_label = encode_wide_null(if state.visible {
        "Скрыть виджет"
    } else {
        "Показать виджет"
    });
    let _ = ModifyMenuW(
        data.hmenu,
        IDM_TOGGLE,
        MF_BYCOMMAND | MF_STRING,
        IDM_TOGGLE as usize,
        PCWSTR(toggle_label.as_ptr()),
    );
    let _ = CheckMenuItem(
        data.hmenu,
        IDM_PIN,
        (MF_BYCOMMAND
            | if state.always_on_top {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            })
        .0,
    );
    let _ = CheckMenuItem(
        data.hmenu,
        IDM_AUTOSTART,
        (MF_BYCOMMAND
            | if state.autostart {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            })
        .0,
    );
}

unsafe fn try_register_tray_icon(data: &mut TrayWindowData) -> bool {
    let nid = build_notify_icon_data(data.hwnd, data.hicon, "Задачи (To-Do Widget)");
    if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        data.registered.store(true, Ordering::Release);
        data.last_error.store(0, Ordering::Release);
        data.retry_count = 0;
        let _ = KillTimer(Some(data.hwnd), TRAY_RETRY_TIMER_ID);
        true
    } else {
        let err = GetLastError().0;
        data.registered.store(false, Ordering::Release);
        data.last_error.store(err, Ordering::Release);
        if data.retry_count < MAX_TRAY_RETRIES {
            data.retry_count += 1;
            let _ = SetTimer(Some(data.hwnd), TRAY_RETRY_TIMER_ID, 500, None);
        } else {
            let _ = KillTimer(Some(data.hwnd), TRAY_RETRY_TIMER_ID);
        }
        false
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        let ptr = cs.lpCreateParams as *mut TrayWindowData;
        if !ptr.is_null() {
            (*ptr).hwnd = hwnd;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayWindowData;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let data = &mut *ptr;

    if data.taskbar_created_msg != 0 && msg == data.taskbar_created_msg {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_UID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        data.retry_count = 0;
        let _ = try_register_tray_icon(data);
        return LRESULT(0);
    }

    match msg {
        WM_CREATE => {
            if let Ok(hmenu) = CreatePopupMenu() {
                let toggle = encode_wide_null("Скрыть виджет");
                let pin = encode_wide_null("Поверх всех окон");
                let auto = encode_wide_null("Автозапуск при старте Windows");
                let reset = encode_wide_null("Сбросить размер и позицию");
                let quit = encode_wide_null("Выход");
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    IDM_TOGGLE as usize,
                    PCWSTR(toggle.as_ptr()),
                );
                let _ =
                    AppendMenuW(hmenu, MF_STRING, IDM_PIN as usize, PCWSTR(pin.as_ptr()));
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    IDM_AUTOSTART as usize,
                    PCWSTR(auto.as_ptr()),
                );
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    IDM_RESET as usize,
                    PCWSTR(reset.as_ptr()),
                );
                let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    IDM_QUIT as usize,
                    PCWSTR(quit.as_ptr()),
                );
                data.hmenu = hmenu;
                sync_menu_items(data);
            }
            let _ = try_register_tray_icon(data);
            LRESULT(0)
        }
        WM_APP_TRAY_SYNC => {
            sync_menu_items(data);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TRAY_RETRY_TIMER_ID => {
            let _ = try_register_tray_icon(data);
            LRESULT(0)
        }
        WM_APP_TRAY_CALLBACK => {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            match mouse_msg {
                WM_LBUTTONUP => emit_tray_ui_event(Message::TrayLeftClick),
                WM_LBUTTONDBLCLK => emit_tray_ui_event(Message::TrayDoubleClick),
                WM_RBUTTONUP => {
                    sync_menu_items(data);
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt).is_ok() && !data.hmenu.0.is_null() {
                        let _ = SetForegroundWindow(hwnd);
                        let flags =
                            (TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RETURNCMD | TPM_NONOTIFY)
                                .0;
                        let cmd = TrackPopupMenuEx(data.hmenu, flags, pt.x, pt.y, hwnd, None);
                        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                        match cmd.0 as u32 {
                            IDM_TOGGLE => emit_tray_ui_event(Message::ToggleVisibility),
                            IDM_PIN => emit_tray_ui_event(Message::ToggleAlwaysOnTop),
                            IDM_AUTOSTART => emit_tray_ui_event(Message::ToggleAutostart),
                            IDM_RESET => emit_tray_ui_event(Message::ResetBounds),
                            IDM_QUIT => emit_tray_ui_event(Message::QuitApp),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TRAY_RETRY_TIMER_ID);
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_ICON_UID,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            data.registered.store(false, Ordering::Release);
            if !data.hmenu.0.is_null() {
                let _ = DestroyMenu(data.hmenu);
                data.hmenu = HMENU::default();
            }
            if !data.hicon.0.is_null() {
                let _ = DestroyIcon(data.hicon);
                data.hicon = HICON::default();
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct TrayState {
    hwnd_val: isize,
    sync_state: Arc<Mutex<TrayMenuSyncState>>,
    registered: Arc<AtomicBool>,
    #[allow(dead_code)]
    last_error: Arc<AtomicU32>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl TrayState {
    pub fn create(visible: bool, autostart: bool, always_on_top: bool) -> Option<Self> {
        let sync_state = Arc::new(Mutex::new(TrayMenuSyncState {
            visible,
            always_on_top,
            autostart,
        }));
        let registered = Arc::new(AtomicBool::new(false));
        let last_error = Arc::new(AtomicU32::new(0));

        let sync_for_thread = Arc::clone(&sync_state);
        let reg_for_thread = Arc::clone(&registered);
        let err_for_thread = Arc::clone(&last_error);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<isize, ()>>(1);

        let join = std::thread::Builder::new()
            .name(String::from("tray-win32-pump"))
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let Some(hicon) = load_tray_hicon() else {
                    let _ = ready_tx.send(Err(()));
                    CoUninitialize();
                    return;
                };
                let Ok(hmod) = GetModuleHandleW(None) else {
                    let _ = DestroyIcon(hicon);
                    let _ = ready_tx.send(Err(()));
                    CoUninitialize();
                    return;
                };

                let wc = WNDCLASSW {
                    lpfnWndProc: Some(tray_wnd_proc),
                    hInstance: hmod.into(),
                    lpszClassName: TRAY_WINDOW_CLASS,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);

                let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
                let data_ptr = Box::into_raw(Box::new(TrayWindowData {
                    hwnd: HWND::default(),
                    hmenu: HMENU::default(),
                    hicon,
                    taskbar_created_msg,
                    retry_count: 0,
                    sync_state: sync_for_thread,
                    registered: reg_for_thread,
                    last_error: err_for_thread,
                }));

                let Ok(hwnd) = CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    TRAY_WINDOW_CLASS,
                    w!(""),
                    WS_OVERLAPPED,
                    CW_USEDEFAULT,
                    0,
                    CW_USEDEFAULT,
                    0,
                    None,
                    None,
                    Some(hmod.into()),
                    Some(data_ptr as *const c_void),
                ) else {
                    drop(Box::from_raw(data_ptr));
                    let _ = DestroyIcon(hicon);
                    let _ = ready_tx.send(Err(()));
                    CoUninitialize();
                    return;
                };

                let _win_d_hook = crate::win32::glass::install_win_d_hook();
                let _ = ready_tx.send(Ok(hwnd.0 as isize));

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                drop(_win_d_hook);
                CoUninitialize();
            })
            .ok()?;

        match ready_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Ok(hwnd_val)) => Some(Self {
                hwnd_val,
                sync_state,
                registered,
                last_error,
                join: Some(join),
            }),
            _ => {
                let _ = join.join();
                None
            }
        }
    }

    pub fn sync_all(&self, visible: bool, always_on_top: bool, autostart: bool) {
        if let Ok(mut guard) = self.sync_state.lock() {
            *guard = TrayMenuSyncState {
                visible,
                always_on_top,
                autostart,
            };
        }
        if self.hwnd_val != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd_val as *mut c_void)),
                    WM_APP_TRAY_SYNC,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    #[allow(dead_code)]
    pub fn is_registered(&self) -> bool {
        self.registered.load(Ordering::Acquire)
    }

    pub fn shutdown(&mut self) {
        if self.hwnd_val != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.hwnd_val as *mut c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        self.hwnd_val = 0;
    }
}

impl Drop for TrayState {
    fn drop(&mut self) {
        self.shutdown();
    }
}

