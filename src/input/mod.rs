#[cfg(windows)]
pub mod hooks;
#[cfg(not(windows))]
#[path = "hooks_linux.rs"]
pub mod hooks;
