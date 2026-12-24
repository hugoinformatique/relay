//! Demandes transmises par le hook `PermissionRequest` : ce qu'elles montrent, et la décision rendue.

use std::collections::BTreeMap;
use std::path::Path;

use relay_protocol::chat::{
    ApprovalChoice, ChatQuestion, ChatReply, ChoiceEffect, QuestionOption, RequestContent,
};
use serde_json::{Value, json};

use super::tools;
use crate::error::{ApiError, ApiResult};

const QUESTION: &str = "AskUserQuestion";
const PLAN: &str = "ExitPlanMode";
const REFUSED: &str = "The user declined this action.";
const DISMISSED: &str = "The user dismissed the questions without answering.";

/// Demande telle que reçue, gardée pour construire la réponse.
#[derive(Debug, Clone)]
pub struct Asked {
    pub tool: String,
    pub input: Value,
    suggestions: Vec<Value>,
}

impl Asked {
    pub fn read(hook: &Value) -> Option<Self> {
        Some(Self {
            tool: hook["tool_name"].as_str()?.to_owned(),
            input: hook["tool_input"].clone(),
            suggestions: hook["permission_suggestions"].as_array().cloned().unwrap_or_default(),
        })
    }

    pub fn content(&self, cwd: &Path) -> RequestContent {
        match self.tool.as_str() {
            QUESTION if !questions(&self.input).is_empty() => {
                RequestContent::Questions { questions: questions(&self.input) }
            }
            PLAN => RequestContent::Plan {
                plan: self.input["plan"].as_str().unwrap_or_default().to_owned(),
                choices: [
                    ("edits", ChoiceEffect::AcceptEdits),
                    ("allow", ChoiceEffect::AllowOnce),
                    ("deny", ChoiceEffect::Deny),
                ]
                .map(|(id, effect)| choice(id, effect, None))
                .into(),
            },
            _ => {
                let mut tool = tools::call(&self.tool, &self.input, cwd);
                tool.files = tools::proposed(&self.input, cwd);
                let mut choices = vec![choice("allow", ChoiceEffect::AllowOnce, None)];
                choices.extend(self.suggestions.iter().enumerate().filter_map(suggested));
                choices.push(choice("deny", ChoiceEffect::Deny, None));
                RequestContent::Approval { tool: Box::new(tool), reason: None, choices }
            }
        }
    }

    /// Ce que le hook écrira : la décision que Claude Code attend.
    pub fn decide(&self, content: &RequestContent, reply: ChatReply) -> ApiResult<Value> {
        let decision = match (content, reply) {
            (RequestContent::Questions { questions }, ChatReply::Answers { answers }) => {
                let mut input = self.input.clone();
                input["answers"] = answered(questions, &answers)?;
                json!({ "behavior": "allow", "updatedInput": input })
            }
            (RequestContent::Questions { .. }, ChatReply::Dismiss) => {
                json!({ "behavior": "deny", "message": DISMISSED })
            }
            (
                RequestContent::Approval { choices, .. } | RequestContent::Plan { choices, .. },
                ChatReply::Choice { id, message },
            ) => {
                if !choices.iter().any(|choice| choice.id == id) {
                    return Err(invalid("unknown choice"));
                }
                let message = message.filter(|message| !message.trim().is_empty());
                if id == "deny" {
                    json!({ "behavior": "deny", "message": message.as_deref().unwrap_or(REFUSED) })
                } else if self.tool == PLAN {
                    let mode = if id == "edits" { "acceptEdits" } else { "default" };
                    // Sans `updatedInput`, le dialogue du plan reste ouvert.
                    json!({ "behavior": "allow", "updatedInput": self.input, "updatedPermissions": [
                        { "type": "setMode", "mode": mode, "destination": "session" }
                    ] })
                } else {
                    let index = id.strip_prefix('s').and_then(|index| index.parse::<usize>().ok());
                    match index.and_then(|index| self.suggestions.get(index)) {
                        Some(kept) => json!({ "behavior": "allow", "updatedPermissions": [kept] }),
                        None => json!({ "behavior": "allow" }),
                    }
                }
            }
            _ => return Err(invalid("this reply does not fit the request")),
        };
        Ok(json!({ "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": decision,
        } }))
    }
}

fn invalid(message: &str) -> ApiError {
    ApiError::invalid("invalid_reply", message)
}

fn choice(id: &str, effect: ChoiceEffect, scope: Option<String>) -> ApprovalChoice {
    ApprovalChoice { id: id.to_owned(), effect, scope }
}

