//! In-memory fakes of every port, for tests of the layers above. Enabled by the `testing` feature.

mod fake_host;
mod fake_provider;
mod recorders;

use std::sync::{Mutex, MutexGuard, PoisonError};

pub use fake_host::FakeHost;
pub use fake_provider::FakeProvider;
pub use recorders::{
    FakeEditorLauncher, FixedBranches, FixedRecent, IdentityDirectories, MemoryProjects,
    RecordingBrowser, RecordingClipboard, RecordingLayout, RecordingNotifier, RecordingOpener,
};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
