//! This computer. Disk is that of the user's folder, where Ollama keeps its models. A value that cannot be read
//! blocks nothing: free disk is then the largest number.

use dbsc_core::{Machine, MachineInfo};

pub struct SystemMachine;

impl Machine for SystemMachine {
    fn read(&self) -> MachineInfo {
        MachineInfo {
            memory_gb: system::memory_bytes() as f64 / (1u64 << 30) as f64,
            cores: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
            free_disk_bytes: system::free_disk_bytes().unwrap_or(u64::MAX),
        }
    }
}

#[cfg(unix)]
mod system {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStringExt;

    pub(super) fn memory_bytes() -> u64 {
        // SAFETY: `sysconf` only reads its argument.
        let (pages, size) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
        u64::try_from(pages).unwrap_or(0).saturating_mul(u64::try_from(size).unwrap_or(0))
    }

    #[allow(clippy::unnecessary_cast)] // the field types differ between systems
    pub(super) fn free_disk_bytes() -> Option<u64> {
        let home = CString::new(std::env::var_os("HOME")?.into_vec()).ok()?;
        // SAFETY: `statvfs` is plain data, `home` is a terminated string, and both live through the call.
        let mut found: libc::statvfs = unsafe { std::mem::zeroed() };
        let read = unsafe { libc::statvfs(home.as_ptr(), &mut found) };
        (read == 0).then(|| (found.f_bavail as u64).saturating_mul(found.f_frsize as u64))
    }
}

#[cfg(windows)]
mod system {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    pub(super) fn memory_bytes() -> u64 {
        // SAFETY: plain data whose size field is set before the call, as the function asks.
        let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        let read = unsafe { GlobalMemoryStatusEx(&mut status) };
        if read == 0 { 0 } else { status.ullTotalPhys }
    }

    pub(super) fn free_disk_bytes() -> Option<u64> {
        let home: Vec<u16> = std::env::var_os("USERPROFILE")?.encode_wide().chain([0]).collect();
        let mut free = 0u64;
        // SAFETY: `home` is terminated, `free` lives through the call, and the two other results are not asked for.
        let read = unsafe { GetDiskFreeSpaceExW(home.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (read != 0).then_some(free)
    }
}
