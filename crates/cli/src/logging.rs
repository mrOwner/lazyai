use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

/// Logs go to `<dir>/lazyai.log`; the TUI owns the terminal. Level from `LAZYAI_LOG`.
pub fn init(dir: &Path) -> anyhow::Result<WorkerGuard> {
    std::fs::create_dir_all(dir)?;
    let appender = tracing_appender::rolling::never(dir, "lazyai.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_env("LAZYAI_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    Ok(guard)
}
