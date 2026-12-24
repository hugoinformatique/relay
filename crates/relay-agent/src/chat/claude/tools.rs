//! Ce qu'un appel d'outil montre : sa phrase, son sujet, son résultat et ses modifications.

use std::path::Path;

use relay_protocol::chat::{ChatTool, FileChange, GivenAnswer, ToolAction, ToolState};
use serde_json::Value;

const OUTPUT_LIMIT: usize = 8 * 1024;
const PATCH_LINES: usize = 400;
/// Au-delà, les deux textes sont montrés comme retirés puis ajoutés, sans les comparer.
const COMPARE_LIMIT: usize = 1_000_000;
const CONTEXT: usize = 3;
const READ_LIMIT: u64 = 2 * 1024 * 1024;

fn action(name: &str) -> ToolAction {
    match name {
        "Bash" | "BashOutput" | "KillShell" | "KillBash" | "Monitor" => ToolAction::Command,
        "Read" | "NotebookRead" => ToolAction::Read,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => ToolAction::Edit,
        "Grep" | "Glob" | "LS" | "ToolSearch" => ToolAction::Search,
        "WebFetch" | "WebSearch" => ToolAction::Web,
        "Agent" | "Task" => ToolAction::Agent,
        "TodoWrite" | "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" => ToolAction::Tasks,
        "AskUserQuestion" => ToolAction::Question,
        "ExitPlanMode" | "EnterPlanMode" => ToolAction::Plan,
        name if name.starts_with("mcp__") => ToolAction::Mcp,
        _ => ToolAction::Other,
    }
}

pub fn relative(path: &str, cwd: &Path) -> String {
    let within = Path::new(path).strip_prefix(cwd).ok().filter(|rest| !rest.as_os_str().is_empty());
    within.map_or_else(|| path.to_owned(), |rest| rest.to_string_lossy().into_owned())
}

/// Appel en cours, avant tout résultat.
pub fn call(name: &str, input: &Value, cwd: &Path) -> ChatTool {
    let text = |key: &str| input[key].as_str().filter(|text| !text.is_empty());
    let action = action(name);
    let file = || text("file_path").or_else(|| text("notebook_path")).or_else(|| text("path"));
    let subject = match action {
        ToolAction::Command => text("command").map(str::to_owned),
        ToolAction::Read | ToolAction::Edit => file().map(|path| relative(path, cwd)),
        ToolAction::Search => text("pattern").or_else(|| text("query")).map(str::to_owned),
        ToolAction::Web => text("url").or_else(|| text("query")).map(str::to_owned),
        ToolAction::Agent => text("description").map(str::to_owned),
        ToolAction::Tasks => text("subject").map(str::to_owned),
        _ => None,
    };
    ChatTool {
        name: name.to_owned(),
        action,
        state: ToolState::Running,
        title: text("description").filter(|_| action != ToolAction::Agent).map(str::to_owned),
        subject: subject.map(|subject| cut(&subject, OUTPUT_LIMIT).0),
        output: text("plan").map(|plan| cut(plan, OUTPUT_LIMIT).0),
        output_truncated: false,
        duration_ms: None,
        files: Vec::new(),
        agent_id: None,
        tasks: Vec::new(),
        answers: Vec::new(),
    }
}

/// Coupe à une frontière de caractère.
pub fn cut(text: &str, limit: usize) -> (String, bool) {
    if text.len() <= limit {
        return (text.to_owned(), false);
    }
    let end = (0..=limit).rev().find(|end| text.is_char_boundary(*end)).unwrap_or(0);
    (text[..end].to_owned(), true)
}

/// Retire les couleurs et les autres séquences d'un texte destiné au terminal.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' {
            if characters.next_if_eq(&'[').is_some() {
                while characters.next().is_some_and(|next| !('@'..='~').contains(&next)) {}
            } else {
                characters.next();
            }
        } else if !character.is_control() || matches!(character, '\n' | '\t') {
            out.push(character);
        }
    }
    out
}

/// Retire les blocs `<tag>…</tag>` que l'outil ajoute pour le modèle.
pub fn without_block(text: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut rest = text;
    let mut out = String::new();
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find(&close) else { return out };
        rest = &rest[start + end + close.len()..];
    }
    out.push_str(rest);
    out
}

/// Texte d'un résultat, qu'il soit une chaîne ou une liste de blocs.
pub fn result_text(content: &Value) -> String {
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => {
            let texts = blocks.iter().filter_map(|block| block["text"].as_str());
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    };
    let text = without_block(&text, "system-reminder");
    let text = text.replace("<tool_use_error>", "").replace("</tool_use_error>", "");
    plain(text.trim())
}

