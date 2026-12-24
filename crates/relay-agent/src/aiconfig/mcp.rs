//! Serveurs MCP. Tout ce qui sort d'ici est choisi champ par champ : rien n'est recopié en bloc.

use std::path::Path;

use relay_protocol::aiconfig::{ConfigProblem, McpServer, McpServers, McpTransport, Scope};
use relay_protocol::tools::ToolId;
use serde_json::{Map, Value};

use super::{Sources, problem, read_config, sort_problems, text};

/// Ce qui est commun à tous les serveurs d'une même table.
#[derive(Clone, Copy)]
struct Origin<'a> {
    tool: ToolId,
    scope: Scope,
    account_id: Option<&'a str>,
    project: Option<&'a str>,
    source: &'a Path,
}

#[must_use]
pub fn mcp(sources: &Sources) -> McpServers {
    let mut out = McpServers::default();
    claude(sources, &mut out);
    codex(sources, &mut out);
    out.servers.sort_by(|a, b| {
        (a.tool, a.scope as u8, &a.account_id, &a.project_path, &a.name).cmp(&(
            b.tool,
            b.scope as u8,
            &b.account_id,
            &b.project_path,
            &b.name,
        ))
    });
    sort_problems(&mut out.problems);
    out
}

fn claude(sources: &Sources, out: &mut McpServers) {
    let mut accounts = Vec::new();
    for account in sources.accounts_of(ToolId::Claude) {
        let default_dir = sources.home.join(".claude");
        let path = if account.default && account.config_dir == default_dir {
            sources.home.join(".claude.json")
        } else {
            account.config_dir.join(".claude.json")
        };
        let root = read_json(&path, &mut out.problems);
        let projects = root.as_ref().and_then(|root| root.get("projects")?.as_object());
        let origin = Origin {
            tool: ToolId::Claude,
            scope: Scope::User,
            account_id: Some(&account.id),
            project: None,
            source: &path,
        };
        if let Some(root) = &root {
            json_servers(root, origin, None, out);
        }
        for (project, settings) in projects.into_iter().flatten() {
            let origin = Origin { scope: Scope::Local, project: Some(project), ..origin };
            json_servers(settings, origin, Some(settings), out);
        }
        accounts.push((account.id.as_str(), root));
    }

    for project in sources.unique_projects() {
        let path = project.join(".mcp.json");
        let Some(root) = read_json(&path, &mut out.problems) else { continue };
        let project_name = text(project);
        let origin = Origin {
            tool: ToolId::Claude,
            scope: Scope::Project,
            account_id: None,
            project: Some(&project_name),
            source: &path,
        };
        if accounts.is_empty() {
            json_servers(&root, origin, None, out);
        }
        // L'approbation d'un serveur de `.mcp.json` est propre à chaque compte.
        for (account_id, config) in &accounts {
            let settings =
                config.as_ref().and_then(|config| config.get("projects")?.get(&project_name));
            let origin = Origin { account_id: Some(account_id), ..origin };
            json_servers(&root, origin, settings, out);
        }
    }
}

fn read_json(path: &Path, problems: &mut Vec<ConfigProblem>) -> Option<Value> {
    let content = read_config(path, problems)?;
    match serde_json::from_str::<Value>(&content) {
        Ok(value) if value.is_object() => Some(value),
        Ok(_) => {
            problem(problems, path, "JSON inattendu : un objet est attendu à la racine");
            None
        }
        // Le texte de l'erreur peut citer le fichier : seule la position est gardée.
        Err(error) => {
            let message =
                format!("JSON invalide (ligne {}, colonne {})", error.line(), error.column());
            problem(problems, path, message);
            None
        }
    }
}

fn listed(settings: Option<&Value>, key: &str, name: &str) -> bool {
    settings
        .and_then(|settings| settings.get(key)?.as_array())
        .is_some_and(|names| names.iter().any(|entry| entry.as_str() == Some(name)))
}

