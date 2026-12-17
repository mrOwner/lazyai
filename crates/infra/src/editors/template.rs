/// Values substituted into launcher templates.
///
/// - `{cmd}` as a whole argument expands to the program and its arguments;
/// - `{cmd_str}` is that command as one shell-quoted string;
/// - `{cwd}` is the project path, `{cwd_q}` the same shell-quoted;
/// - `{line}` is `cd {cwd_q} && {cmd_str}`, `{line_as}` the same escaped for an AppleScript string.
#[derive(Debug, Clone)]
pub struct TemplateContext {
    pub cmd: Vec<String>,
    pub cwd: String,
}

pub fn expand(template: &[String], context: &TemplateContext) -> Vec<String> {
    let cmd_str = shell_join(&context.cmd);
    let cwd_q = shell_quote(&context.cwd);
    let line = format!("cd {cwd_q} && {cmd_str}");
    let line_as = line.replace('\\', "\\\\").replace('"', "\\\"");
    let mut argv = Vec::new();
    for arg in template {
        if arg == "{cmd}" {
            argv.extend(context.cmd.iter().cloned());
            continue;
        }
        argv.push(substitute(arg, |name| match name {
            "cmd_str" => Some(cmd_str.as_str()),
            "cwd_q" => Some(cwd_q.as_str()),
            "line_as" => Some(line_as.as_str()),
            "line" => Some(line.as_str()),
            "cwd" => Some(context.cwd.as_str()),
            _ => None,
        }));
    }
    argv
}

fn substitute<'a>(template: &str, value: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let known = after
            .find('}')
            .and_then(|close| Some((close, value(&after[..close])?)));
        match known {
            Some((close, replacement)) => {
                out.push_str(replacement);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn shell_join(words: &[String]) -> String {
    words
        .iter()
        .map(|w| shell_quote(w))
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell_quote(word: &str) -> String {
    shlex::try_quote(word)
        .map(|quoted| quoted.into_owned())
        .unwrap_or_else(|_| format!("'{}'", word.replace('\0', "").replace('\'', r"'\''")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> TemplateContext {
        TemplateContext {
            cmd: vec!["nvim".into(), "/my dir".into()],
            cwd: "/my dir".into(),
        }
    }

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cmd_expands_into_separate_arguments() {
        let argv = expand(
            &strings(&["tmux", "new-window", "-c", "{cwd}", "{cmd}"]),
            &context(),
        );
        assert_eq!(
            argv,
            ["tmux", "new-window", "-c", "/my dir", "nvim", "/my dir"]
        );
    }

    #[test]
    fn string_placeholders_are_quoted() {
        let argv = expand(
            &strings(&["--cwd={cwd}", "{cmd_str}", "{line}"]),
            &context(),
        );
        assert_eq!(argv[0], "--cwd=/my dir");
        assert_eq!(
            expand(&strings(&["cd {cwd_q}"]), &context())[0],
            "cd '/my dir'"
        );
        assert_eq!(argv[1], "nvim '/my dir'");
        assert_eq!(argv[2], "cd '/my dir' && nvim '/my dir'");
    }

    #[test]
    fn substituted_values_are_never_expanded_again() {
        let hostile = "/x/$(touch pwned)'{cwd}'";
        let context = TemplateContext {
            cmd: vec!["nvim".into(), hostile.into()],
            cwd: hostile.into(),
        };

        let argv = expand(
            &strings(&["sh", "-c", "{line}", "{cwd}{unknown}"]),
            &context,
        );

        let words = shlex::split(&argv[2]).unwrap();
        assert_eq!(words, ["cd", hostile, "&&", "nvim", hostile]);
        assert_eq!(argv[3], format!("{hostile}{{unknown}}"));
    }

    #[test]
    fn applescript_line_escapes_quotes() {
        let context = TemplateContext {
            cmd: vec!["say".into(), "a\"b".into()],
            cwd: "/w".into(),
        };
        let argv = expand(&strings(&["do script \"{line_as}\""]), &context);
        assert_eq!(argv[0], r#"do script "cd /w && say 'a\"b'""#);
    }
}
