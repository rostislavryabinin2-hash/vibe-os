use crate::config::{AppId, VibeConfig};
use crate::sys::installer::{active_variant_for_spec, resolve_installed_exe};
use std::io;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    DesktopHome,
    Focus(AppId),
    Split6535(AppId, AppId),
    Split5050(AppId, AppId),
    HappFloat,
}

pub fn compute_layout_rects(
    preset: LayoutPreset,
    screen: Rect,
    hud_inset_top: i32,
    gap_px: i32,
) -> Vec<(AppId, Rect)> {
    let top = screen.y + hud_inset_top.max(0);
    let usable_h = (screen.h - hud_inset_top.max(0)).max(200);
    let x0 = screen.x + gap_px;
    let y0 = top + gap_px;
    let full_w = (screen.w - gap_px * 2).max(200);
    let full_h = (usable_h - gap_px * 2).max(200);

    match preset {
        LayoutPreset::DesktopHome => Vec::new(),
        LayoutPreset::Focus(app) => vec![(
            app,
            Rect {
                x: x0,
                y: y0,
                w: full_w,
                h: full_h,
            },
        )],
        LayoutPreset::Split6535(left, right) => {
            let left_w = ((full_w - gap_px) as f32 * 0.65).round() as i32;
            let right_w = (full_w - gap_px - left_w).max(200);
            vec![
                (
                    left,
                    Rect {
                        x: x0,
                        y: y0,
                        w: left_w,
                        h: full_h,
                    },
                ),
                (
                    right,
                    Rect {
                        x: x0 + left_w + gap_px,
                        y: y0,
                        w: right_w,
                        h: full_h,
                    },
                ),
            ]
        }
        LayoutPreset::Split5050(left, right) => {
            let half_w = (full_w - gap_px) / 2;
            let right_w = full_w - gap_px - half_w;
            vec![
                (
                    left,
                    Rect {
                        x: x0,
                        y: y0,
                        w: half_w,
                        h: full_h,
                    },
                ),
                (
                    right,
                    Rect {
                        x: x0 + half_w + gap_px,
                        y: y0,
                        w: right_w,
                        h: full_h,
                    },
                ),
            ]
        }
        LayoutPreset::HappFloat => {
            let w = 440.min(full_w);
            let h = 680.min(full_h);
            vec![(
                AppId::Happ,
                Rect {
                    x: screen.x + screen.w - w - gap_px - 16,
                    y: y0 + 16,
                    w,
                    h,
                },
            )]
        }
    }
}

fn find_wmctrl_window_for_exe(exe_stem_lower: &str) -> Option<String> {
    let out = Command::new("wmctrl").args(["-lpx"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    for line in txt.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains(exe_stem_lower)
            && let Some(wid) = line.split_whitespace().next()
        {
            return Some(wid.to_string());
        }
    }
    None
}

fn snap_x11_window(wid: &str, rect: Rect) {
    let _ = Command::new("wmctrl")
        .args([
            "-i",
            "-r",
            wid,
            "-b",
            "remove,maximized_vert,maximized_horz",
        ])
        .status();
    let geom = format!("0,{},{},{},{}", rect.x, rect.y, rect.w, rect.h);
    let _ = Command::new("wmctrl")
        .args(["-i", "-r", wid, "-e", &geom])
        .status();
    let _ = Command::new("wmctrl").args(["-i", "-a", wid]).status();
}

pub fn launch_app(cfg: &VibeConfig, id: AppId, extra_arg: Option<&str>) -> io::Result<()> {
    let spec = cfg
        .app(id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "App not found in config"))?;
    let exe = resolve_installed_exe(spec).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not installed", spec.label),
        )
    })?;
    let variant = active_variant_for_spec(spec);

    if variant.is_cli {
        let mut cmd = Command::new("alacritty");
        cmd.arg("-e").arg(&exe);
        if let Some(arg) = extra_arg {
            cmd.arg(arg);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        return Ok(());
    }

    let mut cmd = Command::new(&exe);
    if id == AppId::Gemini {
        // Launch Desktop AI as a clean standalone Chromium app window
        let url = variant.official_page_url;
        cmd.arg(format!("--app={}", url));
    } else if !spec.args.is_empty() {
        cmd.args(&spec.args);
    }
    if let Some(arg) = extra_arg {
        cmd.arg(arg);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

pub fn apply_layout(cfg: &VibeConfig, preset: LayoutPreset, screen: Rect) -> io::Result<()> {
    let targets = compute_layout_rects(preset, screen, 0, 8);
    for (app_id, rect) in targets {
        let Some(spec) = cfg.app(app_id) else {
            continue;
        };
        let variant = active_variant_for_spec(spec);
        let stem = variant.exe_name.to_ascii_lowercase();
        if let Some(wid) = find_wmctrl_window_for_exe(&stem) {
            snap_x11_window(&wid, rect);
        } else {
            launch_app(cfg, app_id, None)?;
            std::thread::Builder::new()
                .name("vibe-x11-snap".into())
                .spawn(move || {
                    for _ in 0..24 {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        if let Some(wid) = find_wmctrl_window_for_exe(&stem) {
                            snap_x11_window(&wid, rect);
                            break;
                        }
                    }
                })
                .ok();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linux_tiling_layout_rects() {
        let screen = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        let split = compute_layout_rects(
            LayoutPreset::Split6535(AppId::Antigravity, AppId::Chrome),
            screen,
            0,
            8,
        );
        assert_eq!(split.len(), 2);
        assert!(split[0].1.w > split[1].1.w);
    }
}
