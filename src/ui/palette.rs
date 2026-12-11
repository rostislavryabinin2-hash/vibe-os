use std::fs;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SHELL_PREFIX_COMMANDS: &[&str] = &[
    "git ", "cargo ", "npm ", "pnpm ", "npx ", "node ", "python ", "rustc ", "dir", "ls", "cd ",
    "mkdir ", "echo ",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteIntent {
    Empty,
    ShellCommand(String),
    SearchQuery(String),
}

pub fn parse_palette_input(raw: &str) -> PaletteIntent {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return PaletteIntent::Empty;
    }
    if let Some(rest) = trimmed.strip_prefix('>').or_else(|| trimmed.strip_prefix('!')) {
        let cmd = rest.trim();
        if cmd.is_empty() {
            return PaletteIntent::Empty;
        }
        return PaletteIntent::ShellCommand(cmd.to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if SHELL_PREFIX_COMMANDS
        .iter()
        .any(|p| lower == p.trim() || lower.starts_with(p))
    {
        return PaletteIntent::ShellCommand(trimmed.to_string());
    }
    PaletteIntent::SearchQuery(trimmed.to_string())
}

fn walk_search(dir: &Path, root: &Path, query_lower: &str, depth: usize, out: &mut Vec<String>, limit: usize) {
    if depth == 0 || out.len() >= limit {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if out.len() >= limit {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), ".git" | "target" | "node_modules" | ".next") {
            continue;
        }
        let path = entry.path();
        if name.to_ascii_lowercase().contains(query_lower) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            out.push(rel);
        }
        if path.is_dir() {
            walk_search(&path, root, query_lower, depth - 1, out, limit);
        }
    }
}

pub fn search_vibe_files(root: &Path, query: &str, limit: usize) -> Vec<String> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() || !root.exists() {
        return Vec::new();
    }
    let mut out = Vec::new();
    walk_search(root, root, &q, 3, &mut out, limit);
    out
}

pub fn run_micro_terminal_command(cmd: &str, cwd: &Path) -> Vec<String> {
    #[cfg(windows)]
    let effective_cwd = if cwd.exists() { cwd } else { Path::new("C:\\") };
    #[cfg(not(windows))]
    let effective_cwd = if cwd.exists() { cwd } else { Path::new("/") };

    #[cfg(windows)]
    let spawn_res = {
        let utf8_cmd = format!("chcp 65001 >nul & {}", cmd);
        Command::new("cmd")
            .arg("/C")
            .arg(utf8_cmd)
            .current_dir(effective_cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    };
    #[cfg(not(windows))]
    let spawn_res = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(effective_cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    let mut child = match spawn_res {
        Ok(c) => c,
        Err(e) => return vec![format!("Ошибка запуска: {}", e)],
    };

    let deadline = Instant::now() + Duration::from_secs(12);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(_) => break None,
        }
    };

    let mut out_bytes = Vec::new();
    let mut err_bytes = Vec::new();
    if let Some(mut s) = child.stdout.take() {
        let _ = s.read_to_end(&mut out_bytes);
    }
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_end(&mut err_bytes);
    }

    let stdout_lines: Vec<String> = String::from_utf8_lossy(&out_bytes)
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let stderr_lines: Vec<String> = String::from_utf8_lossy(&err_bytes)
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let mut lines = Vec::new();
    let out_budget = if stderr_lines.is_empty() { 13 } else { 9 };
    lines.extend(stdout_lines.into_iter().take(out_budget));
    lines.extend(stderr_lines.into_iter().take(13usize.saturating_sub(lines.len())));

    if timed_out {
        lines.push("Прервано по таймауту (12 с)".to_string());
    } else if lines.is_empty() {
        lines.push(format!(
            "Выполнено (код {})",
            status.and_then(|s| s.code()).unwrap_or(0)
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_matches_files_and_shell_prefix() {
        assert_eq!(parse_palette_input("   "), PaletteIntent::Empty);
        assert_eq!(
            parse_palette_input("> git status"),
            PaletteIntent::ShellCommand("git status".into())
        );
        assert_eq!(
            parse_palette_input("cargo --version"),
            PaletteIntent::ShellCommand("cargo --version".into())
        );
        assert_eq!(
            parse_palette_input("vibe-os"),
            PaletteIntent::SearchQuery("vibe-os".into())
        );

        let root = std::env::temp_dir().join(format!("vibe_palette_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("alpha-app")).unwrap();
        std::fs::write(root.join("alpha-app").join("main.rs"), "fn main() {}").unwrap();

        let hits = search_vibe_files(&root, "main.rs", 10);
        assert!(hits.iter().any(|h| h.contains("main.rs")));

        let _ = std::fs::remove_dir_all(&root);
    }
}
