use gpui::{App, Window};

pub fn forward_activation(invitation: Option<&str>) -> bool {
    #[cfg(windows)]
    {
        use std::{
            fs::OpenOptions,
            io::Write as _,
            thread,
            time::{Duration, Instant},
        };

        const PIPE: &str = r"\\.\pipe\Inari.DeviceCenter.Activation";
        let started = Instant::now();
        loop {
            match OpenOptions::new()
                .write(true)
                .open(PIPE)
            {
                Ok(mut pipe) => {
                    let message_type = u8::from(invitation.is_some());
                    if pipe.write_all(&[message_type]).is_err() {
                        return false;
                    }
                    if let Some(invitation) = invitation
                        && pipe
                            .write_all(invitation.as_bytes())
                            .is_err()
                    {
                        return false;
                    }
                    return pipe.flush().is_ok();
                },
                Err(_) if started.elapsed() < Duration::from_millis(180) => {
                    thread::sleep(Duration::from_millis(30));
                },
                Err(_) => return false,
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = invitation;
        false
    }
}

pub fn hide_window(window: &mut Window, cx: &mut App) {
    hide_window_on_platform(window, cx);
}

#[cfg(windows)]
fn hide_window_on_platform(window: &mut Window, _: &mut App) {
    if let Some(handle) = windows_handle(window) {
        // SAFETY: `handle` belongs to the live GPUI window borrowed for this call, and
        // ShowWindow rejects a stale handle with an error.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                handle,
                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
        return;
    }
    window.minimize_window();
}

#[cfg(target_os = "macos")]
fn hide_window_on_platform(_: &mut Window, cx: &mut App) {
    cx.hide();
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn hide_window_on_platform(window: &mut Window, _: &mut App) {
    window.minimize_window();
}

pub fn show_window(window: &mut Window, cx: &mut App) {
    #[cfg(windows)]
    if let Some(handle) = windows_handle(window) {
        // SAFETY: `handle` belongs to the live GPUI window borrowed for this call, and
        // ShowWindow rejects a stale handle with an error.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                handle,
                windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
            );
        }
    }

    cx.activate(true);
    window.activate_window();
}

pub fn start_window_drag(window: &Window) {
    start_window_drag_on_platform(window);
}

#[cfg(windows)]
fn start_window_drag_on_platform(window: &Window) {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::ReleaseCapture,
            WindowsAndMessaging::{HTCAPTION, IsZoomed, PostMessageW, WM_NCLBUTTONDOWN},
        },
    };

    let Some(handle) = windows_handle(window) else {
        return;
    };

    // SAFETY: `handle` belongs to the live GPUI window borrowed for this call. Each call
    // below takes the handle by value and fails on a stale one, and the
    // message parameters are plain integers.
    unsafe {
        // A maximised window cannot be moved, so Windows discards the caption
        // press and the titlebar reads as dead rather than as refusing. The
        // shell's own answer is to restore the window and carry on dragging it
        // from under the pointer, which is what this reproduces: without it a
        // maximised window is the one state where the titlebar does nothing.
        if IsZoomed(handle).as_bool() {
            restore_under_pointer(handle);
        }

        let _ = ReleaseCapture();
        // Posted, not sent: SendMessage would start the modal move loop
        // inside this dispatch, and the loop pumps messages — a pending task
        // wakes and re-borrows the app mid-dispatch, which panics. Posting
        // queues the caption press for the next pump iteration, where the
        // loop starts on a clean stack.
        let _ = PostMessageW(Some(handle), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
    }
}

// Only Windows needs the nudge. macOS drags through the native title bar,
// and Linux drags through TitleBar's deferred `start_window_move`.
#[cfg(not(windows))]
fn start_window_drag_on_platform(_: &Window) {}

/// Restore a maximised window so the pointer keeps its grip on the titlebar.
///
/// Restoring alone would drop the window back at wherever it last was, which
/// may be nowhere near the pointer — the drag then starts with the window
/// jumping out from under the hand holding it. Keeping the pointer at the same
/// fraction along the titlebar is what makes the restore feel like part of the
/// drag rather than an event of its own.
#[cfg(windows)]
fn restore_under_pointer(handle: windows::Win32::Foundation::HWND) {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        UI::WindowsAndMessaging::{
            GetCursorPos, GetWindowRect, SW_RESTORE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
            SetWindowPos, ShowWindow,
        },
    };

    let mut cursor = POINT::default();
    let mut maximised = RECT::default();
    // SAFETY: both out-parameters are live locals, and GetWindowRect rejects a
    // stale handle with an error.
    let measured = unsafe {
        GetCursorPos(&mut cursor).is_ok() && GetWindowRect(handle, &mut maximised).is_ok()
    };
    if !measured {
        // SAFETY: ShowWindow takes the handle by value and rejects a stale one.
        unsafe {
            let _ = ShowWindow(handle, SW_RESTORE);
        }
        return;
    }

    let width = (maximised.right - maximised.left).max(1);
    let grip = (cursor.x - maximised.left) as f32 / width as f32;
    let depth = cursor.y - maximised.top;

    // SAFETY: ShowWindow takes the handle by value and rejects a stale one.
    unsafe {
        let _ = ShowWindow(handle, SW_RESTORE);
    }

    let mut restored = RECT::default();
    // SAFETY: `restored` is a live local, and GetWindowRect rejects a stale
    // handle with an error.
    if unsafe { GetWindowRect(handle, &mut restored) }.is_err() {
        return;
    }
    let restored_width = restored.right - restored.left;
    // SAFETY: SetWindowPos takes every argument by value, accepts no insert-after
    // window, and rejects a stale handle.
    unsafe {
        let _ = SetWindowPos(
            handle,
            None,
            cursor.x - (grip * restored_width as f32) as i32,
            cursor.y - depth,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

#[cfg(all(windows, not(test)))]
fn windows_handle(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::RawWindowHandle;

    let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(windows::Win32::Foundation::HWND(handle.hwnd.get() as *mut std::ffi::c_void))
}

// GPUI test windows have no native operating-system handle.
#[cfg(all(windows, test))]
fn windows_handle(_: &Window) -> Option<windows::Win32::Foundation::HWND> {
    None
}
