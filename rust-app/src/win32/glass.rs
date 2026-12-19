use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{h, implement, w, Error, GUID, HSTRING, Interface, PCWSTR, Result};
use windows::Foundation::{IPropertyValue, PropertyValue, Size as WinSize};
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionDrawingSurface, CompositionEffectBrush,
    CompositionEffectFactoryLoadStatus, CompositionEffectSourceParameter,
    CompositionGraphicsDevice, CompositionStretch, CompositionSurfaceBrush, Compositor,
    SpriteVisual,
};
use windows::Win32::Foundation::{E_INVALIDARG, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BORDER_MODE_HARD, D2D1_PIXEL_FORMAT, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, CLSID_D2D1GaussianBlur, D2D1_BITMAP_PROPERTIES1,
    D2D1_GAUSSIANBLUR_OPTIMIZATION_QUALITY, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Device, ID2D1DeviceContext,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows_collections::IIterable;
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute as WinDwmSetWindowAttribute, DWMWINDOWATTRIBUTE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, RoInitialize, DQTAT_COM_NONE,
    DQTYPE_THREAD_CURRENT, RO_INIT_SINGLETHREADED,
};
use windows::Win32::UI::Accessibility::{
    SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, FindWindowW,
    GetAncestor,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, KillTimer, PostMessageW,
    RegisterClassW,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, GWLP_HWNDPARENT, GWLP_WNDPROC,
    GWL_EXSTYLE, GWL_STYLE, GW_HWNDNEXT, GW_HWNDPREV, GW_OWNER, HWND_BOTTOM, HWND_NOTOPMOST,
    HWND_TOP, HWND_TOPMOST, SC_MINIMIZE, SIZE_MINIMIZED, STYLESTRUCT, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOWNOACTIVATE, WINDOWPOS, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
    WM_DISPLAYCHANGE, WM_NCDESTROY, WM_SETTINGCHANGE, WM_SHOWWINDOW, WM_SIZE, WM_STYLECHANGING,
    WM_SYSCOMMAND, WM_TIMER, WM_WINDOWPOSCHANGED, WM_WINDOWPOSCHANGING, WNDCLASSW, WNDPROC,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP,
};
use windows_numerics::Vector2;

const WM_APP_WIN_D_RESTORE: u32 = WM_APP + 77;
const WM_APP_WIN_D_EXIT: u32 = WM_APP + 78;
const WIN_D_CHECK_TIMER_ID: usize = 0x7D01;
const WIN_D_CHECK_TIMER_2_ID: usize = 0x7D02;
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static UNDO_HWND: AtomicIsize = AtomicIsize::new(0);
static MAIN_ALWAYS_ON_TOP: AtomicBool = AtomicBool::new(false);
static ALLOW_MAIN_HIDE: AtomicBool = AtomicBool::new(false);
static WIN_D_TEMP_TOPMOST: AtomicBool = AtomicBool::new(false);