/// Complète un appel avec son résultat : `block` est le `tool_result`, `record` la ligne du journal.
pub fn finish(tool: &mut ChatTool, input: &Value, block: &Value, record: &Value, cwd: &Path) {
    let details = &record["toolUseResult"];
    let denied =
        !record["toolDenialKind"].is_null() || record["permissionDecision"]["decision"] == "reject";
    // Arrêté en cours de route : ce n'est pas un refus, même si le journal le note ainsi.
    let stopped = record["toolCallEnded"] == "stopped_during_run";
    tool.state = if denied && !stopped {
        ToolState::Denied
    } else if stopped || details["interrupted"] == true {
        ToolState::Stopped
    } else if block["is_error"] == true {
        ToolState::Failed
    } else {
        ToolState::Done
    };
    if tool.action == ToolAction::Question {
        tool.answers = answers(input, &details["answers"]);
        return;
    }
    if tool.action == ToolAction::Plan && tool.state == ToolState::Done {
        return;
    }
    if tool.action == ToolAction::Edit && tool.state == ToolState::Done {
        tool.files = applied(input, details, cwd);
        if !tool.files.is_empty() {
            return;
        }
    }
    let (output, truncated) = cut(&result_text(&block["content"]), OUTPUT_LIMIT);
    tool.output = (!output.is_empty() && !denied).then_some(output);
    tool.output_truncated = truncated;
}

fn answers(input: &Value, given: &Value) -> Vec<GivenAnswer> {
    let questions = input["questions"].as_array().into_iter().flatten();
    questions
        .filter_map(|question| {
            let text = question["question"].as_str()?;
            let given = given[text].as_str().filter(|given| !given.is_empty());
            let labels = |given: &str| {
                let parts: Vec<&str> = given.split(", ").collect();
                let options = question["options"].as_array().into_iter().flatten();
                let known: Vec<&str> =
                    options.filter_map(|option| option["label"].as_str()).collect();
                // Une réponse libre peut contenir des virgules : elle reste entière.
                if question["multiSelect"] == true && parts.iter().all(|part| known.contains(part))
                {
                    parts.into_iter().map(str::to_owned).collect()
                } else {
                    vec![given.to_owned()]
                }
            };
            Some(GivenAnswer {
                question: text.to_owned(),
                answers: given.map_or_else(Vec::new, labels),
            })
        })
        .collect()
}

