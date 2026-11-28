//! `.gitignore` patterns: what a pattern would match, and adding patterns to the file.

use std::path::Path;

use super::cmd;

/// Files matched by a set of ignore patterns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matches {
    /// Untracked files the patterns would hide.
    pub untracked: Vec<String>,
    /// Files git already tracks: ignoring does not affect them until they are untracked.
    pub tracked: Vec<String>,
}

impl Matches {
    pub fn len(&self) -> usize {
        self.untracked.len() + self.tracked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The patterns in `text`, one per line, without blank lines and comments.
pub fn patterns(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Asks git which files `patterns` match, as they would from the top-level `.gitignore`.
pub fn matches(repo: &Path, patterns: &[String]) -> Result<Matches, String> {
    if patterns.is_empty() {
        return Ok(Matches::default());
    }
    let list = |kind: &str| -> Result<Vec<String>, String> {
        let mut args = vec!["ls-files", "-z", kind, "-i"];
        for p in patterns {
            args.push("-x");
            args.push(p);
        }
        let out = cmd::run(repo, &args)?;
        Ok(out
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect())
    };
    Ok(Matches {
        untracked: list("-o")?,
        tracked: list("-c")?,
    })
}

/// Appends `patterns` to the repository's top-level `.gitignore`, creating it if needed.
pub fn add_patterns(repo: &Path, patterns: &[String]) -> Result<(), String> {
    use std::io::Write;
    if patterns.is_empty() {
        return Ok(());
    }
    let gitignore = repo.join(".gitignore");
    let needs_newline = std::fs::read(&gitignore)
        .map(|b| !b.is_empty() && !b.ends_with(b"\n"))
        .unwrap_or(false);
    let mut text = String::new();
    if needs_newline {
        text.push('\n');
    }
    for p in patterns {
        text.push_str(p);
        text.push('\n');
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&gitignore)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| format!("Cannot write {}: {e}", gitignore.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_patterns() {
        assert_eq!(
            patterns("*.log\n\n# comment\n/build/ \n"),
            vec!["*.log".to_owned(), "/build/".to_owned()]
        );
    }

    #[test]
    fn previews_and_adds_patterns() {
        let dir = std::env::temp_dir().join(format!("gitr-ignore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("build")).unwrap();
        cmd::run(&dir, &["init", "-q"]).unwrap();
        for file in ["kept.txt", "debug.log", "old.log", "build/out.bin"] {
            std::fs::write(dir.join(file), "x\n").unwrap();
        }
        cmd::run(&dir, &["add", "old.log"]).unwrap();

        let found = matches(&dir, &patterns("*.log\n/build/")).unwrap();
        assert_eq!(found.untracked, vec!["build/out.bin", "debug.log"]);
        assert_eq!(found.tracked, vec!["old.log"]);
        assert_eq!(found.len(), 3);
        assert_eq!(matches(&dir, &[]).unwrap(), Matches::default());

        std::fs::write(dir.join(".gitignore"), "first").unwrap();
        add_patterns(&dir, &patterns("*.log\n/build/")).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(".gitignore")).unwrap(),
            "first\n*.log\n/build/\n"
        );
        let status = cmd::run(&dir, &["status", "--porcelain"]).unwrap();
        assert!(!status.contains("debug.log") && !status.contains("build/"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