pub fn enforce_tool_window_exstyle(ex: u32) -> u32 {
    (ex & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0
}

pub fn set_main_always_on_top(always_on_top: bool) {
    MAIN_ALWAYS_ON_TOP.store(always_on_top, Ordering::Relaxed);
}

pub fn is_real_desktop_candidate(class_name: &str, is_visible: bool, has_defview: bool) -> bool {
    is_visible && (class_name == "Progman" || (class_name == "WorkerW" && has_defview))
}

unsafe fn is_own_backdrop(hwnd: HWND) -> bool {
    BACKDROP_HOSTS.with(|cell| {
        cell.borrow()
            .values()
            .any(|host| host.backdrop_hwnd == hwnd)
    })
}

unsafe fn is_own_window(hwnd: HWND, main_hwnd: HWND) -> bool {
    let owner_key = HIDDEN_OWNER.with(|c| c.get());
    if hwnd == main_hwnd
        || (owner_key != 0 && hwnd.0 as isize == owner_key)
        || is_own_backdrop(hwnd)
    {
        return true;
    }
    let mut pid: u32 = 0;
    let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
    pid != 0 && pid == GetCurrentProcessId()
}

pub fn sync_undo_zorder(always_on_top: bool) {
    let main_key = MAIN_HWND.load(Ordering::Relaxed);
    let undo_key = UNDO_HWND.load(Ordering::Relaxed);
    if main_key == 0 || undo_key == 0 {
        return;
    }
    unsafe {
        let main_hwnd = HWND(main_key as *mut c_void);
        let undo_hwnd = HWND(undo_key as *mut c_void);
        if IsWindowVisible(undo_hwnd).as_bool() {
            sync_undo_above_main_ui_thread(main_hwnd, undo_hwnd, always_on_top, false);
        }
    }
}

unsafe fn is_hwnd_above(upper: HWND, lower: HWND) -> bool {
    if upper.0.is_null() || lower.0.is_null() || upper == lower {
        return false;
    }
    let mut cur = GetWindow(lower, GW_HWNDPREV).unwrap_or_default();
    let mut steps = 0;
    while !cur.0.is_null() && steps < 2048 {
        if cur == upper {
            return true;
        }
        cur = GetWindow(cur, GW_HWNDPREV).unwrap_or_default();
        steps += 1;
    }
    false
}

unsafe fn visible_backdrop_hwnd(hwnd_key: isize) -> Option<HWND> {
    BACKDROP_HOSTS.with(|cell| {
        cell.try_borrow().ok().and_then(|map| {
            map.get(&hwnd_key).and_then(|h| {
                if h.visible_now && IsWindowVisible(h.backdrop_hwnd).as_bool() {
                    Some(h.backdrop_hwnd)
                } else {
                    None
                }
            })
        })
    })
}

unsafe fn sync_undo_above_main_ui_thread(
    main_hwnd: HWND,
    undo_hwnd: HWND,
    always_on_top: bool,
    ensure_visible: bool,
) {
    let main_key = main_hwnd.0 as isize;
    let undo_key = undo_hwnd.0 as isize;
    let show_flag = if ensure_visible {
        SWP_SHOWWINDOW
    } else {
        Default::default()
    };
    let effective_topmost = always_on_top || WIN_D_TEMP_TOPMOST.load(Ordering::Relaxed);

    if effective_topmost {
        let _ = SetWindowPos(
            undo_hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | show_flag,
        );
        sync_backdrop_for_hwnd(undo_key, false);
        let after_undo = visible_backdrop_hwnd(undo_key).unwrap_or(undo_hwnd);
        let _ = SetWindowPos(
            main_hwnd,
            Some(after_undo),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        );
        sync_backdrop_for_hwnd(main_key, false);
    } else {
        let mut prev = GetWindow(main_hwnd, GW_HWNDPREV).unwrap_or_default();
        let mut steps = 0;
        while !prev.0.is_null() && steps < 256 && is_own_window(prev, main_hwnd) {
            prev = GetWindow(prev, GW_HWNDPREV).unwrap_or_default();
            steps += 1;
        }
        let insert_above_main = if prev.0.is_null() { HWND_TOP } else { prev };
        let _ = SetWindowPos(
            undo_hwnd,
            Some(insert_above_main),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | show_flag,
        );
        sync_backdrop_for_hwnd(undo_key, false);
        let after_undo = visible_backdrop_hwnd(undo_key).unwrap_or(undo_hwnd);
        let _ = SetWindowPos(
            main_hwnd,
            Some(after_undo),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        );
        sync_backdrop_for_hwnd(main_key, false);
    }
}

pub fn resolve_desktop_insert_after(last_normal: Option<isize>) -> isize {
    last_normal.unwrap_or(0)
}

unsafe fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    DwmGetWindowAttribute(
        hwnd,
        DWMWINDOWATTRIBUTE(14), // DWMWA_CLOAKED
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
}

pub fn set_main_topmost_state(main_hwnd_key: isize, always_on_top: bool) {
    WIN_D_TEMP_TOPMOST.store(false, Ordering::Relaxed);
    MAIN_ALWAYS_ON_TOP.store(always_on_top, Ordering::Relaxed);
    if main_hwnd_key == 0 {
        return;
    }
    unsafe {
        let main_hwnd = HWND(main_hwnd_key as *mut c_void);
        let undo_key = UNDO_HWND.load(Ordering::Relaxed);
        let undo_visible = undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool();

        if always_on_top {
            let _ = SetWindowPos(
                main_hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            sync_backdrop_for_hwnd(main_hwnd_key, false);
            if undo_visible {
                sync_undo_above_main_ui_thread(
                    main_hwnd,
                    HWND(undo_key as *mut c_void),
                    true,
                    true,
                );
            }
        } else {
            if undo_visible {
                let undo_hwnd = HWND(undo_key as *mut c_void);
                let _ = SetWindowPos(
                    undo_hwnd,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
                if let Some(undo_bg) = visible_backdrop_hwnd(undo_key) {
                    let _ = SetWindowPos(
                        undo_bg,
                        Some(HWND_NOTOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                    );
                }
            }
            let _ = SetWindowPos(
                main_hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            if let Some(main_bg) = visible_backdrop_hwnd(main_hwnd_key) {
                let _ = SetWindowPos(
                    main_bg,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            place_main_on_desktop_ui_thread(main_hwnd);
        }
        switch_all_backdrops_mode_ui_thread(always_on_top);
    }
}

unsafe fn place_main_on_desktop_ui_thread(hwnd: HWND) {
    let mut last_normal: Option<HWND> = None;
    let mut cur = GetTopWindow(None).unwrap_or_default();
    let mut steps = 0;
    while !cur.0.is_null() && steps < 1024 {
        if !is_own_window(cur, hwnd)
            && IsWindowVisible(cur).as_bool()
            && !is_window_cloaked(cur)
            && !IsIconic(cur).as_bool()
        {
            if is_real_desktop_window(cur) {
                break;
            }
            let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE) as u32;
            if (ex & (WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0)) == 0 {
                let mut rc = RECT::default();
                if GetWindowRect(cur, &mut rc).is_ok()
                    && rc.right > rc.left
                    && rc.bottom > rc.top
                {
                    last_normal = Some(cur);
                }
            }
        }
        cur = GetWindow(cur, GW_HWNDNEXT).unwrap_or_default();
        steps += 1;
    }
    let insert_raw = resolve_desktop_insert_after(last_normal.map(|h| h.0 as isize));
    let insert_after = if insert_raw == 0 {
        HWND_TOP
    } else {
        HWND(insert_raw as *mut c_void)
    };

    // Sink hidden owner first so Win32 owner-chain rules never clamp main_hwnd/undo_hwnd above normal windows:
    let owner_key = HIDDEN_OWNER.with(|c| c.get());
    if owner_key != 0 {
        let owner_hwnd = HWND(owner_key as *mut c_void);
        let _ = SetWindowPos(
            owner_hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }

    let main_key = hwnd.0 as isize;
    let _ = SetWindowPos(
        hwnd,
        Some(insert_after),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
    );
    sync_backdrop_for_hwnd(main_key, false);

    let undo_key = UNDO_HWND.load(Ordering::Relaxed);
    let undo_visible = undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool();
    if undo_visible {
        let undo_hwnd = HWND(undo_key as *mut c_void);
        let _ = SetWindowPos(
            undo_hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
        );
        sync_backdrop_for_hwnd(undo_key, false);
    }

    if owner_key != 0 {
        let owner_hwnd = HWND(owner_key as *mut c_void);
        let after_main = visible_backdrop_hwnd(main_key).unwrap_or(hwnd);
        let _ = SetWindowPos(
            owner_hwnd,
            Some(after_main),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

pub fn prepare_window_styles(hwnd_key: isize, is_main: bool, is_undo: bool, always_on_top: bool) {
    if is_main {
        MAIN_HWND.store(hwnd_key, Ordering::Relaxed);
        MAIN_ALWAYS_ON_TOP.store(always_on_top, Ordering::Relaxed);
    } else if is_undo {
        UNDO_HWND.store(hwnd_key, Ordering::Relaxed);
    }
    unsafe {
        let hwnd = HWND(hwnd_key as *mut c_void);
        ensure_host_subclass(hwnd);
        if is_main {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let cleaned_style = style & !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
            if cleaned_style != style {
                let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, cleaned_style as isize);
            }
        }
        let owner_hwnd = if is_undo {
            let mk = MAIN_HWND.load(Ordering::Relaxed);
            if mk != 0 {
                Some(HWND(mk as *mut c_void))
            } else {
                ensure_hidden_owner()
            }
        } else {
            ensure_hidden_owner()
        };
        if let Some(owner) = owner_hwnd {
            if owner != hwnd {
                let _ = SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
            }
        }
        let disable_transitions: i32 = 1;
        let _ = WinDwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(3), // DWMWA_TRANSITIONS_FORCEDISABLED
            &disable_transitions as *const i32 as *const c_void,
            4,
        );
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let next_ex = enforce_tool_window_exstyle(ex);
        if next_ex != ex {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex as isize);
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn show_window_initial(hwnd_key: isize, is_main: bool, is_undo: bool, always_on_top: bool) {
    unsafe {
        let hwnd = HWND(hwnd_key as *mut c_void);
        if is_main {
            if always_on_top {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOACTIVATE
                        | SWP_SHOWWINDOW
                        | SWP_FRAMECHANGED,
                );
                sync_backdrop_for_hwnd(hwnd_key, false);
            } else {
                place_main_on_desktop_ui_thread(hwnd);
            }
        } else if is_undo {
            let mk = MAIN_HWND.load(Ordering::Relaxed);
            if mk != 0 {
                sync_undo_above_main_ui_thread(
                    HWND(mk as *mut c_void),
                    hwnd,
                    always_on_top,
                    true,
                );
            } else {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOACTIVATE
                        | SWP_SHOWWINDOW
                        | SWP_FRAMECHANGED,
                );
                sync_backdrop_for_hwnd(hwnd_key, false);
            }
        } else {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED;
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, flags);
            sync_backdrop_for_hwnd(hwnd_key, false);
        }
    }
}

pub fn set_allow_main_hide(allow: bool) {
    ALLOW_MAIN_HIDE.store(allow, Ordering::Relaxed);
}

unsafe fn is_desktop_above_hwnd(hwnd: HWND) -> bool {
    let mut cur = GetWindow(hwnd, GW_HWNDPREV).unwrap_or_default();
    let mut steps = 0;
    while !cur.0.is_null() && steps < 2048 {
        if is_real_desktop_window(cur) {
            return true;
        }
        cur = GetWindow(cur, GW_HWNDPREV).unwrap_or_default();
        steps += 1;
    }
    false
}

unsafe fn needs_win_d_restore(hwnd: HWND) -> bool {
    IsIconic(hwnd).as_bool()
        || !IsWindowVisible(hwnd).as_bool()
        || is_desktop_above_hwnd(hwnd)
}

unsafe fn is_taskbar_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf) as usize;
    if len == 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&buf[..len]);
    name == "Shell_TrayWnd" || name == "Shell_SecondaryTrayWnd"
}

unsafe fn has_normal_app_above_desktop(main_hwnd: HWND) -> bool {
    let mut cur = GetTopWindow(None).unwrap_or_default();
    let mut steps = 0;
    while !cur.0.is_null() && steps < 1024 {
        if is_real_desktop_window(cur) {
            return false;
        }
        if !is_own_window(cur, main_hwnd)
            && IsWindowVisible(cur).as_bool()
            && !is_window_cloaked(cur)
            && !IsIconic(cur).as_bool()
            && !is_taskbar_window(cur)
        {
            let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE) as u32;
            if (ex & (WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0)) == 0 {
                let mut rc = RECT::default();
                if GetWindowRect(cur, &mut rc).is_ok()
                    && rc.right > rc.left
                    && rc.bottom > rc.top
                {
                    return true;
                }
            }
        }
        cur = GetWindow(cur, GW_HWNDNEXT).unwrap_or_default();
        steps += 1;
    }
    false
}

unsafe fn restore_main_above_desktop_ui_thread(hwnd: HWND) {
    if ALLOW_MAIN_HIDE.load(Ordering::Relaxed) || !needs_win_d_restore(hwnd) {
        return;
    }
    refresh_desktop_backdrop(false);
    let key = hwnd.0 as isize;
    let was_hidden = !IsWindowVisible(hwnd).as_bool();
    if IsIconic(hwnd).as_bool() || was_hidden {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    let show_flag = if was_hidden { SWP_SHOWWINDOW } else { Default::default() };
    let always_on_top = MAIN_ALWAYS_ON_TOP.load(Ordering::Relaxed);
    if always_on_top {
        let undo_key = UNDO_HWND.load(Ordering::Relaxed);
        if undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool() {
            sync_undo_above_main_ui_thread(hwnd, HWND(undo_key as *mut c_void), true, false);
        } else {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | show_flag,
            );
            sync_backdrop_for_hwnd(key, false);
        }
    } else {
        if is_desktop_above_hwnd(hwnd) && !has_normal_app_above_desktop(hwnd) {
            WIN_D_TEMP_TOPMOST.store(true, Ordering::Relaxed);
            let undo_key = UNDO_HWND.load(Ordering::Relaxed);
            if undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool() {
                sync_undo_above_main_ui_thread(hwnd, HWND(undo_key as *mut c_void), false, true);
            } else {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOACTIVATE
                        | SWP_SHOWWINDOW
                        | SWP_NOOWNERZORDER,
                );
                sync_backdrop_for_hwnd(key, false);
            }
        } else {
            place_main_on_desktop_ui_thread(hwnd);
            if is_desktop_above_hwnd(hwnd) && !has_normal_app_above_desktop(hwnd) {
                WIN_D_TEMP_TOPMOST.store(true, Ordering::Relaxed);
                let undo_key = UNDO_HWND.load(Ordering::Relaxed);
                if undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool() {
                    sync_undo_above_main_ui_thread(hwnd, HWND(undo_key as *mut c_void), false, true);
                } else {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_SHOWWINDOW
                            | SWP_NOOWNERZORDER,
                    );
                    sync_backdrop_for_hwnd(key, false);
                }
            }
        }
    }
}

unsafe fn is_real_desktop_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut buf) as usize;
    if len == 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&buf[..len]);
    if name != "Progman" && name != "WorkerW" {
        return false;
    }
    let has_defview = FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None)
        .is_ok_and(|c| !c.0.is_null());
    is_real_desktop_candidate(&name, true, has_defview)
}

