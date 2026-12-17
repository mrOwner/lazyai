use std::path::Path;
use std::sync::Arc;

use domain::ports::{Directories, ProjectRepository};
use domain::{DomainError, Project, ProjectId, Result};

pub struct ProjectService {
    repository: Arc<dyn ProjectRepository>,
    directories: Arc<dyn Directories>,
}

impl ProjectService {
    pub fn new(repository: Arc<dyn ProjectRepository>, directories: Arc<dyn Directories>) -> Self {
        Self {
            repository,
            directories,
        }
    }

    pub fn list(&self) -> Result<Vec<Project>> {
        self.repository.list()
    }

    pub fn add(&self, raw_path: &Path) -> Result<Project> {
        let path = self.directories.canonical_dir(raw_path)?;
        let mut projects = self.repository.list()?;
        if projects.iter().any(|p| p.path == path) {
            return Err(DomainError::DuplicateProject(path));
        }
        let project = Project::from_path(path);
        projects.push(project.clone());
        projects.sort_by_key(|p| p.name.to_lowercase());
        self.repository.save_all(&projects)?;
        Ok(project)
    }

    pub fn remove(&self, id: &ProjectId) -> Result<()> {
        let mut projects = self.repository.list()?;
        projects.retain(|p| &p.id != id);
        self.repository.save_all(&projects)
    }

    pub fn complete_path(&self, partial: &str) -> Vec<String> {
        self.directories.complete(partial)
    }
}

#[cfg(test)]
mod tests {
    use domain::testing::{IdentityDirectories, MemoryProjects};

    use super::*;

    fn service() -> ProjectService {
        ProjectService::new(
            Arc::new(MemoryProjects::default()),
            Arc::new(IdentityDirectories),
        )
    }

    fn names(service: &ProjectService) -> Vec<String> {
        service
            .list()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect()
    }

    #[test]
    fn add_keeps_projects_sorted_by_name_case_insensitively() {
        let service = service();
        service.add(Path::new("/w/zeta")).unwrap();
        service.add(Path::new("/w/Alpha")).unwrap();
        service.add(Path::new("/w/beta")).unwrap();

        assert_eq!(names(&service), ["Alpha", "beta", "zeta"]);
    }

    #[test]
    fn add_rejects_a_path_that_is_already_a_project() {
        let service = service();
        service.add(Path::new("/w/zeta")).unwrap();

        let error = service.add(Path::new("/w/zeta")).unwrap_err();

        assert!(matches!(error, DomainError::DuplicateProject(_)));
        assert_eq!(names(&service), ["zeta"]);
    }

    #[test]
    fn add_of_an_invalid_directory_saves_nothing() {
        let service = service();

        let error = service.add(Path::new("/w/missing")).unwrap_err();

        assert!(matches!(error, DomainError::NotADirectory(_)));
        assert!(names(&service).is_empty());
    }

    #[test]
    fn add_returns_the_stored_project() {
        let project = service().add(Path::new("/w/lazyai")).unwrap();

        assert_eq!(project, Project::from_path("/w/lazyai".into()));
    }

    #[test]
    fn remove_deletes_only_the_given_project_and_ignores_unknown_ids() {
        let service = service();
        let alpha = service.add(Path::new("/w/alpha")).unwrap();
        service.add(Path::new("/w/beta")).unwrap();

        service.remove(&alpha.id).unwrap();
        service.remove(&ProjectId::new("nope")).unwrap();

        assert_eq!(names(&service), ["beta"]);
    }

    #[test]
    fn complete_path_delegates_to_the_directories() {
        assert_eq!(service().complete_path("~/c"), ["~/ca/", "~/cb/"]);
    }
}
