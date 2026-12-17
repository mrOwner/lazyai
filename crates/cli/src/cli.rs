use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;

/// A lazygit-style terminal UI for AI coding sessions (Claude Code) across your projects.
#[derive(Debug, Parser)]
#[command(name = "lazyai", version, about, long_about = None)]
pub struct Cli {
    /// Use this config file instead of ~/.config/lazyai/config.toml.
    #[arg(long, global = true, env = "LAZYAI_CONFIG", value_name = "FILE")]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage the config file.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Print shell completions.
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
    /// Print the man page.
    Man,
    /// Forward a provider hook to the running lazyai (used by lazyai itself).
    #[command(hide = true)]
    Hook(HookArgs),
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Write the documented default config file.
    Init {
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
    },
    /// Print the config file path.
    Path,
    /// Open the config file in $VISUAL or $EDITOR, creating it first if needed.
    Edit,
}

#[derive(Debug, Args)]
pub struct HookArgs {
    #[arg(long)]
    pub socket: PathBuf,
    pub provider: String,
    pub event: String,
}