/// Une proposition de Claude Code. Celles qu'on ne sait pas décrire ne sont pas offertes.
fn suggested((index, suggestion): (usize, &Value)) -> Option<ApprovalChoice> {
    let lasting = if suggestion["destination"] == "session" {
        ChoiceEffect::AllowSession
    } else {
        ChoiceEffect::AllowAlways
    };
    let texts = |key: &str| suggestion[key].as_array().into_iter().flatten();
    let (effect, scope) = match suggestion["type"].as_str()? {
        "setMode" if suggestion["mode"] == "acceptEdits" => (ChoiceEffect::AcceptEdits, None),
        "addRules" if suggestion["behavior"].as_str().is_none_or(|kind| kind == "allow") => {
            let rule = |rule: &Value| {
                let name = rule["toolName"].as_str()?;
                let content = rule["ruleContent"].as_str();
                Some(content.map_or_else(|| name.to_owned(), |text| format!("{name}({text})")))
            };
            let rules: Vec<String> = texts("rules").filter_map(rule).collect();
            (lasting, Some(rules.join(", ")))
        }
        "addDirectories" => {
            let folders: Vec<&str> = texts("directories").filter_map(Value::as_str).collect();
            (lasting, Some(folders.join(", ")))
        }
        _ => return None,
    };
    let empty = scope.as_ref().is_some_and(String::is_empty);
    (!empty).then(|| choice(&format!("s{index}"), effect, scope))
}

fn questions(input: &Value) -> Vec<ChatQuestion> {
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let option = |option: &Value| {
        Some(QuestionOption {
            label: text(&option["label"])?,
            description: text(&option["description"]),
            preview: text(&option["preview"]),
        })
    };
    let question = |(index, question): (usize, &Value)| {
        Some(ChatQuestion {
            id: format!("q{index}"),
            header: text(&question["header"]),
            question: text(&question["question"])?,
            options: question["options"].as_array()?.iter().filter_map(option).collect(),
            multiple: question["multiSelect"] == true,
            free_text: true,
            secret: false,
        })
    };
    let all = input["questions"].as_array().into_iter().flatten();
    all.enumerate().filter_map(question).collect()
}

/// `answers` de l'outil : texte de la question vers libellé, ou libellés séparés par des virgules.
fn answered(questions: &[ChatQuestion], given: &BTreeMap<String, Vec<String>>) -> ApiResult<Value> {
    let mut answers = serde_json::Map::new();
    for (id, values) in given {
        let question = questions.iter().find(|question| question.id == *id);
        let question = question.ok_or_else(|| invalid("unknown question"))?;
        let values: Vec<&str> =
            values.iter().map(|value| value.trim()).filter(|value| !value.is_empty()).collect();
        if values.len() > 1 && !question.multiple {
            return Err(invalid("only one answer is allowed"));
        }
        if !values.is_empty() {
            answers.insert(question.question.clone(), values.join(", ").into());
        }
    }
    if answers.is_empty() {
        return Err(invalid("no answer"));
    }
    Ok(answers.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_become_choices_and_come_back_untouched() {
        let hook = json!({
            "tool_name": "Bash",
            "tool_input": { "command": "npm test" },
            "permission_suggestions": [
                { "type": "addRules", "behavior": "allow", "destination": "localSettings",
                  "rules": [{ "toolName": "Bash", "ruleContent": "npm test:*" }] },
                { "type": "setMode", "mode": "acceptEdits", "destination": "session" },
                { "type": "somethingNew" },
            ],
        });
        let asked = Asked::read(&hook).unwrap();
        let content = asked.content(Path::new("/p"));
        let RequestContent::Approval { choices, .. } = &content else { panic!("{content:?}") };
        let shown: Vec<_> =
            choices.iter().map(|choice| (choice.id.as_str(), choice.effect)).collect();
        assert_eq!(
            shown,
            [
                ("allow", ChoiceEffect::AllowOnce),
                ("s0", ChoiceEffect::AllowAlways),
                ("s1", ChoiceEffect::AcceptEdits),
                ("deny", ChoiceEffect::Deny),
            ]
        );
        assert_eq!(choices[1].scope.as_deref(), Some("Bash(npm test:*)"));
        let reply = ChatReply::Choice { id: "s0".into(), message: None };
        let decision = asked.decide(&content, reply).unwrap();
        let decision = &decision["hookSpecificOutput"]["decision"];
        assert_eq!(decision["updatedPermissions"][0], hook["permission_suggestions"][0]);
        let unknown = ChatReply::Choice { id: "s9".into(), message: None };
        assert!(asked.decide(&content, unknown).is_err());
    }

    #[test]
    fn answers_are_keyed_by_question_text() {
        let hook = json!({ "tool_name": "AskUserQuestion", "tool_input": { "questions": [
            { "question": "Couleur ?", "options": [{ "label": "Vert" }] },
            { "question": "Pages ?", "multiSelect": true, "options": [{ "label": "A" }] },
        ] } });
        let asked = Asked::read(&hook).unwrap();
        let content = asked.content(Path::new("/p"));
        let answers = |one: &[&str]| ChatReply::Answers {
            answers: BTreeMap::from([
                ("q0".to_owned(), one.iter().map(|value| (*value).to_owned()).collect()),
                ("q1".to_owned(), vec!["A".to_owned(), "B".to_owned()]),
            ]),
        };
        let decision = asked.decide(&content, answers(&["Vert"])).unwrap();
        let input = &decision["hookSpecificOutput"]["decision"]["updatedInput"];
        assert_eq!(input["answers"], json!({ "Couleur ?": "Vert", "Pages ?": "A, B" }));
        assert_eq!(input["questions"], hook["tool_input"]["questions"]);
        assert!(asked.decide(&content, answers(&["Vert", "Bleu"])).is_err());
    }
}
