#[cfg(windows)]
pub fn suspend_or_resume_process(pid: u32, suspend: bool) {
    if pid == 0 {
        return;
    }
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, NTSTATUS};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SUSPEND_RESUME};

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(process_handle: HANDLE) -> NTSTATUS;
        fn NtResumeProcess(process_handle: HANDLE) -> NTSTATUS;
    }

    unsafe {
        let handle = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
        if !handle.is_null() {
            if suspend {
                NtSuspendProcess(handle);
            } else {
                NtResumeProcess(handle);
            }
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
pub fn suspend_or_resume_process(pid: u32, suspend: bool) {
    if pid == 0 {
        return;
    }
    let sig = if suspend { "-STOP" } else { "-CONT" };
    let _ = std::process::Command::new("kill")
        .args([sig, &pid.to_string()])
        .spawn();
}

pub fn trigger_system_sleep() -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32.exe")
            .args(["powrprof.dll,SetSuspendState", "0,1,0"])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("pmset")
            .args(["sleepnow"])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("systemctl")
            .args(["suspend"])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