unsafe extern "system" fn win_d_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _time: u32,
) {
    if ALLOW_MAIN_HIDE.load(Ordering::Relaxed) {
        return;
    }
    let main_key = MAIN_HWND.load(Ordering::Relaxed);
    if main_key == 0 {
        return;
    }
    let main_hwnd = HWND(main_key as *mut c_void);
    if WIN_D_TEMP_TOPMOST.load(Ordering::Relaxed)
        && (event == EVENT_SYSTEM_FOREGROUND || event == EVENT_SYSTEM_MINIMIZEEND)
    {
        let root = GetAncestor(hwnd, GA_ROOT);
        let target = if !root.0.is_null() { root } else { hwnd };
        if !target.0.is_null()
            && !is_own_window(target, main_hwnd)
            && !is_real_desktop_window(target)
            && !is_taskbar_window(target)
        {
            let _ = PostMessageW(Some(main_hwnd), WM_APP_WIN_D_EXIT, WPARAM(0), LPARAM(0));
            return;
        }
    }
    let should_restore = match event {
        EVENT_SYSTEM_FOREGROUND => {
            let root = GetAncestor(hwnd, GA_ROOT);
            let fg = GetForegroundWindow();
            let fg_root = GetAncestor(fg, GA_ROOT);
            [hwnd, root, fg, fg_root]
                .into_iter()
                .any(|h| is_real_desktop_window(h) || is_taskbar_window(h))
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => needs_win_d_restore(main_hwnd),
        _ => false,
    };
    if should_restore {
        let _ = PostMessageW(Some(main_hwnd), WM_APP_WIN_D_RESTORE, WPARAM(0), LPARAM(0));
    }
}

pub struct WinDHook(HWINEVENTHOOK);

impl Drop for WinDHook {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = UnhookWinEvent(self.0);
            }
        }
    }
}

pub fn install_win_d_hook() -> Option<WinDHook> {
    unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZEEND,
            None,
            Some(win_d_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        if hook.0.is_null() {
            None
        } else {
            Some(WinDHook(hook))
        }
    }
}

pub fn keep_above_desktop(hwnd_key: isize, always_on_top: bool) {
    MAIN_ALWAYS_ON_TOP.store(always_on_top, Ordering::Relaxed);
    if hwnd_key == 0 || ALLOW_MAIN_HIDE.load(Ordering::Relaxed) {
        return;
    }
    unsafe {
        let hwnd = HWND(hwnd_key as *mut c_void);
        if WIN_D_TEMP_TOPMOST.load(Ordering::Relaxed)
            && (always_on_top || has_normal_app_above_desktop(hwnd))
        {
            let _ = PostMessageW(Some(hwnd), WM_APP_WIN_D_EXIT, WPARAM(0), LPARAM(0));
            return;
        }
        if needs_win_d_restore(hwnd) {
            let _ = PostMessageW(Some(hwnd), WM_APP_WIN_D_RESTORE, WPARAM(0), LPARAM(0));
        }
    }
}

pub(crate) struct DesktopSnapshot {
    pub(crate) origin_x: i32,
    pub(crate) origin_y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) pixels: Vec<u8>,
}

pub(crate) fn capture_desktop_wallpaper_bgra() -> Option<DesktopSnapshot> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        if progman.0.is_null() {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(progman, &mut rect).ok()?;
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return None;
        }
        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.0.is_null() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let Ok(hbmp) =
            CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        else {
            let _ = DeleteDC(mem_dc);
            return None;
        };
        if hbmp.0.is_null() || bits_ptr.is_null() {
            let _ = DeleteDC(mem_dc);
            return None;
        }
        let old_obj: HGDIOBJ = SelectObject(mem_dc, hbmp.into());
        let ok = PrintWindow(progman, mem_dc, PRINT_WINDOW_FLAGS(2)).as_bool(); // PW_RENDERFULLCONTENT
        let result = if ok {
            let byte_len = (width as usize) * (height as usize) * 4;
            let src = std::slice::from_raw_parts(bits_ptr as *const u8, byte_len);
            let mut pixels = src.to_vec();
            for chunk in pixels.chunks_exact_mut(4) {
                chunk[3] = 0xFF;
            }
            Some(DesktopSnapshot {
                origin_x: rect.left,
                origin_y: rect.top,
                width,
                height,
                pixels,
            })
        } else {
            None
        };
        let _ = SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbmp.into());
        let _ = DeleteDC(mem_dc);
        result
    }
}

struct CompRuntime {
    _dq: Option<DispatcherQueueController>,
    compositor: Compositor,
    _d3d_device: ID3D11Device,
    _d2d_device: ID2D1Device,
    _graphics_device: CompositionGraphicsDevice,
    desktop_surface: CompositionDrawingSurface,
    snap_origin_x: i32,
    snap_origin_y: i32,
    snap_w: i32,
    snap_h: i32,
    last_refresh: Instant,
}

struct BackdropHost {
    backdrop_hwnd: HWND,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    effect_brush: CompositionEffectBrush,
    surface_brush: CompositionSurfaceBrush,
    host_backdrop_brush: Option<CompositionBrush>,
    use_live_host_backdrop: bool,
    blur_pct: u8,
    popup_alpha: f32,
    visible_now: bool,
}

thread_local! {
    static COMP_RUNTIME: RefCell<Option<CompRuntime>> = const { RefCell::new(None) };
    static BACKDROP_HOSTS: RefCell<HashMap<isize, BackdropHost>> = RefCell::new(HashMap::new());
    static OLD_WNDPROCS: RefCell<HashMap<isize, isize>> = RefCell::new(HashMap::new());
    static HIDDEN_OWNER: Cell<isize> = const { Cell::new(0) };
    static REENTRANT_UNDO_SYNC: Cell<bool> = const { Cell::new(false) };
}

