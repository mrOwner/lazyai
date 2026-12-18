use std::path::PathBuf;
use std::process::{Command, Stdio};

use domain::ports::RecentDirectories;

/// Recent directories printed one per line by a command, such as
/// `zoxide query --list`. A missing or failing command lists nothing.
pub struct CommandRecentDirectories {
    argv: Vec<String>,
}

impl CommandRecentDirectories {
    pub fn new(argv: Vec<String>) -> Self {
        Self { argv }
    }

    pub fn zoxide() -> Self {
        Self::new(vec!["zoxide".into(), "query".into(), "--list".into()])
    }
}

impl RecentDirectories for CommandRecentDirectories {
    fn recent(&self) -> Vec<PathBuf> {
        let Some((program, args)) = self.argv.split_first() else {
            return Vec::new();
        };
        let output = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
                .collect(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> CommandRecentDirectories {
        CommandRecentDirectories::new(vec!["/bin/sh".into(), "-c".into(), script.into()])
    }

    #[test]
    fn lines_of_the_output_are_directories_in_order() {
        let recent = sh("printf '/w/a\\n\\n  /w/b c \\n'").recent();

        assert_eq!(recent, [PathBuf::from("/w/a"), PathBuf::from("/w/b c")]);
    }

    #[test]
    fn missing_or_failing_commands_list_nothing() {
        assert!(sh("echo /w/a; exit 1").recent().is_empty());
        assert!(
            CommandRecentDirectories::new(vec!["lazyai-no-such-program".into()])
                .recent()
                .is_empty()
        );
        assert!(
            CommandRecentDirectories::new(Vec::new())
                .recent()
                .is_empty()
        );
    }
}
