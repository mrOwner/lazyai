use std::sync::Arc;

use app::services::{
    EditorService, LayoutService, NotificationService, ProjectService, SessionService,
    ShellService, StatusTracker,
};
use domain::ports::{BranchReader, Clipboard, ProcessHost, RepositoryBrowser, UrlOpener};

/// Everything the UI can ask the application to do, wired by the composition root.
pub struct Services {
    pub projects: ProjectService,
    pub sessions: SessionService,
    pub shells: ShellService,
    pub status: StatusTracker,
    pub notifications: NotificationService,
    pub editors: EditorService,
    pub layout: LayoutService,
    pub browser: Arc<dyn RepositoryBrowser>,
    pub opener: Arc<dyn UrlOpener>,
    pub clipboard: Arc<dyn Clipboard>,
    pub branches: Arc<dyn BranchReader>,
    pub host: Arc<dyn ProcessHost>,
}
