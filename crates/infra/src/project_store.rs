use std::path::{Path, PathBuf};

use domain::ports::ProjectRepository;
use domain::{DomainError, Project, Result};
use serde::{Deserialize, Serialize};

/// Keeps the project list in a TOML file.
pub struct TomlProjectStore {
    path: PathBuf,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ProjectsFile {
    #[serde(default, rename = "project")]
    projects: Vec<ProjectEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ProjectEntry {
    path: PathBuf,
}

impl TomlProjectStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ProjectRepository for TomlProjectStore {
    fn list(&self) -> Result<Vec<Project>> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => {
                return Err(DomainError::io(
                    format!("reading {}", self.path.display()),
                    err,
                ));
            }
        };
        let file: ProjectsFile = toml::from_str(&text)
            .map_err(|err| DomainError::External(format!("{}: {err}", self.path.display())))?;
        Ok(file
            .projects
            .into_iter()
            .map(|entry| Project::from_path(entry.path))
            .collect())
    }

    fn save_all(&self, projects: &[Project]) -> Result<()> {
        let file = ProjectsFile {
            projects: projects
                .iter()
                .map(|p| ProjectEntry {
                    path: p.path.clone(),
                })
                .collect(),
        };
        let text = toml::to_string(&file).map_err(|err| DomainError::External(err.to_string()))?;
        write_atomically(&self.path, &text)
    }
}

fn write_atomically(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| DomainError::io(format!("creating {}", parent.display()), err))?;
    }
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, text)
        .map_err(|err| DomainError::io(format!("writing {}", temp.display()), err))?;
    std::fs::rename(&temp, path)
        .map_err(|err| DomainError::io(format!("replacing {}", path.display()), err))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_projects_are_listed_back_and_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = TomlProjectStore::new(dir.path().join("nested/projects.toml"));
        assert!(store.list().unwrap().is_empty());

        let projects = vec![
            Project::from_path("/w/alpha".into()),
            Project::from_path("/w/beta".into()),
        ];
        store.save_all(&projects).unwrap();

        assert_eq!(store.list().unwrap(), projects);
    }

    #[test]
    fn unreadable_project_list_is_an_error_not_empty() {
        let dir = tempfile::tempdir().unwrap();
        let store = TomlProjectStore::new(dir.path().to_path_buf());
        assert!(store.list().is_err());
    }
}