/// Modification faite, d'après le `structuredPatch` que le journal en garde.
fn applied(input: &Value, details: &Value, cwd: &Path) -> Vec<FileChange> {
    let Some(path) = details["filePath"].as_str().or_else(|| input["file_path"].as_str()) else {
        return Vec::new();
    };
    let hunks = details["structuredPatch"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut lines = Vec::new();
    for hunk in hunks {
        let number = |key: &str| hunk[key].as_u64().unwrap_or(0);
        lines.push(format!(
            "@@ -{},{} +{},{} @@",
            number("oldStart"),
            number("oldLines"),
            number("newStart"),
            number("newLines")
        ));
        let body = hunk["lines"].as_array().into_iter().flatten();
        lines.extend(body.filter_map(Value::as_str).map(str::to_owned));
    }
    // Un fichier créé n'a pas de morceaux : tout son contenu est nouveau.
    if lines.is_empty() {
        let content = details["content"].as_str().or_else(|| input["content"].as_str());
        let Some(content) = content else { return Vec::new() };
        lines = hunk(&[], &content.lines().collect::<Vec<_>>(), 1);
    }
    vec![change(relative(path, cwd), &lines)]
}

/// Modification proposée, avant que l'outil ne l'ait faite.
pub fn proposed(input: &Value, cwd: &Path) -> Vec<FileChange> {
    let Some(path) = input["file_path"].as_str() else { return Vec::new() };
    let lines = if let Some(content) = input["content"].as_str() {
        hunk(&[], &content.lines().collect::<Vec<_>>(), 1)
    } else {
        let single = [input.clone()];
        let edits = input["edits"].as_array().map_or(&single[..], Vec::as_slice);
        let current = readable(Path::new(path));
        let mut lines = Vec::new();
        for edit in edits {
            let (Some(old), Some(new)) = (edit["old_string"].as_str(), edit["new_string"].as_str())
            else {
                continue;
            };
            let found = current
                .as_deref()
                .and_then(|text| text.find(old).map(|at| text[..at].matches('\n').count() + 1));
            let old: Vec<&str> = old.lines().collect();
            let new: Vec<&str> = new.lines().collect();
            lines.extend(hunk(&old, &new, found.unwrap_or(1)));
        }
        lines
    };
    if lines.is_empty() { Vec::new() } else { vec![change(relative(path, cwd), &lines)] }
}

fn readable(path: &Path) -> Option<String> {
    let small = std::fs::metadata(path).ok()?;
    (small.is_file() && small.len() <= READ_LIMIT).then(|| std::fs::read_to_string(path).ok())?
}

/// Un morceau unifié : ce qui est commun au début et à la fin sert de contexte, le milieu est
/// comparé ligne à ligne.
fn hunk(old: &[&str], new: &[&str], start: usize) -> Vec<String> {
    let head = old.iter().zip(new).take_while(|(left, right)| left == right).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let (skip, keep) = (head.saturating_sub(CONTEXT), tail.min(CONTEXT));
    let (old_end, new_end) = (old.len() - tail, new.len() - tail);
    let mut lines = Vec::new();
    let first = if old.is_empty() { 0 } else { start + skip };
    lines.push(format!(
        "@@ -{},{} +{},{} @@",
        first,
        old_end + keep - skip,
        start + skip,
        new_end + keep - skip
    ));
    lines.extend(old[skip..head].iter().map(|line| format!(" {line}")));
    compare(&old[head..old_end], &new[head..new_end], &mut lines);
    lines.extend(old[old_end..old_end + keep].iter().map(|line| format!(" {line}")));
    lines
}

fn compare(old: &[&str], new: &[&str], lines: &mut Vec<String>) {
    let (rows, columns) = (old.len(), new.len());
    if rows.saturating_mul(columns) > COMPARE_LIMIT {
        lines.extend(old.iter().map(|line| format!("-{line}")));
        lines.extend(new.iter().map(|line| format!("+{line}")));
        return;
    }
    // Plus longue suite commune, calculée depuis la fin.
    let mut common = vec![0_u32; (rows + 1) * (columns + 1)];
    let at = |row: usize, column: usize| row * (columns + 1) + column;
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            common[at(row, column)] = if old[row] == new[column] {
                common[at(row + 1, column + 1)] + 1
            } else {
                common[at(row + 1, column)].max(common[at(row, column + 1)])
            };
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < rows || column < columns {
        if row < rows && column < columns && old[row] == new[column] {
            lines.push(format!(" {}", old[row]));
            (row, column) = (row + 1, column + 1);
        } else if row < rows
            && (column == columns || common[at(row + 1, column)] >= common[at(row, column + 1)])
        {
            lines.push(format!("-{}", old[row]));
            row += 1;
        } else {
            lines.push(format!("+{}", new[column]));
            column += 1;
        }
    }
}

fn change(path: String, lines: &[String]) -> FileChange {
    let count = |sign| {
        u32::try_from(lines.iter().filter(|line| line.starts_with(sign)).count())
            .unwrap_or(u32::MAX)
    };
    let kept = lines.len().min(PATCH_LINES);
    let (patch, cut_short) = cut(&lines[..kept].join("\n"), 4 * OUTPUT_LIMIT);
    FileChange {
        path,
        added: count('+'),
        removed: count('-'),
        patch,
        truncated: cut_short || kept < lines.len(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_proposed_edit_is_a_unified_hunk() {
        let input =
            json!({"file_path": "/p/a.ts", "old_string": "a\nb\nc", "new_string": "a\nB\nc\nd"});
        let files = proposed(&input, Path::new("/p"));
        assert_eq!(files[0].path, "a.ts");
        assert_eq!((files[0].added, files[0].removed), (2, 1));
        assert_eq!(files[0].patch, "@@ -1,3 +1,4 @@\n a\n-b\n+B\n c\n+d");
        let written =
            proposed(&json!({"file_path": "/x/b", "content": "un\ndeux\n"}), Path::new("/p"));
        assert_eq!((written[0].path.as_str(), written[0].added), ("/x/b", 2));
        assert_eq!(written[0].patch, "@@ -0,0 +1,2 @@\n+un\n+deux");
    }

    #[test]
    fn terminal_colours_and_reminders_are_removed() {
        assert_eq!(plain("\u{1b}[2mCompacted\u{1b}[22m\r"), "Compacted");
        let content = json!("ok\n<system-reminder>\ncaché\n</system-reminder>");
        assert_eq!(result_text(&content), "ok");
    }
}
