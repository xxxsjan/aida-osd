use raw_window_handle::{RawWindowHandle, Win32WindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, HRGN, RDW_FRAME, RDW_INVALIDATE, RedrawWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, HTCAPTION, HWND_TOPMOST, PostMessageW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WM_NCLBUTTONDOWN,
};

const WM_NCPAINT: u32 = 0x0085;
const WM_ERASEBKGND: u32 = 0x0014;
const FRAME_SUBCLASS_ID: usize = 1;

unsafe extern "system" fn transparent_frame_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if msg == WM_NCPAINT {
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

pub fn suppress_frame_paint(handle: RawWindowHandle) -> bool {
    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = handle else {
        return false;
    };
    let hwnd = HWND(hwnd.get() as *mut core::ffi::c_void);

    unsafe {
        if !SetWindowSubclass(hwnd, Some(transparent_frame_subclass), FRAME_SUBCLASS_ID, 0)
            .as_bool()
        {
            return false;
        }
        RedrawWindow(
            hwnd,
            None,
            HRGN(std::ptr::null_mut()),
            RDW_FRAME | RDW_INVALIDATE,
        )
        .as_bool()
    }
}

pub fn set_topmost(handle: RawWindowHandle) -> bool {
    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = handle else {
        return false;
    };

    unsafe {
        SetWindowPos(
            HWND(hwnd.get() as *mut core::ffi::c_void),
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}

/// 读取窗口客户区左上角的屏幕坐标（物理像素）。
pub fn client_origin(handle: RawWindowHandle) -> Option<(i32, i32)> {
    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = handle else {
        return None;
    };
    let hwnd = HWND(hwnd.get() as *mut core::ffi::c_void);

    unsafe {
        let mut point = POINT { x: 0, y: 0 };
        if !ClientToScreen(hwnd, &mut point).as_bool() {
            return None;
        }
        Some((point.x, point.y))
    }
}

/// 在保留窗口边框偏移的前提下平移窗口（像素为单位，屏幕坐标系）。
pub fn move_window_by(handle: RawWindowHandle, dx: i32, dy: i32) -> bool {
    if dx == 0 && dy == 0 {
        return true;
    }
    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = handle else {
        return false;
    };
    let hwnd = HWND(hwnd.get() as *mut core::ffi::c_void);

    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            rect.left + dx,
            rect.top + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}

/// 让系统接管一次窗口拖动（以标题栏方式移动），用于长条空白区域。
pub fn begin_window_drag(handle: RawWindowHandle) -> bool {
    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = handle else {
        return false;
    };
    let hwnd = HWND(hwnd.get() as *mut core::ffi::c_void);

    unsafe {
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let x = (cursor.x & 0xFFFF) as isize;
        let y = (cursor.y & 0xFFFF) as isize;

        let _ = ReleaseCapture();
        PostMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            WPARAM(HTCAPTION as usize),
            LPARAM((y << 16) | x),
        )
        .is_ok()
    }
}
