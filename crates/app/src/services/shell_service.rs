use std::collections::HashMap;
use std::sync::Arc;

use domain::ports::ProcessHost;
use domain::{CommandSpec, ProcessId, Project, ProjectId, Result, TermSize};

/// One long-lived shell per project, started in the project directory.
pub struct ShellService {
    host: Arc<dyn ProcessHost>,
    shell: CommandSpec,
    shells: HashMap<ProjectId, ProcessId>,
}

impl ShellService {
    pub fn new(host: Arc<dyn ProcessHost>, shell: CommandSpec) -> Self {
        Self {
            host,
            shell,
            shells: HashMap::new(),
        }
    }

    pub fn ensure(&mut self, project: &Project, size: TermSize) -> Result<ProcessId> {
        if let Some(&process) = self.shells.get(&project.id)
            && self.host.is_running(process)
        {
            return Ok(process);
        }
        let spec = self.shell.clone().cwd(&project.path);
        let process = self.host.spawn(&spec, size)?;
        self.shells.insert(project.id.clone(), process);
        Ok(process)
    }

    pub fn get(&self, project: &ProjectId) -> Option<ProcessId> {
        self.shells.get(project).copied()
    }

    pub fn forget(&mut self, process: ProcessId) -> bool {
        let before = self.shells.len();
        self.shells.retain(|_, p| *p != process);
        before != self.shells.len()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use domain::testing::FakeHost;

    use super::*;

    const SIZE: TermSize = TermSize { rows: 10, cols: 80 };

    fn fixture() -> (Arc<FakeHost>, ShellService) {
        let host = Arc::new(FakeHost::default());
        let shell = CommandSpec::new("/bin/zsh").arg("-l");
        (host.clone(), ShellService::new(host, shell))
    }

    fn project(path: &str) -> Project {
        Project::from_path(PathBuf::from(path))
    }

    #[test]
    fn ensure_starts_the_configured_shell_in_the_project_directory() {
        let (host, mut service) = fixture();

        let process = service.ensure(&project("/w/app"), SIZE).unwrap();

        let (spawned, spec, size) = host.spawned().remove(0);
        assert_eq!(spawned, process);
        assert_eq!(spec, CommandSpec::new("/bin/zsh").arg("-l").cwd("/w/app"));
        assert_eq!(size, SIZE);
        assert_eq!(service.get(&project("/w/app").id), Some(process));
    }

    #[test]
    fn ensure_keeps_one_live_shell_per_project() {
        let (host, mut service) = fixture();
        let app = service.ensure(&project("/w/app"), SIZE).unwrap();
        let other = service.ensure(&project("/w/other"), SIZE).unwrap();

        assert_eq!(service.ensure(&project("/w/app"), SIZE).unwrap(), app);
        assert_ne!(app, other);
        assert_eq!(host.spawned().len(), 2);
    }

    #[test]
    fn ensure_replaces_a_shell_that_exited() {
        let (host, mut service) = fixture();
        let first = service.ensure(&project("/w/app"), SIZE).unwrap();
        host.exit(first);

        let second = service.ensure(&project("/w/app"), SIZE).unwrap();

        assert_ne!(first, second);
        assert_eq!(service.get(&project("/w/app").id), Some(second));
    }

    #[test]
    fn forget_reports_whether_the_process_was_a_shell() {
        let (_, mut service) = fixture();
        let process = service.ensure(&project("/w/app"), SIZE).unwrap();

        assert!(!service.forget(ProcessId(999)));
        assert!(service.forget(process));
        assert!(!service.forget(process));
        assert_eq!(service.get(&project("/w/app").id), None);
    }
}
