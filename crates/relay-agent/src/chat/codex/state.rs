//! Ce que le protocole raconte d'une conversation, appliqué au fil. Aucune entrée-sortie.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use relay_protocol::chat::{
    ApprovalChoice, ChatAgent, ChatContent, ChatQuestion, ChatReply, ChatRequest, ChatTask,
    ChoiceEffect, NoticeKind, QuestionOption, RequestContent, TaskState, ToolAction, ToolState,
};
use relay_protocol::usage::TokenUsage;
use serde_json::{Value, json};

use super::items::{self, str_of};
use crate::chat::thread::Thread;
use crate::util::now_ms;

const MAX_AGENTS: usize = 64;

/// Une demande du service en attente de réponse.
struct Pending {
    /// Identifiant JSON-RPC, à rendre tel quel.
    rpc: Value,
    thread_id: String,
    turn: String,
    request: ChatRequest,
    answer: Answer,
}

enum Answer {
    /// Décision envoyée pour chaque choix proposé.
    Decision(Vec<(String, Value)>),
    Permissions(Value),
    Questions,
}

/// Ce qu'il faut envoyer au service après une réponse.
#[derive(Debug, PartialEq)]
pub(super) struct Response {
    pub rpc: Value,
    pub result: Value,
    /// Explication d'un refus, à glisser dans le tour en cours.
    pub message: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ReplyError {
    Closed,
    Invalid,
}

pub(super) struct Conversation {
    pub id: String,
    pub cwd: PathBuf,
    /// Tour en cours de la conversation principale.
    pub turn: Option<String>,
    /// Éléments encore ouverts (texte en cours, appel en cours), par conversation.
    open: HashMap<String, HashSet<String>>,
    pub agents: Vec<ChatAgent>,
    /// Fils des sous-agents.
    pub children: HashMap<String, Thread>,
    /// Élément du fil principal qui a lancé chaque sous-agent.
    calls: HashMap<String, String>,
    pending: Vec<Pending>,
}

fn key(turn: &str, item: &str) -> String {
    format!("{turn}:{item}")
}

/// Le message d'une erreur ; Codex y met parfois la réponse JSON entière de l'API.
fn error_text(error: &Value) -> Option<String> {
    let message = str_of(error, "message")?;
    let inner = serde_json::from_str::<Value>(message).ok();
    let inner = inner.as_ref().and_then(|value| str_of(value.get("error")?, "message"));
    Some(items::clip(inner.unwrap_or(message), 2048).0)
}

/// Comment un tour s'est mal terminé.
fn ending(turn: &Value) -> Option<ChatContent> {
    match str_of(turn, "status")? {
        "interrupted" => Some(ChatContent::Notice { kind: NoticeKind::Interrupted, text: None }),
        "failed" => {
            let text = turn.get("error").and_then(error_text);
            Some(ChatContent::Notice { kind: NoticeKind::Error, text })
        }
        _ => None,
    }
}

/// Le tour s'est arrêté sur la limite d'utilisation du compte.
fn limited(turn: &Value) -> bool {
    turn.pointer("/error/codexErrorInfo").and_then(Value::as_str) == Some("usageLimitExceeded")
}

fn choice(id: &str, effect: ChoiceEffect, scope: Option<String>) -> ApprovalChoice {
    ApprovalChoice { id: id.to_owned(), effect, scope }
}

/// Les décisions proposées pour une commande. Le refus qui laisse le tour continuer est toujours
/// accepté par le service, même s'il ne le cite pas.
fn command_choices(params: &Value) -> (Vec<ApprovalChoice>, Vec<(String, Value)>) {
    let offered = params.get("availableDecisions").and_then(Value::as_array).cloned();
    let offered = offered.unwrap_or_else(|| vec![json!("accept"), json!("acceptForSession")]);
    let mut choices = Vec::new();
    let mut decisions = Vec::new();
    for (index, decision) in offered.iter().enumerate() {
        let found = if let Some(name) = decision.as_str() {
            match name {
                "accept" => Some(("accept".to_owned(), ChoiceEffect::AllowOnce, None)),
                "acceptForSession" => Some((
                    "accept_session".to_owned(),
                    ChoiceEffect::AllowSession,
                    str_of(params, "command").map(items::shell_command),
                )),
                _ => None,
            }
        } else if let Some(rule) = decision.get("acceptWithExecpolicyAmendment") {
            let words = rule.get("execpolicy_amendment").and_then(Value::as_array);
            let scope = words
                .map(|words| words.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
            Some(("accept_rule".to_owned(), ChoiceEffect::AllowAlways, scope))
        } else if let Some(rule) = decision.get("applyNetworkPolicyAmendment") {
            let rule = rule.get("network_policy_amendment");
            let allow = rule.and_then(|rule| str_of(rule, "action")) == Some("allow");
            let host = rule.and_then(|rule| str_of(rule, "host")).map(str::to_owned);
            allow.then(|| (format!("accept_host_{index}"), ChoiceEffect::AllowAlways, host))
        } else {
            None
        };
        if let Some((id, effect, scope)) = found {
            choices.push(choice(&id, effect, scope));
            decisions.push((id, json!({ "decision": decision })));
        }
    }
    choices.push(choice("decline", ChoiceEffect::Deny, None));
    decisions.push(("decline".to_owned(), json!({"decision": "decline"})));
    (choices, decisions)
}

fn fixed_choices(
    offered: &[(&str, ChoiceEffect, Value)],
) -> (Vec<ApprovalChoice>, Vec<(String, Value)>) {
    offered
        .iter()
        .map(|(id, effect, result)| (choice(id, *effect, None), ((*id).to_owned(), result.clone())))
        .unzip()
}

fn questions(params: &Value) -> Vec<ChatQuestion> {
    let questions = params.get("questions").and_then(Value::as_array).map(Vec::as_slice);
    questions
        .unwrap_or_default()
        .iter()
        .filter_map(|question| {
            let options: Vec<QuestionOption> = question
                .get("options")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(|option| {
                    Some(QuestionOption {
                        label: str_of(option, "label")?.to_owned(),
                        description: str_of(option, "description").map(str::to_owned),
                        preview: None,
                    })
                })
                .collect();
            let flag = |name: &str| question.get(name).and_then(Value::as_bool) == Some(true);
            Some(ChatQuestion {
                id: str_of(question, "id")?.to_owned(),
                header: str_of(question, "header").map(str::to_owned),
                question: str_of(question, "question")?.to_owned(),
                multiple: false,
                free_text: flag("isOther") || options.is_empty(),
                secret: flag("isSecret"),
                options,
            })
        })
        .collect()
}

impl Conversation {
    pub fn new(id: String, cwd: PathBuf) -> Self {
        Self {
            id,
            cwd,
            turn: None,
            open: HashMap::new(),
            agents: Vec::new(),
            children: HashMap::new(),
            calls: HashMap::new(),
            pending: Vec::new(),
        }
    }

    fn knows(&self, thread_id: &str) -> bool {
        thread_id == self.id || self.children.contains_key(thread_id)
    }

    /// Le fil d'une conversation suivie.
    fn target<'a>(&'a mut self, main: &'a mut Thread, thread_id: &str) -> &'a mut Thread {
        match self.children.get_mut(thread_id) {
            Some(child) => child,
            None => main,
        }
    }

    /// Range un élément et retient s'il reste ouvert.
    fn put(
        &mut self,
        main: &mut Thread,
        thread_id: &str,
        key: &str,
        at_ms: Option<i64>,
        content: ChatContent,
    ) {
        let open = match &content {
            ChatContent::Assistant { streaming, .. } => *streaming,
            // Un sous-agent peut survivre au tour qui l'a lancé.
            ChatContent::Tool(tool) => {
                tool.state == ToolState::Running && tool.action != ToolAction::Agent
            }
            _ => false,
        };
        let keys = self.open.entry(thread_id.to_owned()).or_default();
        if open {
            keys.insert(key.to_owned());
        } else {
            keys.remove(key);
        }
        self.target(main, thread_id).put(key, at_ms, content);
    }

    fn item(&mut self, main: &mut Thread, thread_id: &str, turn: &str, item: &Value, live: bool) {
        let Some(id) = str_of(item, "id") else { return };
        let at_ms = item.get("startedAtMs").and_then(Value::as_i64);
        if thread_id == self.id {
            self.agent_item(main, turn, item, at_ms);
        }
        if let Some(content) = items::content(item, &self.cwd, live) {
            let key = key(turn, id);
            // Un appel de sous-agent déjà terminé ne repart pas sur un message redonné.
            if str_of(item, "type") == Some("subAgentActivity")
                && self.target(main, thread_id).get(&key).is_some()
            {
                return;
            }
            self.put(main, thread_id, &key, at_ms, content);
        }
        if let Some(agent) = self.agents.iter_mut().find(|agent| agent.id == thread_id)
            && let Some(ChatContent::Tool(tool)) =
                self.children.get(thread_id).and_then(|child| child.get(&key(turn, id)))
        {
            agent.activity = tool.subject.clone().or_else(|| Some(tool.name.clone()));
        }
    }

    fn agent(&mut self, id: &str) -> Option<&mut ChatAgent> {
        if !self.children.contains_key(id) {
            if self.children.len() >= MAX_AGENTS || id == self.id {
                return None;
            }
            self.children.insert(id.to_owned(), Thread::default());
            self.agents.push(ChatAgent {
                id: id.to_owned(),
                kind: None,
                title: None,
                state: ToolState::Running,
                model: None,
                tokens: None,
                started_at_ms: None,
                ended_at_ms: None,
                activity: None,
            });
        }
        self.agents.iter_mut().find(|agent| agent.id == id)
    }

    fn agent_state(&mut self, main: &mut Thread, id: &str, state: ToolState, at_ms: Option<i64>) {
        let Some(agent) = self.agent(id) else { return };
        agent.state = state;
        agent.ended_at_ms = (state != ToolState::Running).then_some(at_ms).flatten();
        let Some(call) = self.calls.get(id) else { return };
        if let Some(ChatContent::Tool(tool)) = main.get(call) {
            let mut tool = tool.clone();
            tool.state = state;
            main.put(call, None, ChatContent::Tool(tool));
        }
    }

    /// Les sous-agents se découvrent par les éléments du fil principal.
    fn agent_item(&mut self, main: &mut Thread, turn: &str, item: &Value, at_ms: Option<i64>) {
        match str_of(item, "type") {
            Some("subAgentActivity") => {
                let Some(id) = str_of(item, "agentThreadId") else { return };
                let kind = str_of(item, "kind").unwrap_or_default();
                let Some(agent) = self.agent(id) else { return };
                if let Some(path) = str_of(item, "agentPath") {
                    agent.title = path.rsplit('/').next().map(str::to_owned);
                }
                if let Some(model) = str_of(item, "model") {
                    agent.model = Some(model.to_owned());
                }
                match kind {
                    "started" => {
                        agent.started_at_ms = agent.started_at_ms.or(at_ms);
                        if let Some(call) = str_of(item, "id") {
                            self.calls.insert(id.to_owned(), key(turn, call));
                        }
                    }
                    "completed" => self.agent_state(main, id, ToolState::Done, at_ms),
                    "interrupted" => self.agent_state(main, id, ToolState::Stopped, at_ms),
                    _ => {}
                }
            }
            Some("collabAgentToolCall") => {
                let receivers = item.get("receiverThreadIds").and_then(Value::as_array);
                for id in receivers.into_iter().flatten().filter_map(Value::as_str) {
                    let model = str_of(item, "model").map(str::to_owned);
                    let title = str_of(item, "prompt").map(|prompt| items::clip(prompt, 80).0);
                    if let Some(agent) = self.agent(id) {
                        agent.model = model.or_else(|| agent.model.take());
                        agent.title = agent.title.take().or(title);
                        agent.started_at_ms = agent.started_at_ms.or(at_ms);
                    }
                }
                let states = item.get("agentsStates").and_then(Value::as_object);
                for (id, state) in states.into_iter().flatten() {
                    let state = match str_of(state, "status") {
                        Some("pendingInit" | "running") => ToolState::Running,
                        Some("completed" | "shutdown") => ToolState::Done,
                        Some("errored" | "notFound") => ToolState::Failed,
                        Some("interrupted") => ToolState::Stopped,
                        _ => continue,
                    };
                    self.agent_state(main, id, state, at_ms);
                }
            }
            _ => {}
        }
    }

    /// Fin d'un tour : plus rien n'y est en cours, ni demande en attente.
    fn close_turn(&mut self, main: &mut Thread, thread_id: &str, turn: &Value) {
        let prefix = key(str_of(turn, "id").unwrap_or_default(), "");
        let mut ended = Vec::new();
        if let Some(open) = self.open.get_mut(thread_id) {
            open.retain(|key| {
                let inside = key.starts_with(&prefix);
                if inside {
                    ended.push(key.clone());
                }
                !inside
            });
        }
        ended.sort();
        for key in ended {
            let thread = self.target(main, thread_id);
            let content = match thread.get(&key) {
                Some(ChatContent::Assistant { text, .. }) => {
                    ChatContent::Assistant { text: text.clone(), streaming: false }
                }
                Some(ChatContent::Tool(tool)) => {
                    let mut tool = tool.clone();
                    tool.state = ToolState::Stopped;
                    ChatContent::Tool(tool)
                }
                _ => continue,
            };
            thread.put(&key, None, content);
        }
        if let (Some(id), Some(content)) = (str_of(turn, "id"), ending(turn)) {
            let at_ms = turn.get("completedAt").and_then(Value::as_i64).map(|at| at * 1000);
            self.target(main, thread_id).put(&key(id, "end"), at_ms, content);
        }
        let turn = str_of(turn, "id").unwrap_or_default();
        self.pending.retain(|pending| pending.thread_id != thread_id || pending.turn != turn);
    }

    /// Rejoue l'historique : les tours et leurs éléments, du plus ancien au plus récent. Pour un
    /// sous-agent, `thread` est son propre fil, sorti de `children` le temps de l'appel.
    pub fn history(
        &mut self,
        thread: &mut Thread,
        thread_id: &str,
        turns: &[Value],
        entries: &[Value],
    ) {
        let running: HashMap<&str, bool> = turns
            .iter()
            .filter_map(|turn| Some((str_of(turn, "id")?, str_of(turn, "status")? == "inProgress")))
            .collect();
        let known =
            |entry: &&Value| str_of(entry, "turnId").is_some_and(|id| running.contains_key(id));
        // Les éléments et les tours sont lus par pages : l'une peut remonter plus loin que l'autre.
        let listed = entries.iter().find(known).and_then(|entry| str_of(entry, "turnId"));
        let start = turns.iter().position(|turn| str_of(turn, "id") == listed).unwrap_or(0);
        let older =
            if listed.is_some() { entries.iter().take_while(|e| !known(e)).count() } else { 0 };
        for entry in &entries[..older] {
            self.entry(thread, thread_id, entry, false);
        }
        let mut entries = entries[older..].iter().peekable();
        for turn in &turns[start..] {
            let Some(id) = str_of(turn, "id") else { continue };
            while let Some(entry) = entries.next_if(|entry| str_of(entry, "turnId") == Some(id)) {
                self.entry(thread, thread_id, entry, running.get(id) == Some(&true));
            }
            if running.get(id) != Some(&true) {
                self.close_turn(thread, thread_id, turn);
            } else if thread_id == self.id {
                self.turn = Some(id.to_owned());
            }
        }
        // Tours absents de la liste : plus récents qu'elle, donc en cours.
        for entry in entries {
            self.entry(thread, thread_id, entry, true);
        }
    }

    fn entry(&mut self, main: &mut Thread, thread_id: &str, entry: &Value, live: bool) {
        if let (Some(turn), Some(item)) = (str_of(entry, "turnId"), entry.get("item")) {
            self.item(main, thread_id, turn, item, live);
        }
    }

    /// Ajoute du texte à un élément que le service est en train d'écrire.
    fn delta(&mut self, main: &mut Thread, method: &str, params: &Value) {
        let (Some(thread_id), Some(turn), Some(item), Some(delta)) = (
            str_of(params, "threadId"),
            str_of(params, "turnId"),
            str_of(params, "itemId"),
            str_of(params, "delta"),
        ) else {
            return;
        };
        let key = key(turn, item);
        let thread = self.target(main, thread_id);
        let content = match (method, thread.get(&key)) {
            (
                "item/agentMessage/delta" | "item/plan/delta",
                Some(ChatContent::Assistant { text, streaming }),
            ) => ChatContent::Assistant { text: format!("{text}{delta}"), streaming: *streaming },
            ("item/reasoning/summaryTextDelta", Some(ChatContent::Reasoning { text })) => {
                ChatContent::Reasoning { text: format!("{text}{delta}") }
            }
            // Un raisonnement vide n'a pas encore été rangé.
            ("item/reasoning/summaryTextDelta", None) => {
                ChatContent::Reasoning { text: delta.to_owned() }
            }
            ("item/commandExecution/outputDelta", Some(ChatContent::Tool(tool))) => {
                let mut tool = tool.clone();
                items::append_output(&mut tool, delta);
                ChatContent::Tool(tool)
            }
            _ => return,
        };
        thread.put(&key, None, content);
    }

    fn plan(&mut self, main: &mut Thread, thread_id: &str, params: &Value) {
        let (Some(turn), Some(steps)) =
            (str_of(params, "turnId"), params.get("plan").and_then(Value::as_array))
        else {
            return;
        };
        let mut tool = items::tool("update_plan", ToolAction::Tasks, ToolState::Done);
        tool.title = str_of(params, "explanation").map(str::to_owned);
        tool.tasks = steps
            .iter()
            .filter_map(|step| {
                let state = match str_of(step, "status")? {
                    "completed" => TaskState::Done,
                    "inProgress" => TaskState::Active,
                    _ => TaskState::Pending,
                };
                Some(ChatTask { label: str_of(step, "step")?.to_owned(), state })
            })
            .collect();
        self.target(main, thread_id).put(
            &key(turn, "plan"),
            Some(now_ms()),
            ChatContent::Tool(tool),
        );
    }

    /// Applique une notification ou une demande du service.
    pub fn apply(&mut self, main: &mut Thread, message: &Value) {
        let (Some(method), Some(params)) = (str_of(message, "method"), message.get("params"))
        else {
            return;
        };
        if method == "thread/started" {
            let Some(child) = params.get("thread") else { return };
            let parent = str_of(child, "parentThreadId");
            if parent.is_some_and(|parent| self.knows(parent))
                && let Some(id) = str_of(child, "id")
                && let Some(agent) = self.agent(id)
            {
                agent.kind = str_of(child, "agentRole").map(str::to_owned);
                agent.title = agent
                    .title
                    .take()
                    .or_else(|| str_of(child, "agentNickname").map(str::to_owned));
                self.publish(main);
            }
            return;
        }
        // Le service sert toutes les sessions du compte : le reste ne nous regarde pas.
        let Some(thread_id) = str_of(params, "threadId").filter(|id| self.knows(id)) else {
            return;
        };
        let own = thread_id == self.id;
        if let Some(rpc) = message.get("id") {
            self.request(main, rpc, method, thread_id, params);
            self.publish(main);
            return;
        }
        match method {
            "turn/started" => {
                if own {
                    self.turn =
                        params.get("turn").and_then(|turn| str_of(turn, "id")).map(str::to_owned);
                    main.set_busy(true);
                    main.set_limited(false);
                } else {
                    self.agent_state(main, thread_id, ToolState::Running, None);
                    if let Some(child) = self.children.get_mut(thread_id) {
                        child.set_busy(true);
                    }
                }
            }
            "turn/completed" => {
                let Some(turn) = params.get("turn") else { return };
                self.close_turn(main, thread_id, turn);
                if own {
                    self.turn = None;
                    main.set_busy(false);
                    main.set_limited(limited(turn));
                } else {
                    let state = match str_of(turn, "status") {
                        Some("failed") => ToolState::Failed,
                        Some("interrupted") => ToolState::Stopped,
                        _ => ToolState::Done,
                    };
                    self.agent_state(main, thread_id, state, Some(now_ms()));
                    if let Some(child) = self.children.get_mut(thread_id) {
                        child.set_busy(false);
                    }
                }
            }
            "thread/status/changed" if own => {
                let kind = params.get("status").and_then(|status| str_of(status, "type"));
                main.set_busy(kind == Some("active"));
            }
            "item/started" | "item/completed" => {
                if let (Some(turn), Some(item)) = (str_of(params, "turnId"), params.get("item")) {
                    let done = method == "item/completed";
                    let mut item = item.clone();
                    if done && item.get("completedAtMs").is_none_or(Value::is_null) {
                        item["completedAtMs"] = json!(now_ms());
                    }
                    if own && !done {
                        self.turn = Some(turn.to_owned());
                    }
                    self.item(main, thread_id, turn, &item, true);
                }
            }
            "item/fileChange/patchUpdated" => {
                if let (Some(turn), Some(item), Some(changes)) =
                    (str_of(params, "turnId"), str_of(params, "itemId"), params.get("changes"))
                {
                    let key = key(turn, item);
                    let files = items::file_changes(changes, &self.cwd);
                    let thread = self.target(main, thread_id);
                    if let Some(ChatContent::Tool(tool)) = thread.get(&key) {
                        let mut tool = tool.clone();
                        tool.files = files;
                        thread.put(&key, None, ChatContent::Tool(tool));
                    }
                }
            }
            "item/reasoning/summaryPartAdded" => {
                if let (Some(turn), Some(item)) =
                    (str_of(params, "turnId"), str_of(params, "itemId"))
                {
                    let key = key(turn, item);
                    let thread = self.target(main, thread_id);
                    if let Some(ChatContent::Reasoning { text }) = thread.get(&key)
                        && !text.is_empty()
                    {
                        let text = format!("{text}\n\n");
                        thread.put(&key, None, ChatContent::Reasoning { text });
                    }
                }
            }
            "turn/plan/updated" => self.plan(main, thread_id, params),
            "thread/tokenUsage/updated" if !own => {
                let total = params.get("tokenUsage").and_then(|usage| usage.get("total"));
                if let (Some(total), Some(agent)) = (total, self.agent(thread_id)) {
                    agent.tokens = tokens(total);
                }
            }
            "serverRequest/resolved" => {
                let rpc = params.get("requestId");
                self.pending.retain(|pending| Some(&pending.rpc) != rpc);
            }
            _ => self.delta(main, method, params),
        }
        self.publish(main);
    }

    /// Reporte demandes et sous-agents dans le fil.
    pub fn publish(&self, main: &mut Thread) {
        main.set_requests(self.pending.iter().map(|pending| pending.request.clone()).collect());
        main.set_agents(self.agents.clone());
    }

    /// Les demandes connues ne valent que pour la connexion qui les a reçues.
    pub fn disconnected(&mut self, main: &mut Thread) {
        self.pending.clear();
        self.turn = None;
        main.set_busy(false);
        self.publish(main);
    }

    fn request(
        &mut self,
        main: &mut Thread,
        rpc: &Value,
        method: &str,
        thread_id: &str,
        params: &Value,
    ) {
        let item = str_of(params, "itemId").unwrap_or("request");
        let turn = str_of(params, "turnId").unwrap_or_default();
        let reason = str_of(params, "reason").map(str::to_owned);
        // L'appel tel que le fil le montre déjà, sinon tel que la demande le décrit.
        let known = match self.target(main, thread_id).get(&key(turn, item)) {
            Some(ChatContent::Tool(tool)) => Some(tool.clone()),
            _ => None,
        };
        let described = |name: &str, action| {
            known.clone().unwrap_or_else(|| items::tool(name, action, ToolState::Running))
        };
        let (content, answer) = match method {
            "item/commandExecution/requestApproval" => {
                let mut tool = described("shell", ToolAction::Command);
                tool.subject =
                    tool.subject.or_else(|| str_of(params, "command").map(items::shell_command));
                if let Some(network) = params.get("networkApprovalContext")
                    && let Some(host) = str_of(network, "host")
                {
                    tool.title = Some(format!("network access to {host}"));
                }
                let (choices, decisions) = command_choices(params);
                let tool = Box::new(tool);
                (RequestContent::Approval { tool, reason, choices }, Answer::Decision(decisions))
            }
            "item/fileChange/requestApproval" => {
                let tool = Box::new(described("apply_patch", ToolAction::Edit));
                let (choices, decisions) = fixed_choices(&[
                    ("accept", ChoiceEffect::AllowOnce, json!({"decision": "accept"})),
                    (
                        "accept_session",
                        ChoiceEffect::AllowSession,
                        json!({"decision": "acceptForSession"}),
                    ),
                    ("decline", ChoiceEffect::Deny, json!({"decision": "decline"})),
                ]);
                (RequestContent::Approval { tool, reason, choices }, Answer::Decision(decisions))
            }
            "item/permissions/requestApproval" => {
                let mut tool = described("request_permissions", ToolAction::Other);
                let wanted = params.get("permissions").cloned().unwrap_or_else(|| json!({}));
                tool.subject = Some(items::clip(&wanted.to_string(), 2048).0);
                let choices = vec![
                    choice("accept", ChoiceEffect::AllowOnce, None),
                    choice("accept_session", ChoiceEffect::AllowSession, None),
                    choice("decline", ChoiceEffect::Deny, None),
                ];
                let tool = Box::new(tool);
                (RequestContent::Approval { tool, reason, choices }, Answer::Permissions(wanted))
            }
            "item/tool/requestUserInput" => {
                (RequestContent::Questions { questions: questions(params) }, Answer::Questions)
            }
            "mcpServer/elicitation/request" => {
                let server = str_of(params, "serverName").unwrap_or("mcp");
                let mut tool = items::tool(server, ToolAction::Mcp, ToolState::Running);
                tool.subject = str_of(params, "url").map(str::to_owned);
                // Un formulaire à remplir reste au terminal : d'ici, on ne peut que le refuser.
                let form = params
                    .get("requestedSchema")
                    .and_then(|schema| schema.get("properties")?.as_object())
                    .is_some_and(|properties| !properties.is_empty());
                let mut offered =
                    vec![("decline", ChoiceEffect::Deny, json!({"action": "decline"}))];
                if !form {
                    let accept = json!({"action": "accept", "content": {}});
                    offered.insert(0, ("accept", ChoiceEffect::AllowOnce, accept));
                }
                let (choices, decisions) = fixed_choices(&offered);
                let reason = str_of(params, "message").map(str::to_owned);
                let tool = Box::new(tool);
                (RequestContent::Approval { tool, reason, choices }, Answer::Decision(decisions))
            }
            // Jetons, attestation, outils fournis par un client : pas à nous de répondre.
            _ => return,
        };
        let request = ChatRequest {
            id: format!("{item}-{rpc}").replace('"', ""),
            at_ms: params.get("startedAtMs").and_then(Value::as_i64).unwrap_or_else(now_ms),
            agent_id: (thread_id != self.id).then(|| thread_id.to_owned()),
            content,
        };
        self.pending.retain(|pending| pending.rpc != *rpc);
        let (rpc, thread_id, turn) = (rpc.clone(), thread_id.to_owned(), turn.to_owned());
        self.pending.push(Pending { rpc, thread_id, turn, request, answer });
    }

    /// Referme la demande et donne ce qu'il faut envoyer. Une seconde réponse est refusée.
    pub fn reply(&mut self, request: &str, reply: ChatReply) -> Result<Response, ReplyError> {
        let index = self
            .pending
            .iter()
            .position(|pending| pending.request.id == request)
            .ok_or(ReplyError::Closed)?;
        let mut message = None;
        let result = match (&self.pending[index].answer, reply) {
            (Answer::Decision(decisions), ChatReply::Choice { id, message: text }) => {
                let result = decisions.iter().find(|(known, _)| *known == id);
                let result = result.ok_or(ReplyError::Invalid)?.1.clone();
                if id == "decline" {
                    message = text.filter(|text| !text.trim().is_empty());
                }
                result
            }
            (Answer::Permissions(wanted), ChatReply::Choice { id, message: text }) => {
                let (granted, scope) = match id.as_str() {
                    "accept" => (wanted.clone(), "turn"),
                    "accept_session" => (wanted.clone(), "session"),
                    "decline" => {
                        message = text.filter(|text| !text.trim().is_empty());
                        (json!({}), "turn")
                    }
                    _ => return Err(ReplyError::Invalid),
                };
                json!({"permissions": granted, "scope": scope})
            }
            (Answer::Questions, ChatReply::Answers { answers }) => {
                let answers: BTreeMap<String, Value> = answers
                    .into_iter()
                    .map(|(id, answers)| (id, json!({ "answers": answers })))
                    .collect();
                json!({ "answers": answers })
            }
            (Answer::Questions, ChatReply::Dismiss) => json!({"answers": {}}),
            _ => return Err(ReplyError::Invalid),
        };
        let pending = self.pending.remove(index);
        message = message.filter(|_| pending.thread_id == self.id);
        Ok(Response { rpc: pending.rpc, result, message })
    }
}

fn tokens(total: &Value) -> Option<TokenUsage> {
    let count = |name: &str| total.get(name).and_then(Value::as_u64).unwrap_or(0);
    let input = total.get("inputTokens")?.as_u64()?;
    let (cache_read, cache_write) = (count("cachedInputTokens"), count("cacheWriteInputTokens"));
    Some(TokenUsage {
        input: input.saturating_sub(cache_read).saturating_sub(cache_write),
        cache_read,
        cache_write,
        output: total.get("outputTokens")?.as_u64()?,
    })
}
