use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::ports::{
    BranchReader, Clipboard, Directories, EditorLaunch, EditorLauncher, EditorSpec, KeyboardLayout,
    Notifier, ProjectRepository, RecentDirectories, RepositoryBrowser, UrlOpener,
};
use crate::{CommandSpec, DomainError, Project, Result};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
pub struct MemoryProjects(Mutex<Vec<Project>>);

impl MemoryProjects {
    pub fn with(paths: &[&str]) -> Self {
        Self(Mutex::new(
            paths
                .iter()
                .map(|p| Project::from_path(PathBuf::from(p)))
                .collect(),
        ))
    }
}

impl ProjectRepository for MemoryProjects {
    fn list(&self) -> Result<Vec<Project>> {
        Ok(lock(&self.0).clone())
    }
    fn save_all(&self, projects: &[Project]) -> Result<()> {
        *lock(&self.0) = projects.to_vec();
        Ok(())
    }
}

pub struct FixedRecent(Vec<PathBuf>);

impl FixedRecent {
    pub fn of(paths: &[&str]) -> Self {
        Self(paths.iter().map(PathBuf::from).collect())
    }
}

impl RecentDirectories for FixedRecent {
    fn recent(&self) -> Vec<PathBuf> {
        self.0.clone()
    }
}

/// Accepts every path that does not contain `missing`, unchanged.
pub struct IdentityDirectories;

impl Directories for IdentityDirectories {
    fn canonical_dir(&self, path: &Path) -> Result<PathBuf> {
        if path.to_string_lossy().contains("missing") {
            return Err(DomainError::NotADirectory(path.to_path_buf()));
        }
        Ok(path.to_path_buf())
    }
    fn complete(&self, partial: &str) -> Vec<String> {
        vec![format!("{partial}a/"), format!("{partial}b/")]
    }
}

#[derive(Default)]
pub struct RecordingNotifier(Mutex<Vec<(String, String)>>);

impl RecordingNotifier {
    pub fn sent(&self) -> Vec<(String, String)> {
        lock(&self.0).clone()
    }
}

impl Notifier for RecordingNotifier {
    fn notify(&self, title: &str, body: &str) -> Result<()> {
        lock(&self.0).push((title.into(), body.into()));
        Ok(())
    }
}

#[derive(Default)]
pub struct RecordingClipboard(Mutex<Vec<String>>);

impl RecordingClipboard {
    pub fn copied(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

impl Clipboard for RecordingClipboard {
    fn copy(&self, text: &str) -> Result<()> {
        lock(&self.0).push(text.into());
        Ok(())
    }
}

#[derive(Default)]
pub struct RecordingBrowser(Mutex<Vec<String>>);

impl RecordingBrowser {
    pub fn opened(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

impl RepositoryBrowser for RecordingBrowser {
    fn open_repository(&self, project_path: &Path) -> Result<()> {
        lock(&self.0).push(format!("repo:{}", project_path.display()));
        Ok(())
    }
    fn open_merge_request(&self, project_path: &Path) -> Result<()> {
        lock(&self.0).push(format!("mr:{}", project_path.display()));
        Ok(())
    }
}

/// Embedded launches for editors whose spec says so, detached otherwise.
#[derive(Default)]
pub struct FakeEditorLauncher(Mutex<Vec<(String, PathBuf)>>);

impl FakeEditorLauncher {
    pub fn launched(&self) -> Vec<(String, PathBuf)> {
        lock(&self.0).clone()
    }
}

impl EditorLauncher for FakeEditorLauncher {
    fn launch(&self, editor: &EditorSpec, project_path: &Path) -> Result<EditorLaunch> {
        lock(&self.0).push((editor.name.clone(), project_path.to_path_buf()));
        Ok(match editor.placement {
            crate::ports::EditorPlacement::Embedded => {
                EditorLaunch::Embedded(CommandSpec::new(&editor.name).cwd(project_path))
            }
            _ => EditorLaunch::Detached,
        })
    }
}

#[derive(Default)]
pub struct RecordingOpener(Mutex<Vec<String>>);

impl RecordingOpener {
    pub fn opened(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

impl UrlOpener for RecordingOpener {
    fn open(&self, url: &str) -> Result<()> {
        lock(&self.0).push(url.into());
        Ok(())
    }
}

/// A keyboard layout that records every selection.
pub struct RecordingLayout {
    current: Mutex<String>,
    selected: Mutex<Vec<String>>,
    failing: bool,
}

impl RecordingLayout {
    pub fn starting_on(id: &str) -> Self {
        Self {
            current: Mutex::new(id.into()),
            selected: Mutex::new(Vec::new()),
            failing: false,
        }
    }

    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::starting_on("")
        }
    }

    pub fn selected(&self) -> Vec<String> {
        lock(&self.selected).clone()
    }

    pub fn switch_to(&self, id: &str) {
        *lock(&self.current) = id.into();
    }
}

impl KeyboardLayout for RecordingLayout {
    fn current(&self) -> Result<String> {
        if self.failing {
            return Err(DomainError::External("no layout tool".into()));
        }
        Ok(lock(&self.current).clone())
    }

    fn select(&self, id: &str) -> Result<()> {
        if self.failing {
            return Err(DomainError::External("no layout tool".into()));
        }
        *lock(&self.current) = id.into();
        lock(&self.selected).push(id.into());
        Ok(())
    }
}

/// Branches set by the test, per project path.
#[derive(Default)]
pub struct FixedBranches(Mutex<std::collections::HashMap<PathBuf, String>>);

impl FixedBranches {
    pub fn set(&self, path: &str, branch: &str) {
        lock(&self.0).insert(PathBuf::from(path), branch.into());
    }
}

impl BranchReader for FixedBranches {
    fn branch(&self, path: &Path) -> Option<String> {
        lock(&self.0).get(path).cloned()
    }
}
