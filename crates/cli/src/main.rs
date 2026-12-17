mod cli;
mod commands;
mod logging;
mod wiring;

use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, Command, ConfigCommand};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        None => wiring::run_tui(cli.config),
        Some(Command::Hook(args)) => {
            commands::hook::run(&args);
            Ok(())
        }
        Some(Command::Config { command }) => match command {
            ConfigCommand::Init { force } => commands::config::init(cli.config, force),
            ConfigCommand::Path => commands::config::path(cli.config),
            ConfigCommand::Edit => commands::config::edit(cli.config),
        },
        Some(Command::Completions { shell }) => commands::generate::completions(shell),
        Some(Command::Man) => commands::generate::man(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lazyai: {error:#}");
            ExitCode::FAILURE
        }
    }
}