unsafe fn ensure_hidden_owner() -> Option<HWND> {
    let existing = HIDDEN_OWNER.with(|c| c.get());
    if existing != 0 {
        return Some(HWND(existing as *mut c_void));
    }
    let Ok(hmod) = GetModuleHandleW(None) else {
        return None;
    };
    let cls = WNDCLASSW {
        lpfnWndProc: Some(backdrop_wnd_proc),
        hInstance: hmod.into(),
        lpszClassName: w!("LiquidTodoHiddenOwner"),
        ..Default::default()
    };
    let _ = RegisterClassW(&cls);
    let Ok(owner) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("LiquidTodoHiddenOwner"),
        w!(""),
        WS_POPUP,
        0,
        0,
        0,
        0,
        None,
        None,
        Some(hmod.into()),
        None,
    ) else {
        return None;
    };
    HIDDEN_OWNER.with(|c| c.set(owner.0 as isize));
    Some(owner)
}

unsafe fn ensure_host_subclass(hwnd: HWND) {
    let hwnd_key = hwnd.0 as isize;
    if !OLD_WNDPROCS.with(|m| m.borrow().contains_key(&hwnd_key)) {
        let new_addr = host_subclass_proc as *const () as usize as isize;
        let old_addr = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, new_addr);
        if old_addr != 0 {
            OLD_WNDPROCS.with(|m| {
                m.borrow_mut().insert(hwnd_key, old_addr);
            });
        }
    }
}

unsafe extern "system" fn backdrop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn host_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let key = hwnd.0 as isize;
    let is_main = MAIN_HWND.load(Ordering::Relaxed) == key;
    let protect_win_d = is_main && !ALLOW_MAIN_HIDE.load(Ordering::Relaxed);

    if msg == WM_STYLECHANGING && lparam.0 != 0 {
        let ss = &mut *(lparam.0 as *mut STYLESTRUCT);
        if (wparam.0 as i32) == GWL_EXSTYLE.0 {
            ss.styleNew = enforce_tool_window_exstyle(ss.styleNew);
        } else if is_main && (wparam.0 as i32) == GWL_STYLE.0 {
            ss.styleNew &= !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
        }
    }

    if protect_win_d {
        if msg == WM_APP_WIN_D_RESTORE {
            if needs_win_d_restore(hwnd) {
                restore_main_above_desktop_ui_thread(hwnd);
            }
            let _ = SetTimer(Some(hwnd), WIN_D_CHECK_TIMER_ID, 16, None);
            let _ = SetTimer(Some(hwnd), WIN_D_CHECK_TIMER_2_ID, 120, None);
            return LRESULT(0);
        }
        if msg == WM_APP_WIN_D_EXIT {
            WIN_D_TEMP_TOPMOST.store(false, Ordering::Relaxed);
            if !MAIN_ALWAYS_ON_TOP.load(Ordering::Relaxed) {
                let undo_key = UNDO_HWND.load(Ordering::Relaxed);
                if undo_key != 0 && IsWindowVisible(HWND(undo_key as *mut c_void)).as_bool() {
                    let _ = SetWindowPos(
                        HWND(undo_key as *mut c_void),
                        Some(HWND_NOTOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                    );
                }
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
                place_main_on_desktop_ui_thread(hwnd);
            }
            return LRESULT(0);
        }
        if msg == WM_TIMER
            && (wparam.0 == WIN_D_CHECK_TIMER_ID || wparam.0 == WIN_D_CHECK_TIMER_2_ID)
        {
            let _ = KillTimer(Some(hwnd), wparam.0);
            if needs_win_d_restore(hwnd) {
                restore_main_above_desktop_ui_thread(hwnd);
            }
            return LRESULT(0);
        }
        if msg == WM_SYSCOMMAND && (wparam.0 & 0xFFF0) == SC_MINIMIZE as usize {
            return LRESULT(0);
        }
        if msg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
            let wp = &mut *(lparam.0 as *mut WINDOWPOS);
            wp.flags.0 &= !0x0080; // Strip SWP_HIDEWINDOW
            if (wp.flags.0 & SWP_NOMOVE.0) == 0 && (wp.x <= -30000 || wp.y <= -30000) {
                wp.flags.0 |= SWP_NOMOVE.0 | SWP_NOSIZE.0;
            }
            if wp.hwndInsertAfter == HWND_BOTTOM
                || (!wp.hwndInsertAfter.0.is_null() && is_real_desktop_window(wp.hwndInsertAfter))
            {
                wp.flags.0 |= 0x0004; // SWP_NOZORDER
            }
        }
    }

    let old_proc_val = OLD_WNDPROCS.with(|m| m.borrow().get(&key).copied());

    let result = if let Some(addr) = old_proc_val {
        let old_fn: WNDPROC = Some(std::mem::transmute::<isize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(addr));
        CallWindowProcW(old_fn, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    };

    if protect_win_d && msg == WM_SIZE && wparam.0 == SIZE_MINIMIZED as usize {
        restore_main_above_desktop_ui_thread(hwnd);
    }

    match msg {
        WM_WINDOWPOSCHANGED => {
            let hide_flag = if lparam.0 != 0 {
                let wp = &*(lparam.0 as *const WINDOWPOS);
                (wp.flags.0 & 0x0080) != 0 // SWP_HIDEWINDOW
            } else {
                false
            };
            sync_backdrop_for_hwnd(key, hide_flag && !protect_win_d);
            if is_main {
                let undo_key = UNDO_HWND.load(Ordering::Relaxed);
                if undo_key != 0 {
                    let undo_hwnd = HWND(undo_key as *mut c_void);
                    if IsWindowVisible(undo_hwnd).as_bool()
                        && !is_hwnd_above(undo_hwnd, hwnd)
                        && !REENTRANT_UNDO_SYNC.with(|c| c.get())
                    {
                        REENTRANT_UNDO_SYNC.with(|c| c.set(true));
                        sync_undo_above_main_ui_thread(
                            hwnd,
                            undo_hwnd,
                            MAIN_ALWAYS_ON_TOP.load(Ordering::Relaxed),
                            false,
                        );
                        REENTRANT_UNDO_SYNC.with(|c| c.set(false));
                    }
                }
            }
        }
        WM_SHOWWINDOW => {
            sync_backdrop_for_hwnd(key, wparam.0 == 0 && !protect_win_d);
        }
        WM_SETTINGCHANGE => {
            if is_main && (wparam.0 == 0x0014 || wparam.0 == 0) {
                refresh_desktop_backdrop(true);
            }
        }
        WM_DISPLAYCHANGE => {
            if is_main {
                refresh_desktop_backdrop(true);
            }
        }
        WM_NCDESTROY => {
            if is_main {
                MAIN_HWND.store(0, Ordering::Relaxed);
            } else if UNDO_HWND.load(Ordering::Relaxed) == key {
                UNDO_HWND.store(0, Ordering::Relaxed);
            }
            if let Some(host) = BACKDROP_HOSTS.with(|m| m.try_borrow_mut().ok().and_then(|mut map| map.remove(&key))) {
                let _ = ShowWindow(host.backdrop_hwnd, SW_HIDE);
                let _ = DestroyWindow(host.backdrop_hwnd);
            }
            if let Some(addr) = OLD_WNDPROCS.with(|m| m.try_borrow_mut().ok().and_then(|mut map| map.remove(&key))) {
                let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, addr);
            }
        }
        _ => {}
    }

    result
}

