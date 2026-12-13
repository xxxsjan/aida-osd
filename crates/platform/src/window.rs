use raw_window_handle::{RawWindowHandle, Win32WindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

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
