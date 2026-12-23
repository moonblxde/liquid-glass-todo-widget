use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WM_APP,
};

use crate::win32::glass::DesktopSnapshot;

pub(crate) const WM_APP_LIVE_FRAME: u32 = WM_APP + 79;
pub(crate) const CAPTURE_PADDING_PX: i32 = 96;

#[derive(Clone, Default)]
struct CaptureState {
    main_hwnd: isize,
    active: bool,
    target_rect: Option<RECT>,
    rect_gen: u64,
}

static STATE: OnceLock<Mutex<CaptureState>> = OnceLock::new();
static LATEST_FRAME: OnceLock<Mutex<Option<DesktopSnapshot>>> = OnceLock::new();
static FORCE_REFRESH: AtomicBool = AtomicBool::new(false);
static WORKER_STARTED: OnceLock<()> = OnceLock::new();

fn state_mutex() -> &'static Mutex<CaptureState> {
    STATE.get_or_init(|| Mutex::new(CaptureState::default()))
}

fn frame_mutex() -> &'static Mutex<Option<DesktopSnapshot>> {
    LATEST_FRAME.get_or_init(|| Mutex::new(None))
}

pub(crate) fn compute_padded_bounds(rects: &[RECT], padding: i32) -> Option<RECT> {
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    let mut found = false;

    for r in rects {
        if r.right <= r.left || r.bottom <= r.top {
            continue;
        }
        min_x = min_x.min(r.left);
        min_y = min_y.min(r.top);
        max_x = max_x.max(r.right);
        max_y = max_y.max(r.bottom);
        found = true;
    }

    if !found {
        return None;
    }

    Some(RECT {
        left: min_x.saturating_sub(padding),
        top: min_y.saturating_sub(padding),
        right: max_x.saturating_add(padding),
        bottom: max_y.saturating_add(padding),
    })
}

pub(crate) fn clamp_capture_rect(target: RECT, bounds: RECT) -> Option<RECT> {
    let left = target.left.max(bounds.left);
    let top = target.top.max(bounds.top);
    let right = target.right.min(bounds.right);
    let bottom = target.bottom.min(bounds.bottom);
    if right <= left || bottom <= top {
        return None;
    }
    Some(RECT {
        left,
        top,
        right,
        bottom,
    })
}

pub(crate) fn update_capture_state(main_hwnd: isize, active: bool, target_rect: Option<RECT>) {
    let mut should_start = false;
    if let Ok(mut st) = state_mutex().lock() {
        let rect_changed = match (st.target_rect, target_rect) {
            (Some(a), Some(b)) => {
                a.left != b.left || a.top != b.top || a.right != b.right || a.bottom != b.bottom
            }
            (None, None) => false,
            _ => true,
        };
        if rect_changed {
            st.rect_gen = st.rect_gen.wrapping_add(1);
        }
        st.main_hwnd = main_hwnd;
        st.active = active;
        st.target_rect = target_rect;
        if main_hwnd != 0 && active {
            should_start = true;
        }
    }

    if should_start {
        ensure_worker_started();
    }
}

pub(crate) fn request_refresh() {
    FORCE_REFRESH.store(true, Ordering::Relaxed);
}

pub(crate) fn take_latest_frame() -> Option<DesktopSnapshot> {
    frame_mutex().lock().ok().and_then(|mut slot| slot.take())
}

fn ensure_worker_started() {
    WORKER_STARTED.get_or_init(dxgi_backend::spawn_worker);
}

pub(crate) fn apply_capture_exclusion(hwnd: HWND) {
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
}

