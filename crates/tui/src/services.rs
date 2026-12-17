use std::sync::Arc;

use app::services::{
    EditorService, LayoutService, NotificationService, ProjectService, SessionService,
    ShellService, StatusTracker,
};
use domain::ports::{Clipboard, ProcessHost, RepositoryBrowser};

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
    pub clipboard: Arc<dyn Clipboard>,
    pub host: Arc<dyn ProcessHost>,
}
