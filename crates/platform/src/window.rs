use raw_window_handle::{RawWindowHandle, Win32WindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{HRGN, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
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
