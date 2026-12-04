# Contributing to VibeOS

Thanks for checking out VibeOS! Pull requests, bug reports, new verified `winget` catalog entries, and performance optimizations are very welcome.

## Development Setup

Requirements:
- Windows 10/11 x64
- Rust toolchain (Edition 2024, `rustup update stable`)

```powershell
# Check formatting & lints (CI enforces zero warnings)
cargo clippy --all-targets -- -W clippy::all

# Run unit tests
cargo test

# Run in Safe Mode (windowed, no Admin, safe to test alongside VS Code)
cargo run -- --safe --windowed
```

## Good First Contributions

- **App Catalog (`src/sys/installer.rs`)**: Suggest or add developer tools / editors / AI clients with verified `winget` IDs (please verify locally with `winget show --id <ID> --exact`).
- **GPU / Memory optimization (`src/engine/`)**: Help lower DX12 `PrivateMemorySize` commit even further on integrated GPUs.
- **Multi-monitor & HiDPI polish (`src/wm/tiling.rs`, `src/ui/spine.rs`)**: Improve tiling behavior across mixed-DPI setups.

## Pull Request Checklist

1. `cargo clippy --all-targets -- -W clippy::all` passes with 0 warnings.
2. `cargo test` passes completely.
3. No personal configs, credentials, or machine-specific paths are committed.
4. UI changes include a screenshot (Safe Mode `--windowed` works great).
