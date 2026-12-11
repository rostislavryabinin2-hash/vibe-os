#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win_impl {
    use std::path::PathBuf;
    use vibe_os::sys::optimizer::{load_restore_state, restore_windows_from_state};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };

    fn parse_args() -> Option<(u32, PathBuf)> {
        let mut args = std::env::args().skip(1);
        let mut pid: Option<u32> = None;
        let mut state: Option<PathBuf> = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--pid" => {
                    pid = args.next().and_then(|s| s.parse::<u32>().ok());
                }
                "--state" => {
                    state = args.next().map(PathBuf::from);
                }
                _ => {}
            }
        }
        Some((pid?, state?))
    }

    pub fn run() {
        let Some((parent_pid, state_path)) = parse_args() else {
            return;
        };

        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) {
                let _ = WaitForSingleObject(handle, INFINITE);
                let _ = CloseHandle(handle);
            }
        }

        let needs_restore = match load_restore_state(&state_path) {
            Ok(st) => !st.clean_exit,
            Err(_) => true,
        };

        if needs_restore {
            let _ = restore_windows_from_state(&state_path);
        }
    }
}

fn main() {
    #[cfg(windows)]
    win_impl::run();
}
