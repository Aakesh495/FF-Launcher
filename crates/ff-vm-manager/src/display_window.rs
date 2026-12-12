use ff_core::{AppError, CoreResult};

#[derive(Debug, Clone)]
pub struct DisplayWindowSavedState {
    pub hwnd: isize,
    pub prev_style: i32,
    pub prev_rect: [i32; 4],
    pub is_fullscreen: bool,
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::c_void;

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const GW_OWNER: u32 = 4;
    const GWL_STYLE: i32 = -16;
    const WS_OVERLAPPEDWINDOW_MASK: i32 = 0x00CF_0000u32 as i32;
    const WS_POPUP_MASK: i32 = 0x8000_0000u32 as i32;
    const SW_RESTORE: i32 = 9;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const SWP_NOOWNERZORDER: u32 = 0x0200;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
        fn Process32FirstW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(hSnapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(hObject: isize) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(lpEnumFunc: extern "system" fn(isize, isize) -> i32, lParam: isize) -> i32;
        fn GetWindowThreadProcessId(hWnd: isize, lpdwProcessId: *mut u32) -> u32;
        fn GetWindow(hWnd: isize, uCmd: u32) -> isize;
        fn IsWindowVisible(hWnd: isize) -> i32;
        fn IsWindow(hWnd: isize) -> i32;
        fn GetWindowRect(hWnd: isize, lpRect: *mut Rect) -> i32;
        fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
        fn SetForegroundWindow(hWnd: isize) -> i32;
        fn GetWindowLongW(hWnd: isize, nIndex: i32) -> i32;
        fn SetWindowLongW(hWnd: isize, nIndex: i32, dwNewLong: i32) -> i32;
        fn MonitorFromWindow(hwnd: isize, dwFlags: u32) -> *mut c_void;
        fn GetMonitorInfoW(hMonitor: *mut c_void, lpmi: *mut MonitorInfo) -> i32;
        fn SetWindowPos(
            hWnd: isize,
            hWndInsertAfter: isize,
            X: i32,
            Y: i32,
            cx: i32,
            cy: i32,
            uFlags: u32,
        ) -> i32;
    }

