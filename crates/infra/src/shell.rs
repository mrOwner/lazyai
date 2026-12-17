use domain::CommandSpec;

/// The shell for a project terminal: the configured one, else `$SHELL`, else `/bin/sh`.
pub fn shell_command(configured: Option<&str>) -> CommandSpec {
    let line = configured
        .map(str::to_owned)
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| "/bin/sh".into());
    let mut words = shlex::split(&line).unwrap_or_default().into_iter();
    match words.next() {
        Some(program) => CommandSpec::new(program).args(words),
        None => CommandSpec::new("/bin/sh"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_shell_is_split_into_program_and_args() {
        let spec = shell_command(Some("fish --login"));
        assert_eq!(spec.program, "fish");
        assert_eq!(spec.args, ["--login"]);
    }
}