unsafe fn upload_snapshot_to_surface(rt: &mut CompRuntime, snap: &DesktopSnapshot) -> Result<()> {
    let interop: ICompositionDrawingSurfaceInterop = rt.desktop_surface.cast()?;
    if rt.snap_w != snap.width || rt.snap_h != snap.height {
        interop.Resize(SIZE {
            cx: snap.width,
            cy: snap.height,
        })?;
    }
    let mut update_offset = POINT::default();
    let dc: ID2D1DeviceContext = interop.BeginDraw(None, &mut update_offset)?;
    let draw_res = (|| -> Result<()> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let size_u = D2D_SIZE_U {
            width: snap.width as u32,
            height: snap.height as u32,
        };
        let pitch = (snap.width as u32) * 4;
        let bitmap = dc.CreateBitmap(
            size_u,
            Some(snap.pixels.as_ptr() as *const c_void),
            pitch,
            &props,
        )?;
        let dst = D2D_RECT_F {
            left: update_offset.x as f32,
            top: update_offset.y as f32,
            right: (update_offset.x + snap.width) as f32,
            bottom: (update_offset.y + snap.height) as f32,
        };
        let src = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: snap.width as f32,
            bottom: snap.height as f32,
        };
        dc.DrawBitmap(
            &bitmap,
            Some(&dst),
            1.0,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            Some(&src),
            None,
        );
        Ok(())
    })();
    let end_res = interop.EndDraw();
    draw_res?;
    end_res?;
    rt.snap_origin_x = snap.origin_x;
    rt.snap_origin_y = snap.origin_y;
    rt.snap_w = snap.width;
    rt.snap_h = snap.height;
    rt.last_refresh = Instant::now();
    Ok(())
}

unsafe fn create_d3d_device() -> Result<ID3D11Device> {
    let mut device: Option<ID3D11Device> = None;
    let res = D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        windows::Win32::Foundation::HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut device),
        None,
        None,
    );
    if res.is_ok() {
        if let Some(d) = device {
            return Ok(d);
        }
    }
    let mut warp_device: Option<ID3D11Device> = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_WARP,
        windows::Win32::Foundation::HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut warp_device),
        None,
        None,
    )?;
    warp_device.ok_or_else(|| Error::from(E_INVALIDARG))
}

fn ensure_comp_runtime() -> Result<(Compositor, CompositionDrawingSurface, i32, i32)> {
    COMP_RUNTIME.with(|cell| {
        let mut opt = cell.borrow_mut();
        if let Some(rt) = opt.as_ref() {
            return Ok((
                rt.compositor.clone(),
                rt.desktop_surface.clone(),
                rt.snap_origin_x,
                rt.snap_origin_y,
            ));
        }
        unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            let dq = if DispatcherQueue::GetForCurrentThread().is_ok() {
                None
            } else {
                Some(CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })?)
            };
            let compositor = Compositor::new()?;
            let d3d_device = create_d3d_device()?;
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let d2d_device: ID2D1Device = D2D1CreateDevice(&dxgi_device, None)?;
            let comp_interop: ICompositorInterop = compositor.cast()?;
            let graphics_device: CompositionGraphicsDevice =
                comp_interop.CreateGraphicsDevice(&d2d_device)?;
            let initial_snap = capture_desktop_wallpaper_bgra();
            let (init_w, init_h, init_ox, init_oy) = match &initial_snap {
                Some(s) => (s.width, s.height, s.origin_x, s.origin_y),
                None => (1, 1, 0, 0),
            };
            let desktop_surface = graphics_device.CreateDrawingSurface(
                WinSize {
                    Width: init_w as f32,
                    Height: init_h as f32,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )?;

            let hmod = GetModuleHandleW(None)?;
            let cls = WNDCLASSW {
                lpfnWndProc: Some(backdrop_wnd_proc),
                hInstance: hmod.into(),
                lpszClassName: w!("LiquidTodoGaussianBackdrop"),
                ..Default::default()
            };
            let _ = RegisterClassW(&cls);

            let mut rt = CompRuntime {
                _dq: dq,
                compositor: compositor.clone(),
                _d3d_device: d3d_device,
                _d2d_device: d2d_device,
                _graphics_device: graphics_device,
                desktop_surface: desktop_surface.clone(),
                snap_origin_x: init_ox,
                snap_origin_y: init_oy,
                snap_w: init_w,
                snap_h: init_h,
                last_refresh: Instant::now() - Duration::from_secs(10),
            };
            if let Some(snap) = &initial_snap {
                let _ = upload_snapshot_to_surface(&mut rt, snap);
            }
            let out = (compositor, desktop_surface, rt.snap_origin_x, rt.snap_origin_y);
            *opt = Some(rt);
            Ok(out)
        }
    })
}

pub fn refresh_desktop_backdrop(force: bool) {
    if MAIN_ALWAYS_ON_TOP.load(Ordering::Relaxed) && !force {
        return;
    }
    let should_refresh = COMP_RUNTIME.with(|cell| {
        cell.try_borrow().ok().is_some_and(|opt| {
            opt.as_ref()
                .is_some_and(|rt| force || rt.last_refresh.elapsed() >= Duration::from_millis(1500))
        })
    });
    if !should_refresh {
        return;
    }
    let Some(snap) = capture_desktop_wallpaper_bgra() else {
        return;
    };
    let origin = COMP_RUNTIME.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return None;
        };
        let rt = opt.as_mut()?;
        unsafe {
            let _ = upload_snapshot_to_surface(rt, &snap);
        }
        Some((rt.snap_origin_x, rt.snap_origin_y))
    });
    let Some((origin_x, origin_y)) = origin else {
        return;
    };
    let hosts: Vec<(isize, CompositionSurfaceBrush)> = BACKDROP_HOSTS.with(|cell| {
        cell.try_borrow()
            .ok()
            .map(|map| {
                map.iter()
                    .map(|(k, h)| (*k, h.surface_brush.clone()))
                    .collect()
            })
            .unwrap_or_default()
    });
    unsafe {
        for (hwnd_key, brush) in hosts {
            let mut rect = RECT::default();
            if GetWindowRect(HWND(hwnd_key as *mut c_void), &mut rect).is_ok() {
                let _ = brush.SetOffset(Vector2 {
                    X: -(rect.left - origin_x) as f32,
                    Y: -(rect.top - origin_y) as f32,
                });
            }
        }
    }
}

pub const DWM_HOST_BACKDROP_BASE_SIGMA: f32 = 12.0;

pub fn blur_pct_to_radius(blur_pct: u8) -> f32 {
    (blur_pct.min(100) as f32 / 100.0) * 30.0
}

pub fn blur_pct_to_dwm_extra_radius(blur_pct: u8) -> f32 {
    let target = blur_pct_to_radius(blur_pct);
    let sq = target * target - DWM_HOST_BACKDROP_BASE_SIGMA * DWM_HOST_BACKDROP_BASE_SIGMA;
    if sq > 0.0 {
        sq.sqrt()
    } else {
        0.0
    }
}

fn effective_blur_radius(blur_pct: u8, use_live_host_backdrop: bool) -> f32 {
    if use_live_host_backdrop {
        blur_pct_to_dwm_extra_radius(blur_pct)
    } else {
        blur_pct_to_radius(blur_pct)
    }
}

