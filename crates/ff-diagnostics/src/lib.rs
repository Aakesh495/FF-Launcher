use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use ff_core::CoreResult;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtualizationSupport {
    UnknownRequiresProbe,
    Supported,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolAvailability {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostDiagnostics {
    pub os_name: String,
    pub os_build: String,
    pub cpu_arch: String,
    pub cpu_logical_cores: usize,
    pub cpu_identifier: Option<String>,
    pub total_memory_mb: Option<u64>,
    pub available_memory_mb: Option<u64>,
    pub virtualization_support: VirtualizationSupport,
    pub qemu_system: ToolAvailability,
    pub qemu_img: ToolAvailability,
    pub adb: ToolAvailability,
    pub notes: Vec<String>,
}

/// Probes real, locally observable host OS/CPU/memory/WHPX/toolchain state
/// without fabricating unavailable sensor metrics.
pub fn collect_host_diagnostics() -> CoreResult<HostDiagnostics> {
    let cpu_logical_cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let cpu_identifier = std::env::var("PROCESSOR_IDENTIFIER").ok();
    let (total_memory_mb, available_memory_mb) = query_memory_mb();
    let (os_name, os_build) = query_os_info();
    let (virtualization_support, virt_note) = probe_whpx_capability();

    let qemu_system = probe_tool(
        "qemu-system-x86_64.exe",
        &[
            r"D:\Aakesh\Tools\qemu\qemu-system-x86_64.exe",
            r"C:\Program Files\qemu\qemu-system-x86_64.exe",
        ],
        "--version",
    );
    let qemu_img = probe_tool(
        "qemu-img.exe",
        &[
            r"D:\Aakesh\Tools\qemu\qemu-img.exe",
            r"C:\Program Files\qemu\qemu-img.exe",
        ],
        "--version",
    );
    let adb = probe_tool(
        "adb.exe",
        &[r"D:\Aakesh\Tools\platform-tools\adb.exe"],
        "version",
    );

    let mut notes = vec![virt_note];
    notes.push(
        "GPU model, VRAM, and active sensor telemetry are handled by Phase 9 performance probes."
            .to_string(),
    );

    Ok(HostDiagnostics {
        os_name,
        os_build,
        cpu_arch: std::env::consts::ARCH.to_string(),
        cpu_logical_cores,
        cpu_identifier,
        total_memory_mb,
        available_memory_mb,
        virtualization_support,
        qemu_system,
        qemu_img,
        adb,
        notes,
    })
}

pub fn find_tool_path(exe_name: &str, known_paths: &[&str]) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for candidate in known_paths {
        let path = Path::new(candidate);
        if path.is_file() {
            return Some(path.to_path_buf());
        }
    }

    None
}

fn probe_tool(exe_name: &str, known_paths: &[&str], version_arg: &str) -> ToolAvailability {
    let Some(path) = find_tool_path(exe_name, known_paths) else {
        return ToolAvailability {
            found: false,
            path: None,
            version: None,
        };
    };

    let version = Command::new(&path)
        .arg(version_arg)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .map(|line| line.trim().to_string())
                .filter(|s| !s.is_empty())
        });

    ToolAvailability {
        found: true,
        path: Some(path.display().to_string()),
        version,
    }
}

#[cfg(windows)]
fn query_os_info() -> (String, String) {
    let os_env = std::env::var("OS").unwrap_or_else(|_| "Windows".to_string());
    (os_env, "Windows x64".to_string())
}

#[cfg(not(windows))]
fn query_os_info() -> (String, String) {
    (std::env::consts::OS.to_string(), "non-windows".to_string())
}

