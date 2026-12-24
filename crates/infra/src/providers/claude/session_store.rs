use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use domain::ports::SessionRepository;
use domain::{DomainError, ProviderId, Result, Session, SessionId};

use super::path_encoding::project_dir;
use super::provider::PROVIDER_ID;
use super::transcript::transcript_title;

#[derive(Clone, PartialEq, Eq)]
struct FileStamp {
    modified: SystemTime,
    len: u64,
}

/// Claude transcripts under `<projects_root>/<encoded project path>/<id>.jsonl`.
/// Titles are cached per file until the file changes.
pub struct ClaudeSessionStore {
    root: PathBuf,
    titles: Mutex<HashMap<PathBuf, (FileStamp, Option<String>)>>,
}

impl ClaudeSessionStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            titles: Mutex::new(HashMap::new()),
        }
    }

    fn title(&self, path: &Path, stamp: &FileStamp) -> Option<String> {
        if let Ok(cache) = self.titles.lock()
            && let Some((cached, title)) = cache.get(path)
            && cached == stamp
        {
            return title.clone();
        }
        let title = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| transcript_title(&text));
        if let Ok(mut cache) = self.titles.lock() {
            cache.insert(path.to_path_buf(), (stamp.clone(), title.clone()));
        }
        title
    }

    fn session(&self, path: &Path, project_path: &Path) -> Option<Session> {
        if path.extension()? != "jsonl" {
            return None;
        }
        let metadata = std::fs::metadata(path).ok()?;
        let stamp = FileStamp {
            modified: metadata.modified().ok()?,
            len: metadata.len(),
        };
        let title = self.title(path, &stamp)?;
        Some(Session {
            id: SessionId::new(path.file_stem()?.to_string_lossy()),
            provider: ProviderId::new(PROVIDER_ID),
            project_path: project_path.to_path_buf(),
            title,
            updated_at: stamp.modified,
        })
    }
}

impl SessionRepository for ClaudeSessionStore {
    fn list(&self, project_path: &Path) -> Result<Vec<Session>> {
        let Some(dir) = project_dir(&self.root, project_path) else {
            return Ok(Vec::new());
        };
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(DomainError::io(format!("reading {}", dir.display()), err)),
        };
        Ok(entries
            .filter_map(std::io::Result::ok)
            .filter_map(|entry| self.session(&entry.path(), project_path))
            .collect())
    }

    fn delete(&self, session: &Session) -> Result<()> {
        let Some(dir) = project_dir(&self.root, &session.project_path) else {
            return Ok(());
        };
        let transcript = dir.join(format!("{}.jsonl", session.id));
        ignore_missing(std::fs::remove_file(&transcript), &transcript)?;
        let companion = dir.join(session.id.as_str());
        if companion.is_dir() {
            ignore_missing(std::fs::remove_dir_all(&companion), &companion)?;
        }
        Ok(())
    }
}

fn ignore_missing(result: std::io::Result<()>, path: &Path) -> Result<()> {
    match result {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            Err(DomainError::io(format!("deleting {}", path.display()), err))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::claude::path_encoding::encode_project_path;

    #[test]
    fn lists_titled_transcripts_and_deletes_them_with_companion_dir() {
        let root = tempfile::tempdir().unwrap();
        let project = Path::new("/work/demo");
        let dir = root.path().join(encode_project_path(project));
        std::fs::create_dir_all(dir.join("s1/subagents")).unwrap();
        std::fs::write(
            dir.join("s1.jsonl"),
            r#"{"type":"user","message":{"content":"hello"}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("empty.jsonl"), r#"{"type":"mode"}"#).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let store = ClaudeSessionStore::new(root.path().to_path_buf());

        let sessions = store.list(project).unwrap();

        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id.as_str(), "s1");
        assert_eq!(sessions[0].title, "hello");

        store.delete(&sessions[0]).unwrap();
        assert!(!dir.join("s1.jsonl").exists());
        assert!(!dir.join("s1").exists());
        store.delete(&sessions[0]).unwrap();
    }

    #[test]
    fn unknown_project_has_no_sessions() {
        let root = tempfile::tempdir().unwrap();
        let store = ClaudeSessionStore::new(root.path().to_path_buf());
        assert!(store.list(Path::new("/nowhere")).unwrap().is_empty());
    }

    #[test]
    fn title_is_reread_when_the_transcript_changes() {
        let root = tempfile::tempdir().unwrap();
        let project = Path::new("/work/demo");
        let dir = root.path().join(encode_project_path(project));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("s1.jsonl");
        std::fs::write(&file, r#"{"type":"user","message":{"content":"first"}}"#).unwrap();
        let store = ClaudeSessionStore::new(root.path().to_path_buf());
        assert_eq!(store.list(project).unwrap()[0].title, "first");

        std::fs::write(
            &file,
            concat!(
                r#"{"type":"user","message":{"content":"first"}}"#,
                "\n",
                r#"{"type":"ai-title","aiTitle":"Renamed by Claude"}"#
            ),
        )
        .unwrap();

        assert_eq!(store.list(project).unwrap()[0].title, "Renamed by Claude");
    }

    #[test]
    fn unreadable_project_directory_is_an_error_not_an_empty_list() {
        let root = tempfile::tempdir().unwrap();
        let project = Path::new("/work/demo");
        std::fs::write(root.path().join(encode_project_path(project)), "not a dir").unwrap();
        let store = ClaudeSessionStore::new(root.path().to_path_buf());

        assert!(store.list(project).is_err());
    }

    #[test]
    fn delete_reports_errors_other_than_missing_files() {
        let root = tempfile::tempdir().unwrap();
        let project = Path::new("/work/demo");
        let dir = root.path().join(encode_project_path(project));
        std::fs::create_dir_all(dir.join("s1.jsonl")).unwrap();
        std::fs::write(dir.join("s1.jsonl").join("x"), "").unwrap();
        let store = ClaudeSessionStore::new(root.path().to_path_buf());
        let session = Session {
            id: SessionId::new("s1"),
            provider: ProviderId::new("claude"),
            project_path: project.to_path_buf(),
            title: String::new(),
            updated_at: std::time::SystemTime::UNIX_EPOCH,
        };

        assert!(store.delete(&session).is_err());
    }
}
