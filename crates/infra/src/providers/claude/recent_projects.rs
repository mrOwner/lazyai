use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use domain::ports::RecentDirectories;
use serde_json::Value;

const MAX_PROJECTS: usize = 30;
const MAX_LINES_TO_CWD: usize = 200;

/// Directories Claude Code ran in, from the newest transcript of every
/// `<projects_root>/<encoded path>/` folder, the most recently used first.
pub struct ClaudeRecentProjects {
    root: PathBuf,
}

impl ClaudeRecentProjects {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl RecentDirectories for ClaudeRecentProjects {
    fn recent(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut newest: Vec<(SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| newest_transcript(&entry.path()))
            .collect();
        newest.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
        newest
            .iter()
            .filter_map(|(_, transcript)| transcript_cwd(transcript))
            .take(MAX_PROJECTS)
            .collect()
    }
}

fn newest_transcript(dir: &Path) -> Option<(SystemTime, PathBuf)> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .max_by_key(|(modified, _)| *modified)
}

fn transcript_cwd(path: &Path) -> Option<PathBuf> {
    let file = std::fs::File::open(path).ok()?;
    BufReader::new(file)
        .lines()
        .take(MAX_LINES_TO_CWD)
        .map_while(Result::ok)
        .filter(|line| line.contains("\"cwd\""))
        .find_map(|line| {
            let value: Value = serde_json::from_str(&line).ok()?;
            value.get("cwd")?.as_str().map(PathBuf::from)
        })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn transcript(root: &Path, dir: &str, name: &str, lines: &[&str], age_secs: u64) {
        let dir = root.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, lines.join("\n")).unwrap();
        let modified = SystemTime::now() - Duration::from_secs(age_secs);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    #[test]
    fn cwd_of_the_newest_transcript_per_folder_most_recent_folder_first() {
        let root = tempfile::tempdir().unwrap();
        transcript(
            root.path(),
            "-w-old",
            "a.jsonl",
            &[r#"{"type":"mode"}"#, r#"{"type":"user","cwd":"/w/old"}"#],
            300,
        );
        transcript(
            root.path(),
            "-w-new",
            "stale.jsonl",
            &[r#"{"cwd":"/w/moved-away"}"#],
            500,
        );
        transcript(
            root.path(),
            "-w-new",
            "b.jsonl",
            &[r#"{"cwd":"/w/new"}"#],
            10,
        );
        transcript(
            root.path(),
            "-w-new",
            "notes.txt",
            &[r#"{"cwd":"/w/txt"}"#],
            0,
        );
        transcript(
            root.path(),
            "-w-empty",
            "c.jsonl",
            &[r#"{"type":"mode"}"#],
            0,
        );

        let recent = ClaudeRecentProjects::new(root.path().into()).recent();

        assert_eq!(recent, [PathBuf::from("/w/new"), PathBuf::from("/w/old")]);
    }

    #[test]
    fn missing_root_has_no_recent_projects() {
        let recent = ClaudeRecentProjects::new("/nonexistent/lazyai".into()).recent();

        assert!(recent.is_empty());
    }
}
