//! Process control for download jobs: pause/resume and termination.

#[cfg(windows)]
mod ntdll {
    extern "C" {
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        pub fn CloseHandle(handle: isize) -> i32;
        pub fn NtSuspendProcess(handle: isize) -> i32;
        pub fn NtResumeProcess(handle: isize) -> i32;
    }
}

#[cfg(windows)]
const PROCESS_SUSPEND_RESUME: u32 = 0x0800;

/// Every pid in the tree rooted at `root`, root first. yt-dlp spawns ffmpeg
/// and a PyInstaller helper, so suspending only the parent is not enough.
#[cfg(windows)]
fn process_tree(root: u32) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut children: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot != INVALID_HANDLE_VALUE {
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    children
                        .entry(entry.th32ParentProcessID)
                        .or_default()
                        .push(entry.th32ProcessID);
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
        }
    }

    let mut tree = vec![root];
    let mut index = 0;
    while index < tree.len() {
        if let Some(kids) = children.get(&tree[index]) {
            for kid in kids {
                if !tree.contains(kid) {
                    tree.push(*kid);
                }
            }
        }
        index += 1;
    }
    tree
}

#[cfg(windows)]
fn suspend_one(pid: u32, suspend: bool) -> std::io::Result<()> {
    unsafe {
        let handle = ntdll::OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
        if handle == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let result = if suspend {
            ntdll::NtSuspendProcess(handle)
        } else {
            ntdll::NtResumeProcess(handle)
        };
        ntdll::CloseHandle(handle);
        if result == 0 {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(result))
        }
    }
}

#[cfg(windows)]
pub(crate) fn suspend_process(pid: u32, suspend: bool) -> std::io::Result<()> {
    // Freeze the root first so it cannot spawn new children while the rest of
    // the tree is frozen; resume in reverse order for the same reason.
    let mut tree = process_tree(pid);
    if !suspend {
        tree.reverse();
    }
    let mut root_result = Ok(());
    for target in tree {
        let result = suspend_one(target, suspend);
        if target == pid {
            root_result = result;
        }
        // A child may have exited between the snapshot and the call.
    }
    root_result
}

#[cfg(not(windows))]
pub(crate) fn suspend_process(pid: u32, suspend: bool) -> std::io::Result<()> {
    let signal = if suspend { libc::SIGSTOP } else { libc::SIGCONT };
    // The job runs in its own process group, so negative pid reaches the
    // whole tree.
    let result = unsafe { libc::kill(-(pid as libc::pid_t), signal) };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(windows)]
pub(crate) fn kill_process(pid: u32) {
    // Terminate the whole tree. Killing only the parent leaves ffmpeg and the
    // PyInstaller child running.
    let mut command = std::process::Command::new("taskkill");
    command
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    crate::ytdlp::hide_console_std(&mut command);
    let _ = command.status();
}

#[cfg(not(windows))]
pub(crate) fn kill_process(pid: u32) {
    unsafe {
        libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn process_tree_contains_the_root_without_duplicates() {
        let root = std::process::id();
        let tree = process_tree(root);
        assert!(tree.contains(&root));
        let unique: std::collections::HashSet<u32> = tree.iter().copied().collect();
        assert_eq!(unique.len(), tree.len());
    }
}
