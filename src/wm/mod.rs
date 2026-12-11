#[cfg(windows)]
pub mod tiling;
#[cfg(not(windows))]
#[path = "tiling_linux.rs"]
pub mod tiling;
