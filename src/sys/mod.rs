#[cfg(windows)]
pub mod installer;
#[cfg(not(windows))]
#[path = "installer_linux.rs"]
pub mod installer;

#[cfg(windows)]
pub mod optimizer;
#[cfg(not(windows))]
#[path = "optimizer_linux.rs"]
pub mod optimizer;

pub mod ram_diet;

#[cfg(windows)]
pub mod telemetry;
#[cfg(not(windows))]
#[path = "telemetry_linux.rs"]
pub mod telemetry;
