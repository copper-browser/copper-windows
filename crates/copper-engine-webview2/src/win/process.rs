//! A page's process, as the Task Manager looks at it (Mac `Heat.processCPU`):
//! the CPU it has used. The process is the renderer
//! [`copper_engine::Weight`] names for the page.

use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Seconds of CPU (kernel and user) process `pid` has used so far.
pub fn cpu_seconds(pid: u32) -> Option<f64> {
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // SAFETY: a handle opened here, read once and closed; the times are
    // out-parameters of the right type.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut made, mut ended, mut kernel, mut user) = Default::default();
        let ok = GetProcessTimes(handle, &mut made, &mut ended, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(handle);
        // FILETIME counts 100 ns.
        ok.then(|| (ticks(kernel) + ticks(user)) as f64 / 10_000_000.0)
    }
}
