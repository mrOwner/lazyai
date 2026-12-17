use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, bail};
use infra::paths::AppPaths;

pub const DEFAULT_CONFIG: &str = include_str!("../../assets/default_config.toml");

pub fn config_path(explicit: Option<PathBuf>) -> anyhow::Result<PathBuf> {
    match explicit {
        Some(path) => Ok(path),
        None => Ok(AppPaths::discover()?.config_file()),
    }
}

pub fn init(explicit: Option<PathBuf>, force: bool) -> anyhow::Result<()> {
    let path = config_path(explicit)?;
    if path.exists() && !force {
        bail!(
            "{} already exists (use --force to overwrite)",
            path.display()
        );
    }
    write_default(&path)?;
    println!("{}", path.display());
    Ok(())
}

pub fn path(explicit: Option<PathBuf>) -> anyhow::Result<()> {
    println!("{}", config_path(explicit)?.display());
    Ok(())
}

pub fn edit(explicit: Option<PathBuf>) -> anyhow::Result<()> {
    let path = config_path(explicit)?;
    if !path.exists() {
        write_default(&path)?;
    }
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    let mut words = split_command(&editor)?;
    let program = words.remove(0);
    let status = Command::new(&program)
        .args(words)
        .arg(&path)
        .status()
        .with_context(|| format!("cannot run {program}"))?;
    if !status.success() {
        bail!("{program} exited with {status}");
    }
    Ok(())
}

fn write_default(path: &std::path::Path) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    std::fs::write(path, DEFAULT_CONFIG).with_context(|| format!("cannot write {}", path.display()))
}

fn split_command(text: &str) -> anyhow::Result<Vec<String>> {
    let words: Vec<String> = text.split_whitespace().map(String::from).collect();
    if words.is_empty() {
        bail!("$EDITOR is empty");
    }
    Ok(words)
}