mod dxgi_backend {
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use windows::core::Interface;
    use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
        D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
        D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication,
        IDXGIResource, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
    };
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    use super::{
        clamp_capture_rect, frame_mutex, state_mutex, FORCE_REFRESH, WM_APP_LIVE_FRAME,
    };
    use crate::win32::glass::DesktopSnapshot;

    const IDLE_RELEASE_DELAY: Duration = Duration::from_secs(2);
    const FRAME_MIN_INTERVAL: Duration = Duration::from_millis(16);

    struct DuplSession {
        monitor: HMONITOR,
        monitor_rect: RECT,
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        dupl: IDXGIOutputDuplication,
        cached_tex: Option<ID3D11Texture2D>,
        staging_tex: Option<ID3D11Texture2D>,
        staging_w: u32,
        staging_h: u32,
        has_sent_first: bool,
        last_sent_gen: u64,
        last_send_at: Instant,
    }

    pub(super) fn spawn_worker() {
        let _ = std::thread::Builder::new()
            .name(String::from("dxgi-live-capture"))
            .spawn(worker_loop);
    }

    unsafe fn init_session_for_monitor(target_mon: HMONITOR) -> Result<DuplSession, String> {
        let factory: IDXGIFactory1 =
            CreateDXGIFactory1().map_err(|e| format!("CreateDXGIFactory1: {e}"))?;

        let mut adapter_idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(adapter_idx) {
            let mut out_idx = 0u32;
            while let Ok(output) = adapter.EnumOutputs(out_idx) {
                if let Ok(desc) = output.GetDesc() {
                    if desc.Monitor == target_mon {
                        return build_session_on_output(
                            adapter,
                            output,
                            desc.Monitor,
                            desc.DesktopCoordinates,
                        );
                    }
                }
                out_idx += 1;
            }
            adapter_idx += 1;
        }

        let adapter = factory
            .EnumAdapters1(0)
            .map_err(|e| format!("EnumAdapters1(0): {e}"))?;
        let output = adapter
            .EnumOutputs(0)
            .map_err(|e| format!("EnumOutputs(0): {e}"))?;
        let desc = output
            .GetDesc()
            .map_err(|e| format!("output.GetDesc: {e}"))?;
        build_session_on_output(adapter, output, desc.Monitor, desc.DesktopCoordinates)
    }

    unsafe fn build_session_on_output(
        adapter: IDXGIAdapter1,
        output: windows::Win32::Graphics::Dxgi::IDXGIOutput,
        monitor: HMONITOR,
        monitor_rect: RECT,
    ) -> Result<DuplSession, String> {
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(|e| format!("D3D11CreateDevice: {e}"))?;
        let device =
            device.ok_or_else(|| String::from("D3D11CreateDevice returned None device"))?;
        let context =
            context.ok_or_else(|| String::from("D3D11CreateDevice returned None context"))?;

        let output1: IDXGIOutput1 = output
            .cast()
            .map_err(|e| format!("cast IDXGIOutput1: {e}"))?;
        let dupl: IDXGIOutputDuplication = output1
            .DuplicateOutput(&device)
            .map_err(|e| format!("DuplicateOutput: {e}"))?;

        Ok(DuplSession {
            monitor,
            monitor_rect,
            device,
            context,
            dupl,
            cached_tex: None,
            staging_tex: None,
            staging_w: 0,
            staging_h: 0,
            has_sent_first: false,
            last_sent_gen: 0,
            last_send_at: Instant::now() - Duration::from_secs(1),
        })
    }

    unsafe fn ensure_cached_tex(
        session: &mut DuplSession,
        src_tex: &ID3D11Texture2D,
    ) -> Result<ID3D11Texture2D, String> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        src_tex.GetDesc(&mut desc);
        if let Some(ref existing) = session.cached_tex {
            let mut ex_desc = D3D11_TEXTURE2D_DESC::default();
            existing.GetDesc(&mut ex_desc);
            if ex_desc.Width == desc.Width
                && ex_desc.Height == desc.Height
                && ex_desc.Format == desc.Format
            {
                return Ok(existing.clone());
            }
        }
        let cache_desc = D3D11_TEXTURE2D_DESC {
            Width: desc.Width,
            Height: desc.Height,
            MipLevels: 1,
            ArraySize: 1,
            Format: desc.Format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: 0,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut created: Option<ID3D11Texture2D> = None;
        session
            .device
            .CreateTexture2D(&cache_desc, None, Some(&mut created))
            .map_err(|e| format!("CreateTexture2D cached: {e}"))?;
        let tex = created.ok_or_else(|| String::from("cached texture None"))?;
        session.cached_tex = Some(tex.clone());
        Ok(tex)
    }

    unsafe fn ensure_staging_tex(
        session: &mut DuplSession,
        w: u32,
        h: u32,
    ) -> Result<ID3D11Texture2D, String> {
        if let Some(ref existing) = session.staging_tex {
            if session.staging_w == w && session.staging_h == h {
                return Ok(existing.clone());
            }
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut created: Option<ID3D11Texture2D> = None;
        session
            .device
            .CreateTexture2D(&desc, None, Some(&mut created))
            .map_err(|e| format!("CreateTexture2D staging: {e}"))?;
        let tex = created.ok_or_else(|| String::from("staging texture None"))?;
        session.staging_tex = Some(tex.clone());
        session.staging_w = w;
        session.staging_h = h;
        Ok(tex)
    }

    unsafe fn crop_and_publish(
        session: &mut DuplSession,
        main_hwnd: isize,
        target_rect: RECT,
        rect_gen: u64,
    ) -> Result<bool, String> {
        let Some(cached) = session.cached_tex.clone() else {
            return Ok(false);
        };
        let Some(crop) = clamp_capture_rect(target_rect, session.monitor_rect) else {
            return Ok(false);
        };
        let w = (crop.right - crop.left) as u32;
        let h = (crop.bottom - crop.top) as u32;
        if w == 0 || h == 0 {
            return Ok(false);
        }

        let staging = ensure_staging_tex(session, w, h)?;
        let src_left = (crop.left - session.monitor_rect.left) as u32;
        let src_top = (crop.top - session.monitor_rect.top) as u32;
        let box_region = D3D11_BOX {
            left: src_left,
            top: src_top,
            front: 0,
            right: src_left + w,
            bottom: src_top + h,
            back: 1,
        };
        session
            .context
            .CopySubresourceRegion(&staging, 0, 0, 0, 0, &cached, 0, Some(&box_region));

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        session
            .context
            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .map_err(|e| format!("Map staging: {e}"))?;

        let row_bytes = (w as usize) * 4;
        let pitch = mapped.RowPitch as usize;
        let mut pixels = vec![0u8; row_bytes * (h as usize)];
        let src_ptr = mapped.pData as *const u8;
        for y in 0..(h as usize) {
            let src_row = std::slice::from_raw_parts(src_ptr.add(y * pitch), row_bytes);
            let dst_row = &mut pixels[y * row_bytes..(y + 1) * row_bytes];
            dst_row.copy_from_slice(src_row);
            for chunk in dst_row.chunks_exact_mut(4) {
                chunk[3] = 0xFF;
            }
        }
        session.context.Unmap(&staging, 0);

        let snap = DesktopSnapshot {
            origin_x: crop.left,
            origin_y: crop.top,
            width: w as i32,
            height: h as i32,
            pixels,
        };
        if let Ok(mut slot) = frame_mutex().lock() {
            *slot = Some(snap);
        }
        let _ = PostMessageW(
            Some(HWND(main_hwnd as *mut c_void)),
            WM_APP_LIVE_FRAME,
            WPARAM(0),
            LPARAM(0),
        );
        session.has_sent_first = true;
        session.last_sent_gen = rect_gen;
        session.last_send_at = Instant::now();
        Ok(true)
    }

    fn worker_loop() {
        let mut session: Option<DuplSession> = None;
        let mut idle_since: Option<Instant> = None;

        loop {
            let (main_hwnd, active, target_rect, rect_gen) = match state_mutex().lock() {
                Ok(st) => (st.main_hwnd, st.active, st.target_rect, st.rect_gen),
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };

            if !active || main_hwnd == 0 || target_rect.is_none() {
                let start = *idle_since.get_or_insert_with(Instant::now);
                if session.is_some() && start.elapsed() >= IDLE_RELEASE_DELAY {
                    session = None;
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }

            idle_since = None;
            let Some(target_rect) = target_rect else {
                continue;
            };

            unsafe {
                let target_mon =
                    MonitorFromWindow(HWND(main_hwnd as *mut c_void), MONITOR_DEFAULTTONEAREST);
                let need_reinit = match &session {
                    None => true,
                    Some(s) => s.monitor != target_mon,
                };
                if need_reinit {
                    session = None;
                    match init_session_for_monitor(target_mon) {
                        Ok(s) => session = Some(s),
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
                        }
                    }
                }

                let Some(ref mut s) = session else {
                    continue;
                };

                let force = FORCE_REFRESH.swap(false, Ordering::Relaxed);
                let rect_dirty = !s.has_sent_first || s.last_sent_gen != rect_gen;
                let timeout_ms = if s.cached_tex.is_some()
                    && ((rect_dirty && s.last_send_at.elapsed() >= FRAME_MIN_INTERVAL) || force)
                {
                    0
                } else {
                    100
                };

                let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut resource: Option<IDXGIResource> = None;
                let acq = s
                    .dupl
                    .AcquireNextFrame(timeout_ms, &mut frame_info, &mut resource);

                match acq {
                    Ok(()) => {
                        let copy_ok = if let Some(res) = resource {
                            if let Ok(tex) = res.cast::<ID3D11Texture2D>() {
                                match ensure_cached_tex(s, &tex) {
                                    Ok(cached) => {
                                        s.context.CopyResource(&cached, &tex);
                                        true
                                    }
                                    Err(_) => false,
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        let _ = s.dupl.ReleaseFrame();

                        let has_new_content = frame_info.LastPresentTime != 0;
                        let throttle_ok =
                            s.last_send_at.elapsed() >= FRAME_MIN_INTERVAL || force;
                        if copy_ok && (has_new_content || rect_dirty || force) && throttle_ok {
                            if crop_and_publish(s, main_hwnd, target_rect, rect_gen).is_err() {
                                session = None;
                                std::thread::sleep(Duration::from_millis(200));
                            }
                        }
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                        if (rect_dirty || force) && s.cached_tex.is_some() {
                            if crop_and_publish(s, main_hwnd, target_rect, rect_gen).is_err() {
                                session = None;
                                std::thread::sleep(Duration::from_millis(200));
                            }
                        }
                    }
                    Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => {
                        session = None;
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    Err(_) => {
                        session = None;
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_capture_padded_bounds_unions_windows_and_adds_padding() {
        let rects = [
            RECT {
                left: 100,
                top: 200,
                right: 400,
                bottom: 500,
            },
            RECT {
                left: 350,
                top: 150,
                right: 650,
                bottom: 420,
            },
        ];
        let out = compute_padded_bounds(&rects, 96).expect("bounds");
        assert_eq!(out.left, 4);
        assert_eq!(out.top, 54);
        assert_eq!(out.right, 746);
        assert_eq!(out.bottom, 596);
        assert!(compute_padded_bounds(&[], 96).is_none());
    }

    #[test]
    fn live_capture_clamp_rect_handles_negative_multimonitor_coords() {
        let virtual_bounds = RECT {
            left: -1920,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let target = RECT {
            left: -2000,
            top: -50,
            right: -1500,
            bottom: 400,
        };
        let clamped = clamp_capture_rect(target, virtual_bounds).expect("clamped");
        assert_eq!(clamped.left, -1920);
        assert_eq!(clamped.top, 0);
        assert_eq!(clamped.right, -1500);
        assert_eq!(clamped.bottom, 400);

        let outside = RECT {
            left: 2000,
            top: 0,
            right: 2200,
            bottom: 100,
        };
        assert!(clamp_capture_rect(outside, virtual_bounds).is_none());
    }
}