unsafe fn switch_all_backdrops_mode_ui_thread(use_live: bool) {
    let changed: Vec<(isize, HWND, bool)> = BACKDROP_HOSTS.with(|cell| {
        let Ok(mut map) = cell.try_borrow_mut() else {
            return Vec::new();
        };
        let mut updates = Vec::new();
        for (&hwnd_key, host) in map.iter_mut() {
            let next_live = use_live && host.host_backdrop_brush.is_some();
            if host.use_live_host_backdrop != next_live {
                host.use_live_host_backdrop = next_live;
                let src: Option<CompositionBrush> = if next_live {
                    host.host_backdrop_brush.clone()
                } else {
                    host.surface_brush.cast().ok()
                };
                if let Some(src_brush) = src {
                    let _ = host
                        .effect_brush
                        .SetSourceParameter(h!("Backdrop"), &src_brush);
                }
                let radius = effective_blur_radius(host.blur_pct, next_live);
                let _ = host
                    .effect_brush
                    .Properties()
                    .and_then(|p| p.InsertScalar(h!("Blur.BlurAmount"), radius));
                updates.push((hwnd_key, host.backdrop_hwnd, next_live));
            }
        }
        updates
    });

    for (_hwnd_key, backdrop_hwnd, next_live) in &changed {
        let flag: i32 = if *next_live { 1 } else { 0 };
        let _ = WinDwmSetWindowAttribute(
            *backdrop_hwnd,
            DWMWINDOWATTRIBUTE(17), // DWMWA_USE_HOSTBACKDROPBRUSH
            &flag as *const i32 as *const c_void,
            4,
        );
    }

    if !use_live && !changed.is_empty() {
        refresh_desktop_backdrop(false);
    }
    for (hwnd_key, _, _) in changed {
        sync_backdrop_for_hwnd(hwnd_key, false);
    }
    let main_key = MAIN_HWND.load(Ordering::Relaxed);
    let undo_key = UNDO_HWND.load(Ordering::Relaxed);
    if main_key != 0 && undo_key != 0 {
        let undo_hwnd = HWND(undo_key as *mut c_void);
        if IsWindowVisible(undo_hwnd).as_bool() {
            sync_undo_above_main_ui_thread(
                HWND(main_key as *mut c_void),
                undo_hwnd,
                use_live,
                false,
            );
        }
    }
}

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: RefCell<HSTRING>,
    blur_amount: Cell<f32>,
    source: IGraphicsEffectSource,
    mapping_hits: Cell<u32>,
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.borrow().clone())
    }

    fn SetName(&self, name: &HSTRING) -> Result<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        let prop_name = unsafe { name.to_string() }.ok();
        let matches = prop_name
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("BlurAmount") || s.eq_ignore_ascii_case("StandardDeviation"));
        if matches {
            self.mapping_hits.set(self.mapping_hits.get().saturating_add(1));
            unsafe {
                *index = D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32;
                *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
            }
            Ok(())
        } else {
            Err(Error::from(E_INVALIDARG))
        }
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingle(self.blur_amount.get())?.cast(),
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_QUALITY.0 as u32)?.cast(),
            2 => PropertyValue::CreateUInt32(D2D1_BORDER_MODE_HARD.0 as u32)?.cast(),
            _ => Err(Error::from(E_INVALIDARG)),
        }
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 {
            Ok(self.source.clone())
        } else {
            Err(Error::from(E_INVALIDARG))
        }
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

fn create_gaussian_blur_brush(
    compositor: &Compositor,
    initial_source: &CompositionBrush,
    initial_radius: f32,
) -> Result<CompositionEffectBrush> {
    let source_param = CompositionEffectSourceParameter::Create(h!("Backdrop"))?;
    let effect: IGraphicsEffect = GaussianBlurEffect {
        name: RefCell::new(HSTRING::from("Blur")),
        blur_amount: Cell::new(initial_radius),
        source: source_param.cast()?,
        mapping_hits: Cell::new(0),
    }
    .into();
    let animatable = IIterable::<HSTRING>::from(vec![HSTRING::from("Blur.BlurAmount")]);
    let factory = compositor.CreateEffectFactoryWithProperties(&effect, &animatable)?;
    let status = factory.LoadStatus()?;
    if status != CompositionEffectFactoryLoadStatus::Success
        && status != CompositionEffectFactoryLoadStatus::Pending
    {
        let ext = factory.ExtendedError()?;
        return Err(Error::from(if ext.0 != 0 {
            ext
        } else {
            E_INVALIDARG
        }));
    }
    let brush = factory.CreateBrush()?;
    brush.SetSourceParameter(h!("Backdrop"), initial_source)?;
    brush
        .Properties()?
        .InsertScalar(h!("Blur.BlurAmount"), initial_radius)?;
    Ok(brush)
}

#[cfg(test)]
pub fn verify_gaussian_blur_brush_runtime() -> Result<()> {
    let (compositor, desktop_surface, origin_x, origin_y) = ensure_comp_runtime()?;
    let radius_init = blur_pct_to_radius(50);
    let source_param = CompositionEffectSourceParameter::Create(h!("Backdrop"))?;
    let effect_obj = windows_core::ComObject::new(GaussianBlurEffect {
        name: RefCell::new(HSTRING::from("Blur")),
        blur_amount: Cell::new(radius_init),
        source: source_param.cast()?,
        mapping_hits: Cell::new(0),
    });
    let effect: IGraphicsEffect = effect_obj.to_interface();
    let animatable = IIterable::<HSTRING>::from(vec![HSTRING::from("Blur.BlurAmount")]);
    let factory = compositor.CreateEffectFactoryWithProperties(&effect, &animatable)?;
    let status = factory.LoadStatus()?;
    let ext = factory.ExtendedError()?;
    if (status != CompositionEffectFactoryLoadStatus::Success
        && status != CompositionEffectFactoryLoadStatus::Pending)
        || ext.0 != 0
    {
        return Err(Error::from(ext));
    }
    if effect_obj.mapping_hits.get() == 0 {
        return Err(Error::from(E_INVALIDARG));
    }
    let surface_brush = compositor.CreateSurfaceBrushWithSurface(&desktop_surface)?;
    surface_brush.SetStretch(CompositionStretch::None)?;
    surface_brush.SetHorizontalAlignmentRatio(0.0)?;
    surface_brush.SetVerticalAlignmentRatio(0.0)?;
    surface_brush.SetOffset(Vector2 {
        X: origin_x as f32,
        Y: origin_y as f32,
    })?;
    let brush = factory.CreateBrush()?;
    let src_brush: CompositionBrush = surface_brush.cast()?;
    brush.SetSourceParameter(h!("Backdrop"), &src_brush)?;
    let props = brush.Properties()?;
    for pct in [0u8, 1u8, 25u8, 50u8, 100u8] {
        let expected = blur_pct_to_radius(pct);
        props.InsertScalar(h!("Blur.BlurAmount"), expected)?;
        let mut read_back = -1.0f32;
        let _ = props.TryGetScalar(h!("Blur.BlurAmount"), &mut read_back)?;
        if (read_back - expected).abs() > 0.01 {
            return Err(Error::from(E_INVALIDARG));
        }
    }
    let host_backdrop: CompositionBrush = compositor.CreateHostBackdropBrush()?.cast()?;
    brush.SetSourceParameter(h!("Backdrop"), &host_backdrop)?;
    for pct in [0u8, 30u8, 60u8, 100u8] {
        let expected = blur_pct_to_dwm_extra_radius(pct);
        props.InsertScalar(h!("Blur.BlurAmount"), expected)?;
        let mut read_back = -1.0f32;
        let _ = props.TryGetScalar(h!("Blur.BlurAmount"), &mut read_back)?;
        if (read_back - expected).abs() > 0.01 {
            return Err(Error::from(E_INVALIDARG));
        }
    }
    brush.SetSourceParameter(h!("Backdrop"), &src_brush)?;
    Ok(())
}