fn json_servers(
    holder: &Value,
    origin: Origin<'_>,
    settings: Option<&Value>,
    out: &mut McpServers,
) {
    let Some(servers) = holder.get("mcpServers") else { return };
    let Some(servers) = servers.as_object() else {
        problem(&mut out.problems, origin.source, "`mcpServers` n'est pas un objet");
        return;
    };
    for (name, entry) in servers {
        let Some(entry) = entry.as_object() else {
            problem(&mut out.problems, origin.source, "serveur MCP qui n'est pas un objet");
            continue;
        };
        let mut server = describe(name, entry, origin);
        server.transport = match entry.get("type").and_then(Value::as_str) {
            Some("stdio") => McpTransport::Stdio,
            Some("http" | "streamable-http") => McpTransport::Http,
            Some("sse") => McpTransport::Sse,
            None if entry.contains_key("command") => McpTransport::Stdio,
            _ => McpTransport::Unknown,
        };
        add_keys(&mut server.header_names, entry.get("headers"), is_header_name);
        server.enabled = if listed(settings, "disabledMcpServers", name)
            || (origin.scope == Scope::Project && listed(settings, "disabledMcpjsonServers", name))
        {
            Some(false)
        } else {
            (origin.scope == Scope::Project && listed(settings, "enabledMcpjsonServers", name))
                .then_some(true)
        };
        finish(server, out);
    }
}

fn codex(sources: &Sources, out: &mut McpServers) {
    let mut user_files = Vec::new();
    for account in sources.accounts_of(ToolId::Codex) {
        let path = account.config_dir.join("config.toml");
        codex_file(&path, Scope::User, Some(&account.id), None, out);
        user_files.extend(std::fs::canonicalize(&path).ok());
    }
    for project in sources.unique_projects() {
        let path = project.join(".codex/config.toml");
        // Le home pris comme projet relirait la configuration du compte.
        if std::fs::canonicalize(&path).is_ok_and(|real| user_files.contains(&real)) {
            continue;
        }
        codex_file(&path, Scope::Project, None, Some(&text(project)), out);
    }
}

fn codex_file(
    path: &Path,
    scope: Scope,
    account_id: Option<&str>,
    project: Option<&str>,
    out: &mut McpServers,
) {
    let Some(content) = read_config(path, &mut out.problems) else { return };
    let root = match content.parse::<toml::Table>() {
        Ok(root) => root,
        // Même précaution que pour le JSON : `toml` recopie la ligne fautive dans son message.
        Err(error) => {
            let offset = error.span().map_or(0, |span| span.start);
            let before = &content.as_bytes()[..offset.min(content.len())];
            let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
            let column = before.iter().rev().take_while(|byte| **byte != b'\n').count() + 1;
            let message = format!("TOML invalide (ligne {line}, colonne {column})");
            problem(&mut out.problems, path, message);
            return;
        }
    };
    let Some(servers) = root.get("mcp_servers") else { return };
    let Some(servers) = servers.as_table() else {
        problem(&mut out.problems, path, "`mcp_servers` n'est pas une table");
        return;
    };
    let origin = Origin { tool: ToolId::Codex, scope, account_id, project, source: path };
    for (name, entry) in servers {
        let Ok(Value::Object(entry)) = serde_json::to_value(entry) else {
            problem(&mut out.problems, path, "serveur MCP qui n'est pas une table");
            continue;
        };
        let mut server = describe(name, &entry, origin);
        server.transport = if entry.contains_key("url") {
            McpTransport::Http
        } else if entry.contains_key("command") {
            McpTransport::Stdio
        } else {
            McpTransport::Unknown
        };
        add_keys(&mut server.header_names, entry.get("http_headers"), is_header_name);
        add_keys(&mut server.header_names, entry.get("env_http_headers"), is_header_name);
        // Ces champs désignent des variables d'environnement : seuls leurs noms sont repris.
        let referenced = entry
            .get("env_http_headers")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(Map::values)
            .chain(entry.get("bearer_token_env_var"))
            .chain(entry.get("env_vars").and_then(Value::as_array).into_iter().flatten());
        for value in referenced {
            let name = value.as_str().or_else(|| value.get("name")?.as_str());
            let name = name.filter(|name| is_env_name(name) && !looks_secret(name));
            server.env_names.extend(name.map(str::to_owned));
        }
        if entry.contains_key("bearer_token_env_var") {
            server.header_names.push("Authorization".to_owned());
        }
        server.enabled = entry.get("enabled").and_then(Value::as_bool);
        finish(server, out);
    }
}

