use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    pub name: String,
    pub path: PathBuf,
    pub modified_ts: u64,
}

fn is_valid_project_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.len() > 64
        || trimmed.ends_with('.')
        || trimmed.contains("..")
    {
        return false;
    }
    let upper = trimmed.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    if matches!(
        stem,
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return false;
    }
    !trimmed.chars().any(|c| {
        matches!(
            c,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        )
    })
}

pub fn scan_vibe_projects(root: &Path) -> io::Result<Vec<ProjectEntry>> {
    if !root.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let modified_ts = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        entries.push(ProjectEntry {
            name,
            path,
            modified_ts,
        });
    }

    entries.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

pub fn create_vibe_project(root: &Path, name: &str) -> io::Result<PathBuf> {
    if !is_valid_project_name(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid project name",
        ));
    }
    let clean = name.trim();
    let target = root.join(clean);
    fs::create_dir_all(&target)?;
    Ok(target)
}

pub fn next_auto_project_name(existing: &[ProjectEntry]) -> String {
    for n in 1..=999 {
        let candidate = format!("project-{:02}", n);
        if !existing.iter().any(|e| e.name.eq_ignore_ascii_case(&candidate)) {
            return candidate;
        }
    }
    "project-new".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_vibe_project_rejects_path_traversal_and_creates_dir() {
        let root =
            std::env::temp_dir().join(format!("vibe_os_projects_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        assert!(create_vibe_project(&root, "").is_err());
        assert!(create_vibe_project(&root, "../escape").is_err());
        assert!(create_vibe_project(&root, r"sub\nested").is_err());
        assert!(create_vibe_project(&root, "a/b").is_err());

        let created = create_vibe_project(&root, "my-vibe-app").expect("must create valid project");
        assert!(created.is_dir());

        let list = scan_vibe_projects(&root).expect("must scan projects");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "my-vibe-app");

        let _ = std::fs::remove_dir_all(&root);
    }
}