unsafe fn sync_backdrop_for_hwnd(hwnd_key: isize, force_hide: bool) {
    let hwnd = HWND(hwnd_key as *mut c_void);
    let Some((backdrop_hwnd, blur_pct, visible_now, surface_brush)) = BACKDROP_HOSTS.with(|cell| {
        cell.try_borrow().ok().and_then(|map| {
            map.get(&hwnd_key).map(|h| {
                (
                    h.backdrop_hwnd,
                    h.blur_pct,
                    h.visible_now,
                    h.surface_brush.clone(),
                )
            })
        })
    }) else {
        return;
    };

    let main_visible = !force_hide && IsWindowVisible(hwnd).as_bool();
    if !main_visible || blur_pct == 0 {
        if visible_now {
            let _ = ShowWindow(backdrop_hwnd, SW_HIDE);
            BACKDROP_HOSTS.with(|cell| {
                if let Ok(mut map) = cell.try_borrow_mut() {
                    if let Some(host) = map.get_mut(&hwnd_key) {
                        host.visible_now = false;
                    }
                }
            });
        }
        return;
    }

    let mut rect = RECT::default();
    if GetWindowRect(hwnd, &mut rect).is_err() {
        return;
    }
    let w = (rect.right - rect.left).max(1);
    let h_px = (rect.bottom - rect.top).max(1);
    let (origin_x, origin_y) = COMP_RUNTIME.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|opt| opt.as_ref().map(|rt| (rt.snap_origin_x, rt.snap_origin_y)))
            .unwrap_or((0, 0))
    });
    let _ = surface_brush.SetOffset(Vector2 {
        X: -(rect.left - origin_x) as f32,
        Y: -(rect.top - origin_y) as f32,
    });

    let main_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let bg_ex = GetWindowLongPtrW(backdrop_hwnd, GWL_EXSTYLE) as u32;
    let main_topmost = (main_ex & WS_EX_TOPMOST.0) != 0;
    let bg_topmost = (bg_ex & WS_EX_TOPMOST.0) != 0;
    if main_topmost != bg_topmost {
        let band = if main_topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let _ = SetWindowPos(
            backdrop_hwnd,
            Some(band),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }

    let _ = SetWindowPos(
        backdrop_hwnd,
        Some(hwnd),
        rect.left,
        rect.top,
        w,
        h_px,
        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
    );
    BACKDROP_HOSTS.with(|cell| {
        if let Ok(mut map) = cell.try_borrow_mut() {
            if let Some(host) = map.get_mut(&hwnd_key) {
                host.visible_now = true;
            }
        }
    });
}

fn apply_gaussian_backdrop(hwnd_key: isize, blur_pct: u8, initial_alpha: f32) -> bool {
    let existing = BACKDROP_HOSTS.with(|cell| {
        cell.try_borrow()
            .map(|m| m.contains_key(&hwnd_key))
            .unwrap_or(false)
    });
    if !existing {
        let Ok((compositor, desktop_surface, origin_x, origin_y)) = ensure_comp_runtime() else {
            return false;
        };
        let created = unsafe {
            (|| -> Result<BackdropHost> {
                let hwnd = HWND(hwnd_key as *mut c_void);
                let mut rect = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rect);
                let w = (rect.right - rect.left).max(1);
                let h_px = (rect.bottom - rect.top).max(1);
                let hmod = GetModuleHandleW(None)?;
                let main_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
                let mut ex = WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW;
                if (main_ex & WS_EX_TOPMOST.0) != 0 {
                    ex |= WS_EX_TOPMOST;
                }
                let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
                let owner_opt = if owner.0.is_null() { None } else { Some(owner) };
                let backdrop_hwnd = CreateWindowExW(
                    ex,
                    w!("LiquidTodoGaussianBackdrop"),
                    w!(""),
                    WS_POPUP,
                    rect.left,
                    rect.top,
                    w,
                    h_px,
                    owner_opt,
                    None,
                    Some(hmod.into()),
                    None,
                )?;

                let disable_transitions: i32 = 1;
                let _ = WinDwmSetWindowAttribute(
                    backdrop_hwnd,
                    DWMWINDOWATTRIBUTE(3), // DWMWA_TRANSITIONS_FORCEDISABLED
                    &disable_transitions as *const i32 as *const c_void,
                    4,
                );
                let round_corner: i32 = 2; // DWMWCP_ROUND
                let _ = WinDwmSetWindowAttribute(
                    backdrop_hwnd,
                    DWMWINDOWATTRIBUTE(33), // DWMWA_WINDOW_CORNER_PREFERENCE
                    &round_corner as *const i32 as *const c_void,
                    4,
                );
                let border_none: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
                let _ = WinDwmSetWindowAttribute(
                    backdrop_hwnd,
                    DWMWINDOWATTRIBUTE(34), // DWMWA_BORDER_COLOR
                    &border_none as *const u32 as *const c_void,
                    4,
                );

                let host_backdrop_brush: Option<CompositionBrush> = compositor
                    .CreateHostBackdropBrush()
                    .ok()
                    .and_then(|b| b.cast().ok());
                let want_live = MAIN_ALWAYS_ON_TOP.load(Ordering::Relaxed);
                let use_live = want_live && host_backdrop_brush.is_some();

                let use_host_backdrop: i32 = if use_live { 1 } else { 0 };
                let _ = WinDwmSetWindowAttribute(
                    backdrop_hwnd,
                    DWMWINDOWATTRIBUTE(17), // DWMWA_USE_HOSTBACKDROPBRUSH
                    &use_host_backdrop as *const i32 as *const c_void,
                    4,
                );

                let interop: ICompositorDesktopInterop = compositor.cast()?;
                let target: DesktopWindowTarget =
                    interop.CreateDesktopWindowTarget(backdrop_hwnd, false)?;

                let surface_brush = compositor.CreateSurfaceBrushWithSurface(&desktop_surface)?;
                surface_brush.SetStretch(CompositionStretch::None)?;
                surface_brush.SetHorizontalAlignmentRatio(0.0)?;
                surface_brush.SetVerticalAlignmentRatio(0.0)?;
                let _ = surface_brush.SetOffset(Vector2 {
                    X: -(rect.left - origin_x) as f32,
                    Y: -(rect.top - origin_y) as f32,
                });
                let initial_source: CompositionBrush = if use_live {
                    host_backdrop_brush
                        .clone()
                        .unwrap_or_else(|| surface_brush.cast().expect("surface brush cast"))
                } else {
                    surface_brush.cast()?
                };
                let initial_radius = effective_blur_radius(blur_pct, use_live);
                let effect_brush =
                    create_gaussian_blur_brush(&compositor, &initial_source, initial_radius)?;
                let visual = compositor.CreateSpriteVisual()?;
                visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
                visual.SetBrush(&effect_brush)?;
                let clamped_alpha = initial_alpha.clamp(0.0, 1.0);
                visual.SetOpacity(clamped_alpha)?;
                target.SetRoot(&visual)?;

                ensure_host_subclass(hwnd);

                Ok(BackdropHost {
                    backdrop_hwnd,
                    _target: target,
                    visual,
                    effect_brush,
                    surface_brush,
                    host_backdrop_brush,
                    use_live_host_backdrop: use_live,
                    blur_pct,
                    popup_alpha: clamped_alpha,
                    visible_now: false,
                })
            })()
        };

        match created {
            Ok(host) => {
                BACKDROP_HOSTS.with(|cell| {
                    if let Ok(mut map) = cell.try_borrow_mut() {
                        map.insert(hwnd_key, host);
                    }
                });
                unsafe {
                    sync_backdrop_for_hwnd(hwnd_key, false);
                }
                return true;
            }
            Err(_) => return false,
        }
    }

    let need_sync = BACKDROP_HOSTS.with(|cell| {
        let Ok(mut map) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(host) = map.get_mut(&hwnd_key) else {
            return false;
        };
        let prev_zero = host.blur_pct == 0;
        let now_zero = blur_pct == 0;
        let changed = host.blur_pct != blur_pct;
        host.blur_pct = blur_pct;
        if changed {
            let radius = effective_blur_radius(blur_pct, host.use_live_host_backdrop);
            let _ = host
                .effect_brush
                .Properties()
                .and_then(|p| p.InsertScalar(h!("Blur.BlurAmount"), radius));
            let _ = host.visual.SetOpacity(host.popup_alpha.clamp(0.0, 1.0));
        }
        prev_zero != now_zero || (!now_zero && !host.visible_now)
    });

    if need_sync {
        unsafe {
            sync_backdrop_for_hwnd(hwnd_key, false);
        }
    }
    true
}

pub fn set_backdrop_alpha(hwnd_key: isize, alpha: f32) {
    let clamped = alpha.clamp(0.0, 1.0);
    BACKDROP_HOSTS.with(|cell| {
        if let Ok(mut map) = cell.try_borrow_mut() {
            if let Some(host) = map.get_mut(&hwnd_key) {
                host.popup_alpha = clamped;
                let _ = host.visual.SetOpacity(clamped);
            }
        }
    });
}