    fn collect_process_tree_pids(root_pid: u32) -> Vec<u32> {
        let mut pairs = Vec::new();
        // SAFETY: TH32CS_SNAPPROCESS returns an OS snapshot handle closed below before return.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == -1 || snap == 0 {
            return vec![root_pid];
        }

        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        // SAFETY: `entry.dw_size` matches struct layout; reads until Process32NextW returns 0.
        unsafe {
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    pairs.push((entry.th32_process_id, entry.th32_parent_process_id));
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        let mut pids = vec![root_pid];
        loop {
            let mut added = false;
            for &(pid, parent) in &pairs {
                if pids.contains(&parent) && !pids.contains(&pid) {
                    pids.push(pid);
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        pids
    }

    struct EnumSearch<'a> {
        pids: &'a [u32],
        found: Option<isize>,
    }

    extern "system" fn enum_window_cb(hwnd: isize, lparam: isize) -> i32 {
        // SAFETY: `lparam` is a valid pointer to `EnumSearch` stack struct for EnumWindows duration.
        let search = unsafe { &mut *(lparam as *mut EnumSearch<'_>) };
        let mut pid: u32 = 0;
        // SAFETY: `pid` is a valid mutable stack u32.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if !search.pids.contains(&pid) {
            return 1;
        }
        // SAFETY: Win32 HWND query APIs tolerate valid top-level handles passed by EnumWindows.
        let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
        if owner != 0 {
            return 1;
        }
        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let has_rect = unsafe { GetWindowRect(hwnd, &mut rect) } != 0;
        let area_ok =
            has_rect && (rect.right - rect.left) >= 120 && (rect.bottom - rect.top) >= 120;
        if visible && area_ok {
            search.found = Some(hwnd);
            return 0;
        }
        1
    }

    pub fn find_display_hwnd(root_pid: u32) -> Option<isize> {
        let pids = collect_process_tree_pids(root_pid);
        let mut search = EnumSearch {
            pids: &pids,
            found: None,
        };
        let ptr = (&mut search as *mut EnumSearch<'_>) as isize;
        // SAFETY: `enum_window_cb` reads `&mut EnumSearch` synchronously during EnumWindows.
        unsafe {
            EnumWindows(enum_window_cb, ptr);
        }
        search.found
    }

    pub fn focus_display_window(root_pid: u32) -> CoreResult<isize> {
        let hwnd = find_display_hwnd(root_pid).ok_or_else(|| {
            AppError::runtime("Android display window is not active or still initializing")
        })?;
        // SAFETY: `hwnd` was returned directly from EnumWindows above.
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
        Ok(hwnd)
    }

    pub fn set_fullscreen(
        saved: &mut Option<DisplayWindowSavedState>,
        root_pid: u32,
        enable: bool,
    ) -> CoreResult<bool> {
        if enable {
            if let Some(current) = saved.as_ref() {
                // SAFETY: Check whether cached HWND is still valid before reuse.
                if current.is_fullscreen && unsafe { IsWindow(current.hwnd) } != 0 {
                    return Ok(true);
                }
            }
            let hwnd = find_display_hwnd(root_pid).ok_or_else(|| {
                AppError::runtime("Android display window is not open for fullscreen toggle")
            })?;
            let mut rect = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            // SAFETY: Valid Win32 window queries for verified live HWND.
            let prev_style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
            let got_rect = unsafe { GetWindowRect(hwnd, &mut rect) } != 0;
            if !got_rect {
                return Err(AppError::runtime(
                    "failed reading Android display window bounds",
                ));
            }
            let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            let mut mi = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                rc_monitor: Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                rc_work: Rect {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                dw_flags: 0,
            };
            if hmon.is_null() || unsafe { GetMonitorInfoW(hmon, &mut mi) } == 0 {
                return Err(AppError::runtime("failed querying target monitor bounds"));
            }
            let new_style = (prev_style & !WS_OVERLAPPEDWINDOW_MASK) | WS_POPUP_MASK;
            let width = mi.rc_monitor.right - mi.rc_monitor.left;
            let height = mi.rc_monitor.bottom - mi.rc_monitor.top;
            // SAFETY: Restyles top-level emulator Qt window to borderless monitor fullscreen.
            unsafe {
                SetWindowLongW(hwnd, GWL_STYLE, new_style);
                SetWindowPos(
                    hwnd,
                    0,
                    mi.rc_monitor.left,
                    mi.rc_monitor.top,
                    width,
                    height,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                SetForegroundWindow(hwnd);
            }
            *saved = Some(DisplayWindowSavedState {
                hwnd,
                prev_style,
                prev_rect: [rect.left, rect.top, rect.right, rect.bottom],
                is_fullscreen: true,
            });
            Ok(true)
        } else {
            let Some(prev) = saved.take() else {
                if let Some(hwnd) = find_display_hwnd(root_pid) {
                    // SAFETY: Valid Win32 HWND restore call.
                    unsafe {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                }
                return Ok(false);
            };
            // SAFETY: Verifies saved HWND is still a live OS window before restoring non-fullscreen style.
            if unsafe { IsWindow(prev.hwnd) } != 0 {
                let [l, t, r, b] = prev.prev_rect;
                // SAFETY: `prev.hwnd` passed `IsWindow` immediately above; dimensions are clamped above 320x240.
                unsafe {
                    SetWindowLongW(prev.hwnd, GWL_STYLE, prev.prev_style);
                    SetWindowPos(
                        prev.hwnd,
                        0,
                        l,
                        t,
                        (r - l).max(320),
                        (b - t).max(240),
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                    );
                    ShowWindow(prev.hwnd, SW_RESTORE);
                }
            }
            Ok(false)
        }
    }
}

#[cfg(windows)]
pub use win32::{find_display_hwnd, focus_display_window, set_fullscreen};

#[cfg(not(windows))]
pub fn find_display_hwnd(_root_pid: u32) -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub fn focus_display_window(_root_pid: u32) -> CoreResult<isize> {
    Err(AppError::runtime("display window control requires Windows"))
}

#[cfg(not(windows))]
pub fn set_fullscreen(
    _saved: &mut Option<DisplayWindowSavedState>,
    _root_pid: u32,
    _enable: bool,
) -> CoreResult<bool> {
    Err(AppError::runtime(
        "display fullscreen toggle requires Windows",
    ))
}
