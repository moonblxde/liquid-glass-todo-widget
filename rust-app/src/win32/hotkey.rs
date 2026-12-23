use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, PostMessageW, PostQuitMessage, RegisterClassW, SetWindowLongPtrW,
    TranslateMessage, CREATESTRUCTW, GWLP_USERDATA, HWND_MESSAGE, MSG, WM_APP, WM_CLOSE,
    WM_DESTROY, WM_HOTKEY, WM_NCCREATE, WNDCLASSW,
};

use crate::app::Message;
use crate::models::{HotkeyAction, HotkeyBinding};

#[derive(Default)]
struct HotkeyUiBus {
    sender: Option<iced::futures::channel::mpsc::Sender<Message>>,
    pending: VecDeque<Message>,
}

static HOTKEY_UI_BUS: OnceLock<Mutex<HotkeyUiBus>> = OnceLock::new();

fn hotkey_ui_bus() -> &'static Mutex<HotkeyUiBus> {
    HOTKEY_UI_BUS.get_or_init(|| Mutex::new(HotkeyUiBus::default()))
}

fn install_hotkey_ui_sender(mut sender: iced::futures::channel::mpsc::Sender<Message>) {
    if let Ok(mut bus) = hotkey_ui_bus().lock() {
        while let Some(msg) = bus.pending.pop_front() {
            let _ = sender.try_send(msg);
        }
        bus.sender = Some(sender);
    }
}

fn emit_hotkey_ui_event(msg: Message) {
    if let Ok(mut bus) = hotkey_ui_bus().lock() {
        if let Some(sender) = bus.sender.as_mut() {
            if sender.try_send(msg.clone()).is_ok() {
                return;
            }
        }
        bus.pending.push_back(msg);
    }
}

pub(crate) fn hotkey_event_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(32, move |sender| async move {
        install_hotkey_ui_sender(sender);
        std::future::pending::<()>().await;
    })
}

const HOTKEY_WINDOW_CLASS: PCWSTR = w!("LiquidTodoHotkeyWindow");
const HOTKEY_ID_QUICK_ADD: i32 = 1;
const WM_APP_SET_HOTKEY: u32 = WM_APP + 201;
const WM_APP_PAUSE_HOTKEYS: u32 = WM_APP + 202;
const WM_APP_RESUME_HOTKEYS: u32 = WM_APP + 203;

struct HotkeyWindowState {
    quick_add: Arc<Mutex<Option<HotkeyBinding>>>,
    paused: bool,
}

unsafe fn apply_quick_add_registration(hwnd: HWND, binding: Option<HotkeyBinding>) {
    let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID_QUICK_ADD);
    if let Some(b) = binding {
        let mods = HOT_KEY_MODIFIERS(b.modifiers | MOD_NOREPEAT.0);
        let ok = RegisterHotKey(Some(hwnd), HOTKEY_ID_QUICK_ADD, mods, b.vk).is_ok();
        emit_hotkey_ui_event(Message::HotkeyRegisterStatus(HotkeyAction::QuickAdd, ok));
    } else {
        emit_hotkey_ui_event(Message::HotkeyRegisterStatus(HotkeyAction::QuickAdd, true));
    }
}

unsafe extern "system" fn hotkey_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HotkeyWindowState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_ID_QUICK_ADD {
                emit_hotkey_ui_event(Message::GlobalHotkeyTriggered(HotkeyAction::QuickAdd));
            }
            LRESULT(0)
        }
        WM_APP_SET_HOTKEY => {
            if !state.paused {
                let binding = state.quick_add.lock().ok().and_then(|g| *g);
                apply_quick_add_registration(hwnd, binding);
            }
            LRESULT(0)
        }
        WM_APP_PAUSE_HOTKEYS => {
            state.paused = true;
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID_QUICK_ADD);
            LRESULT(0)
        }
        WM_APP_RESUME_HOTKEYS => {
            state.paused = false;
            let binding = state.quick_add.lock().ok().and_then(|g| *g);
            apply_quick_add_registration(hwnd, binding);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID_QUICK_ADD);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID_QUICK_ADD);
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub(crate) struct HotkeyManager {
    hwnd: Arc<AtomicIsize>,
    quick_add: Arc<Mutex<Option<HotkeyBinding>>>,
}

impl HotkeyManager {
    pub(crate) fn start(initial_quick_add: Option<HotkeyBinding>) -> Self {
        let hwnd_slot = Arc::new(AtomicIsize::new(0));
        let quick_add = Arc::new(Mutex::new(initial_quick_add));
        let (tx, rx) = mpsc::channel::<isize>();

        let thread_quick_add = quick_add.clone();
        let _ = std::thread::Builder::new()
            .name(String::from("hotkey-win32-pump"))
            .spawn(move || unsafe {
                let Ok(hinstance) = GetModuleHandleW(None) else {
                    let _ = tx.send(0);
                    return;
                };
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(hotkey_wnd_proc),
                    hInstance: hinstance.into(),
                    lpszClassName: HOTKEY_WINDOW_CLASS,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);

                let state = Box::new(HotkeyWindowState {
                    quick_add: thread_quick_add.clone(),
                    paused: false,
                });
                let state_ptr = Box::into_raw(state);

                let hwnd = CreateWindowExW(
                    Default::default(),
                    HOTKEY_WINDOW_CLASS,
                    w!("LiquidTodoHotkeyWindow"),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hinstance.into()),
                    Some(state_ptr as *const c_void),
                );
                let Ok(hwnd) = hwnd else {
                    drop(Box::from_raw(state_ptr));
                    let _ = tx.send(0);
                    return;
                };

                let initial = thread_quick_add.lock().ok().and_then(|g| *g);
                apply_quick_add_registration(hwnd, initial);
                let _ = tx.send(hwnd.0 as isize);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            });

        if let Ok(raw) = rx.recv_timeout(std::time::Duration::from_secs(2)) {
            hwnd_slot.store(raw, Ordering::Relaxed);
        }

        Self {
            hwnd: hwnd_slot,
            quick_add,
        }
    }

    pub(crate) fn set_quick_add(&self, binding: Option<HotkeyBinding>) {
        if let Ok(mut guard) = self.quick_add.lock() {
            *guard = binding;
        }
        let raw = self.hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_APP_SET_HOTKEY,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub(crate) fn pause(&self) {
        let raw = self.hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_APP_PAUSE_HOTKEYS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub(crate) fn resume(&self) {
        let raw = self.hwnd.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_APP_RESUME_HOTKEYS,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub(crate) fn shutdown(&mut self) {
        let raw = self.hwnd.swap(0, Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}