#[cfg(windows)]
fn probe_whpx_capability() -> (VirtualizationSupport, String) {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(lpLibFileName: *const u8) -> *mut c_void;
        fn GetProcAddress(hModule: *mut c_void, lpProcName: *const u8) -> *mut c_void;
        fn FreeLibrary(hLibModule: *mut c_void) -> i32;
    }

    type WhvGetCapabilityFn = unsafe extern "system" fn(u32, *mut u32, u32, *mut u32) -> i32;

    // SAFETY: Loading WinHvPlatform.dll dynamically with static nul-terminated C strings avoids
    // hard load-time failure on Windows builds lacking the WHPX feature DLL.
    unsafe {
        let module = LoadLibraryA(c"WinHvPlatform.dll".as_ptr().cast());
        if module.is_null() {
            return (
                VirtualizationSupport::Unsupported,
                "WinHvPlatform.dll is not available; enable 'Windows Hypervisor Platform' in Windows Features.".to_string(),
            );
        }

        let proc = GetProcAddress(module, c"WHvGetCapability".as_ptr().cast());
        if proc.is_null() {
            FreeLibrary(module);
            return (
                VirtualizationSupport::UnknownRequiresProbe,
                "WinHvPlatform.dll loaded, but WHvGetCapability symbol was not exported."
                    .to_string(),
            );
        }

        let get_cap: WhvGetCapabilityFn = std::mem::transmute(proc);
        let mut present: u32 = 0;
        let mut written: u32 = 0;
        // WHvCapabilityCodeHypervisorPresent = 0
        let hr = get_cap(0, &mut present, 4, &mut written);
        FreeLibrary(module);

        if hr >= 0 && present != 0 {
            (
                VirtualizationSupport::Supported,
                "Windows Hypervisor Platform (WHPX) is enabled and operational (HypervisorPresent = 1).".to_string(),
            )
        } else {
            (
                VirtualizationSupport::Unsupported,
                format!(
                    "WHPX is currently disabled or unsupported by firmware/OS (hr=0x{:08x}, present={present}).",
                    hr as u32
                ),
            )
        }
    }
}

#[cfg(not(windows))]
fn probe_whpx_capability() -> (VirtualizationSupport, String) {
    (
        VirtualizationSupport::Unsupported,
        "WHPX is only supported on Windows hosts.".to_string(),
    )
}

#[cfg(windows)]
fn query_memory_mb() -> (Option<u64>, Option<u64>) {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct MemoryStatusEx {
        dwLength: u32,
        dwMemoryLoad: u32,
        ullTotalPhys: u64,
        ullAvailPhys: u64,
        ullTotalPageFile: u64,
        ullAvailPageFile: u64,
        ullTotalVirtual: u64,
        ullAvailVirtual: u64,
        ullAvailExtendedVirtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lpBuffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        dwLength: std::mem::size_of::<MemoryStatusEx>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };

    // SAFETY: `status.dwLength` is initialized to the exact struct size as required by Win32.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status as *mut MemoryStatusEx) };
    if ok != 0 {
        const MB: u64 = 1024 * 1024;
        (
            Some(status.ullTotalPhys / MB),
            Some(status.ullAvailPhys / MB),
        )
    } else {
        (None, None)
    }
}

#[cfg(not(windows))]
fn query_memory_mb() -> (Option<u64>, Option<u64>) {
    (None, None)
}

/// Queries available free disk space in MiB for `path` (walking up to the nearest
/// existing ancestor if `path` has not been created yet).
#[cfg(windows)]
pub fn query_free_disk_mb(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }

    let mut target = path;
    while !target.exists() {
        let Some(parent) = target.parent() else {
            break;
        };
        if parent.as_os_str().is_empty() {
            break;
        }
        target = parent;
    }

    let wide: Vec<u16> = target
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;

    // SAFETY: `wide` is null-terminated UTF-16 and output pointers are valid stack locals.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut avail as *mut u64,
            &mut total as *mut u64,
            &mut free as *mut u64,
        )
    };
    if ok != 0 {
        Some(avail / (1024 * 1024))
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn query_free_disk_mb(_path: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_non_zero_logical_cores() {
        let diag = collect_host_diagnostics().expect("diagnostics should collect");
        assert!(diag.cpu_logical_cores >= 1);
        assert!(!diag.cpu_arch.is_empty());
        #[cfg(windows)]
        assert!(diag.total_memory_mb.unwrap_or(0) > 0);
    }
}
