use serde_json::Value;

const MAX_TITLE_CHARS: usize = 80;
const SKIPPED_PREFIXES: [&str; 3] = ["<command-", "<local-command", "Caveat:"];

/// The title of a Claude transcript (JSONL). Explicit titles win over the
/// first prompt; `None` when the transcript holds no conversation.
pub fn transcript_title(jsonl: &str) -> Option<String> {
    let mut titles = Titles::default();
    for value in jsonl
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        titles.observe(&value);
    }
    titles.best().map(|title| shorten(&title))
}

#[derive(Default)]
struct Titles {
    custom: Option<String>,
    ai: Option<String>,
    summary: Option<String>,
    first_prompt: Option<String>,
}

impl Titles {
    fn observe(&mut self, value: &Value) {
        let text_field = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        match value.get("type").and_then(Value::as_str) {
            Some("custom-title") => keep_newest(&mut self.custom, text_field("customTitle")),
            Some("ai-title") => keep_newest(&mut self.ai, text_field("aiTitle")),
            Some("summary") => keep_newest(&mut self.summary, text_field("summary")),
            Some("user") if self.first_prompt.is_none() => self.first_prompt = user_prompt(value),
            _ => {}
        }
    }

    fn best(self) -> Option<String> {
        self.custom
            .or(self.ai)
            .or(self.summary)
            .or(self.first_prompt)
    }
}

fn keep_newest(slot: &mut Option<String>, newest: Option<String>) {
    if newest.is_some() {
        *slot = newest;
    }
}

fn user_prompt(value: &Value) -> Option<String> {
    let flag = |key: &str| value.get(key).and_then(Value::as_bool).unwrap_or(false);
    if flag("isMeta") || flag("isSidechain") {
        return None;
    }
    let content = value.get("message")?.get("content")?;
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(" "),
        _ => return None,
    };
    let text = text.trim();
    if text.is_empty()
        || SKIPPED_PREFIXES
            .iter()
            .any(|prefix| text.starts_with(prefix))
    {
        return None;
    }
    Some(text.to_owned())
}

fn shorten(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= MAX_TITLE_CHARS {
        return collapsed;
    }
    let mut short: String = collapsed.chars().take(MAX_TITLE_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_real_prompt_is_the_title_when_nothing_better_exists() {
        let jsonl = [
            r#"{"type":"user","isMeta":true,"message":{"content":"meta"}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#,
            r"not json",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"x"}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"text","text":"  fix\n the   bug "}]}}"#,
            r#"{"type":"user","message":{"content":"second prompt"}}"#,
        ]
        .join("\n");
        assert_eq!(transcript_title(&jsonl).as_deref(), Some("fix the bug"));
    }

    #[test]
    fn custom_title_beats_ai_title_beats_summary_beats_prompt_and_latest_wins() {
        let base = r#"{"type":"user","message":{"content":"prompt"}}"#;
        let summary = r#"{"type":"summary","summary":"sum"}"#;
        let ai_old = r#"{"type":"ai-title","aiTitle":"old ai"}"#;
        let ai_new = r#"{"type":"ai-title","aiTitle":"new ai"}"#;
        let custom = r#"{"type":"custom-title","customTitle":"mine"}"#;

        assert_eq!(
            transcript_title(&[base, summary].join("\n")).as_deref(),
            Some("sum")
        );
        assert_eq!(
            transcript_title(&[base, summary, ai_old, ai_new].join("\n")).as_deref(),
            Some("new ai")
        );
        assert_eq!(
            transcript_title(&[custom, ai_new, base].join("\n")).as_deref(),
            Some("mine")
        );
    }

    #[test]
    fn transcript_without_conversation_has_no_title() {
        assert_eq!(transcript_title(r#"{"type":"mode","mode":"x"}"#), None);
    }

    #[test]
    fn long_titles_are_truncated_with_ellipsis() {
        let line = format!(
            r#"{{"type":"user","message":{{"content":"{}"}}}}"#,
            "a".repeat(200)
        );
        let title = transcript_title(&line).unwrap();
        assert_eq!(title.chars().count(), MAX_TITLE_CHARS);
        assert!(title.ends_with('…'));
    }
}