/// Champs communs aux deux formats.
fn describe(name: &str, entry: &Map<String, Value>, origin: Origin<'_>) -> McpServer {
    let mut env_names = Vec::new();
    add_keys(&mut env_names, entry.get("env"), is_env_name);
    let args = match entry.get("args") {
        Some(Value::Array(args)) => args.len(),
        Some(Value::Null) | None => 0,
        Some(_) => 1,
    };
    let (command, glued) = entry.get("command").and_then(Value::as_str).map_or((None, 0), program);
    McpServer {
        name: name.to_owned(),
        tool: origin.tool,
        scope: origin.scope,
        account_id: origin.account_id.map(str::to_owned),
        project_path: origin.project.map(str::to_owned),
        transport: McpTransport::Unknown,
        command,
        hidden_args: u32::try_from(args.saturating_add(glued)).unwrap_or(u32::MAX),
        origin: entry.get("url").and_then(Value::as_str).and_then(url_origin),
        env_names,
        header_names: Vec::new(),
        enabled: None,
        source_path: text(origin.source),
    }
}

fn finish(mut server: McpServer, out: &mut McpServers) {
    for names in [&mut server.env_names, &mut server.header_names] {
        names.sort();
        names.dedup();
    }
    out.servers.push(server);
}

fn add_keys(names: &mut Vec<String>, table: Option<&Value>, valid: fn(&str) -> bool) {
    if let Some(table) = table.and_then(Value::as_object) {
        names.extend(table.keys().filter(|name| valid(name)).cloned());
    }
}

// Un « nom » hors format peut être une valeur mal placée : il n'est pas transmis.
fn is_env_name(name: &str) -> bool {
    name.len() <= 128
        && name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Un jeton collé à la place d'un nom de variable. Un vrai nom long sépare ses mots par `_`, et un
/// jeton préfixé (`ghp_…`) mêle chiffres, majuscules et minuscules.
pub(super) fn looks_secret(name: &str) -> bool {
    let has = |test: fn(&char) -> bool| name.chars().any(|character| test(&character));
    let mixed = has(char::is_ascii_lowercase) && has(char::is_ascii_uppercase);
    name.len() >= 16 && has(char::is_ascii_digit) && (mixed || !name.contains('_'))
}

fn is_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Programme seul, et nombre de mots masqués quand la commande embarque autre chose.
fn program(command: &str) -> (Option<String>, usize) {
    let words: Vec<&str> = command.split_whitespace().collect();
    let Some(first) = words.first() else { return (None, 0) };
    // Affectation, guillemet, substitution ou URL : impossible de découper sans risquer de montrer
    // un morceau de valeur, donc tout est masqué.
    let unsafe_word = first.contains("://")
        || first.contains(['=', '$', '"', '\'', '`', '(', ')', ';', '|', '&', '<', '>']);
    if unsafe_word { (None, words.len()) } else { (Some((*first).to_owned()), words.len() - 1) }
}

/// `schéma://hôte[:port]`, ou rien si l'URL ne se découpe pas sans ambiguïté.
fn url_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "ws" | "wss") {
        return None;
    }
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        // Un `@` plus loin peut signaler un mot de passe contenant `/` : on renonce.
        None if tail.contains('@') => return None,
        None => authority,
    };
    let (name, port) = if host.starts_with('[') {
        let close = host.find(']')?;
        let (name, after) = host.split_at(close + 1);
        let address = &name[1..close];
        if !address.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.') {
            return None;
        }
        (name, if after.is_empty() { None } else { Some(after.strip_prefix(':')?) })
    } else {
        let (name, port) = match host.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (host, None),
        };
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
            return None;
        }
        (name, port)
    };
    if name.is_empty() || port.is_some_and(|port| port.parse::<u16>().is_err()) {
        return None;
    }
    Some(format!("{scheme}://{host}"))
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn origin_keeps_scheme_and_host_only() {
        for (url, expected) in [
            ("HTTPS://u:p@mcp.example.com:8443/a?k=v#f", Some("https://mcp.example.com:8443")),
            ("http://[::1]:80/x", Some("http://[::1]:80")),
            ("https://user:pa/ss@host.example", None),
            ("https://token/x@host.example", None),
            ("https://${TOKEN}.example.com", None),
            ("${BASE:-https://x}/mcp", None),
            ("file:///etc/passwd", None),
            ("https://host:abc", None),
        ] {
            assert_eq!(url_origin(url).as_deref(), expected, "{url}");
        }
    }

    #[test]
    fn command_is_the_program_alone() {
        assert_eq!(program("npx"), (Some("npx".into()), 0));
        assert_eq!(program("npx -y  pkg --key k"), (Some("npx".into()), 4));
        assert_eq!(program("KEY=abc prog"), (None, 2));
        assert_eq!(program("KEY=\"a b\" prog"), (None, 3));
        assert_eq!(program("\"/opt/a b/x\""), (None, 2));
        assert_eq!(program("  "), (None, 0));
    }
}