pub fn sync_popup_anim(hwnd_key: isize, logical_x: f32, logical_y: f32, alpha: f32) {
    unsafe {
        let hwnd = HWND(hwnd_key as *mut c_void);
        let dpi = GetDpiForWindow(hwnd_key);
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        let px_x = (logical_x * scale).round() as i32;
        let px_y = (logical_y * scale).round() as i32;
        let _ = SetWindowPos(
            hwnd,
            None,
            px_x,
            px_y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
        let (origin_x, origin_y) = COMP_RUNTIME.with(|cell| {
            cell.try_borrow()
                .ok()
                .and_then(|opt| opt.as_ref().map(|rt| (rt.snap_origin_x, rt.snap_origin_y)))
                .unwrap_or((0, 0))
        });
        let brush = BACKDROP_HOSTS.with(|cell| {
            cell.try_borrow()
                .ok()
                .and_then(|map| map.get(&hwnd_key).map(|h| h.surface_brush.clone()))
        });
        if let Some(b) = brush {
            let _ = b.SetOffset(Vector2 {
                X: -(px_x - origin_x) as f32,
                Y: -(px_y - origin_y) as f32,
            });
        }
    }
    set_backdrop_alpha(hwnd_key, alpha);
}

pub fn destroy_backdrop_for_hwnd(hwnd_key: isize) {
    if UNDO_HWND.load(Ordering::Relaxed) == hwnd_key {
        UNDO_HWND.store(0, Ordering::Relaxed);
    }
    let removed = BACKDROP_HOSTS.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut map| map.remove(&hwnd_key))
    });
    if let Some(host) = removed {
        unsafe {
            let _ = ShowWindow(host.backdrop_hwnd, SW_HIDE);
            let _ = DestroyWindow(host.backdrop_hwnd);
        }
    }
}

#[repr(C)]
struct Margins {
    cx_left_width: i32,
    cx_right_width: i32,
    cy_top_height: i32,
    cy_bottom_height: i32,
}

#[repr(C)]
struct DwmBlurBehind {
    dw_flags: u32,
    f_enable: i32,
    h_rgn_blur: isize,
    f_transition_on_maximized: i32,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmExtendFrameIntoClientArea(hwnd: isize, p_mar_inset: *const Margins) -> i32;
    fn DwmSetWindowAttribute(
        hwnd: isize,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;
    fn DwmEnableBlurBehindWindow(hwnd: isize, p_blur_behind: *const DwmBlurBehind) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const c_char) -> isize;
    fn GetModuleHandleA(lp_module_name: *const c_char) -> isize;
    fn GetProcAddress(h_module: isize, lp_proc_name: *const c_char) -> *const c_void;
}

#[link(name = "user32")]
extern "system" {
    fn MonitorFromWindow(hwnd: isize, dw_flags: u32) -> isize;
    fn GetMonitorInfoW(h_monitor: isize, lpmi: *mut MonitorInfo) -> i32;
    fn GetDpiForWindow(hwnd: isize) -> u32;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: WinRect,
    rc_work: WinRect,
    dw_flags: u32,
}

pub fn enable_dark_menus() {
    unsafe {
        let uxtheme = LoadLibraryA(c"uxtheme.dll".as_ptr());
        if uxtheme != 0 {
            // Ordinal 135: SetPreferredAppMode(AllowDark = 1)
            let set_mode = GetProcAddress(uxtheme, 135usize as *const c_char);
            if !set_mode.is_null() {
                let func: unsafe extern "system" fn(i32) -> i32 =
                    std::mem::transmute(set_mode);
                let _ = func(1);
            }
            // Ordinal 136: FlushMenuThemes()
            let flush = GetProcAddress(uxtheme, 136usize as *const c_char);
            if !flush.is_null() {
                let func: unsafe extern "system" fn() = std::mem::transmute(flush);
                func();
            }
        }
    }
}

pub fn get_monitor_work_area(hwnd: Option<isize>) -> (f32, f32, f32, f32) {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    let Some(hwnd) = hwnd else {
        return (0.0, 0.0, 1920.0, 1080.0);
    };
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon == 0 {
            return (0.0, 0.0, 1920.0, 1080.0);
        }
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
            rc_work: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
            dw_flags: 0,
        };
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return (0.0, 0.0, 1920.0, 1080.0);
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        (
            mi.rc_work.left as f32 / scale,
            mi.rc_work.top as f32 / scale,
            mi.rc_work.right as f32 / scale,
            mi.rc_work.bottom as f32 / scale,
        )
    }
}

pub fn get_cursor_logical_pos(hwnd: Option<isize>) -> Option<(f32, f32)> {
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let scale = if let Some(h) = hwnd {
            let dpi = GetDpiForWindow(h);
            if dpi >= 96 {
                dpi as f32 / 96.0
            } else {
                1.0
            }
        } else {
            1.0
        };
        Some((pt.x as f32 / scale, pt.y as f32 / scale))
    }
}

pub fn clamp_popup_pos(hwnd: Option<isize>, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    let Some(hwnd) = hwnd else {
        return (x.max(8.0), y.max(8.0));
    };
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if mon == 0 {
            return (x.max(8.0), y.max(8.0));
        }
        let mut mi = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: WinRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rc_work: WinRect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dw_flags: 0,
        };
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return (x.max(8.0), y.max(8.0));
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
        let min_x = mi.rc_work.left as f32 / scale + 6.0;
        let min_y = mi.rc_work.top as f32 / scale + 6.0;
        let max_x = (mi.rc_work.right as f32 / scale - w - 6.0).max(min_x);
        let max_y = (mi.rc_work.bottom as f32 / scale - h - 6.0).max(min_y);
        (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
    }
}

pub fn apply_acrylic(hwnd: isize, blur_opacity: u8) {
    apply_acrylic_with_alpha(hwnd, blur_opacity, 1.0);
}

pub fn apply_acrylic_with_alpha(hwnd: isize, blur_opacity: u8, initial_alpha: f32) {
    const DWM_BB_ENABLE: u32 = 0x0000_0001;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMWCP_ROUND: i32 = 2;

    unsafe {
        let bb = DwmBlurBehind {
            dw_flags: DWM_BB_ENABLE,
            f_enable: 0,
            h_rgn_blur: 0,
            f_transition_on_maximized: 0,
        };
        let _ = DwmEnableBlurBehindWindow(hwnd, &bb);

        let margins = Margins {
            cx_left_width: 0,
            cx_right_width: 0,
            cy_top_height: 0,
            cy_bottom_height: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let dark_mode: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        let corner: i32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );

        // Attempt true variable Gaussian blur via WinRT HostBackdropBrush + D2D1GaussianBlur
        // on a synchronized backdrop HWND directly behind `hwnd` (zero dark tint).
        let gaussian_ok = apply_gaussian_backdrop(hwnd, blur_opacity, initial_alpha);

        // Keep `hwnd` itself completely clear (no built-in DWM acrylic tint/darkening),
        // or fall back to untinted ACCENT_ENABLE_BLURBEHIND if HostBackdropBrush is unavailable.
        let mut applied_accent = false;
        let user32 = GetModuleHandleA(c"user32.dll".as_ptr());
        if user32 != 0 {
            let proc = GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr());
            if !proc.is_null() {
                let set_comp: unsafe extern "system" fn(
                    isize,
                    *mut WindowCompositionAttribData,
                ) -> i32 = std::mem::transmute(proc);

                let accent_state = if gaussian_ok || blur_opacity == 0 {
                    2 // ACCENT_ENABLE_TRANSPARENTGRADIENT with 0 alpha (completely clear)
                } else {
                    3 // Fallback: ACCENT_ENABLE_BLURBEHIND (pure untinted blur)
                };

                let mut policy = AccentPolicy {
                    accent_state,
                    accent_flags: 2,
                    gradient_color: 0x0000_0000,
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 19, // WCA_ACCENT_POLICY
                    pv_data: &mut policy as *mut AccentPolicy as *mut c_void,
                    cb_data: std::mem::size_of::<AccentPolicy>(),
                };
                if set_comp(hwnd, &mut data) != 0 {
                    applied_accent = true;
                }
            }
        }

        if !applied_accent && !gaussian_ok {
            let backdrop_type: i32 = 1; // DWMSBT_NONE
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop_type as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}
